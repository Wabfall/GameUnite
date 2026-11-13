//! Minimal read-only reader for LiteDB 4.1.4 files, the format Playnite 9/10 uses.
//!
//! A LiteDB v4 file is a sequence of 4096-byte pages. Page 0 is the header (magic,
//! file version and the collection dictionary) and page type 4 holds data blocks:
//! each block is `{index u16, ExtendPageID u32, size u16, BSON bytes}`. Documents
//! that do not fit in one page continue in a chain of type-5 Extend pages.
//!
//! Nothing here needs the indexes: a full scan of the type-4 pages yields every
//! document, and the caller filters by document signature.

use std::collections::HashSet;
use std::fmt;
use std::path::Path;

pub const PAGE_SIZE: usize = 4096;
pub const MAGIC: &[u8] = b"** This is a LiteDB file **";
pub const FILE_VERSION: u8 = 7;

const NO_PAGE: u32 = u32::MAX;

/// A value from the BSON subset LiteDB uses.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    I32(i32),
    I64(i64),
    F64(f64),
    Str(String),
    Bin(Vec<u8>),
    Doc(Vec<(String, Value)>),
    Arr(Vec<Value>),
    /// Milliseconds since the Unix epoch (BSON DateTime).
    Date(i64),
    /// BSON ObjectId (12 raw bytes).
    Id(Vec<u8>),
}

impl Value {
    pub fn get(&self, name: &str) -> Option<&Value> {
        match self {
            Value::Doc(fields) => fields.iter().find(|(k, _)| k == name).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_bin(&self) -> Option<&[u8]> {
        match self {
            Value::Bin(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_arr(&self) -> Option<&[Value]> {
        match self {
            Value::Arr(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::I32(v) => Some(i64::from(*v)),
            Value::I64(v) => Some(*v),
            _ => None,
        }
    }
}

/// A top-level BSON document, in field order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Document(pub Vec<(String, Value)>);

impl Document {
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.0.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }

    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub fn str(&self, name: &str) -> Option<&str> {
        self.get(name).and_then(Value::as_str)
    }

    pub fn bool(&self, name: &str) -> bool {
        self.get(name).and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn i64(&self, name: &str) -> Option<i64> {
        self.get(name).and_then(Value::as_i64)
    }

    pub fn array(&self, name: &str) -> &[Value] {
        self.get(name).and_then(Value::as_arr).unwrap_or(&[])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionInfo {
    pub name: String,
    /// Page id of the Collection page (type 2).
    pub page_id: u32,
    /// Number of documents the collection says it holds.
    pub document_count: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Database {
    pub last_page_id: u32,
    pub collections: Vec<CollectionInfo>,
    pub documents: Vec<Document>,
    /// Recoverable problems (a bad block, a duplicated page): the rest is still usable.
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbError(String);

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DbError {}

impl Database {
    pub fn open(path: &Path) -> Result<Self, DbError> {
        let bytes = std::fs::read(path)
            .map_err(|e| DbError(format!("could not read {}: {e}", path.display())))?;
        Self::from_bytes(&bytes)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, DbError> {
        probe(bytes)?;
        if !bytes.len().is_multiple_of(PAGE_SIZE) {
            return Err(DbError(format!(
                "file size {} is not a multiple of {PAGE_SIZE}",
                bytes.len()
            )));
        }
        let mut db = Database {
            last_page_id: u32_at(bytes, 59)?,
            ..Database::default()
        };
        db.collections = read_collections(bytes)?;
        db.scan(bytes);
        Ok(db)
    }

    fn scan(&mut self, bytes: &[u8]) {
        for page_id in 0..=self.last_page_id {
            let Some(page) = page(bytes, page_id) else {
                self.warnings
                    .push(format!("page {page_id} is outside the file"));
                break;
            };
            if page[4] != 4 {
                continue;
            }
            let item_count = u16_at(page, 13).unwrap_or(0);
            let mut off: usize = 25;
            for _ in 0..item_count {
                let Some(header_end) = off.checked_add(8) else {
                    break;
                };
                if header_end > PAGE_SIZE {
                    self.warnings
                        .push(format!("page {page_id}: a block header overflows the page"));
                    break;
                }
                let extend = u32_at(page, off + 2).unwrap_or(NO_PAGE);
                let size = u16_at(page, off + 6).unwrap_or(0) as usize;
                let Some(end) = header_end.checked_add(size) else {
                    break;
                };
                if end > PAGE_SIZE {
                    self.warnings
                        .push(format!("page {page_id}: a data block overflows the page"));
                    break;
                }
                let mut data = page[header_end..end].to_vec();
                if extend != NO_PAGE {
                    if let Err(e) = read_extend_chain(bytes, extend, &mut data, self.last_page_id) {
                        self.warnings.push(format!("page {page_id}: {e}"));
                    }
                }
                match parse_bson(&data) {
                    Ok(Value::Doc(fields)) => self.documents.push(Document(fields)),
                    Ok(_) => self
                        .warnings
                        .push(format!("page {page_id}: a block is not a document")),
                    Err(e) => self.warnings.push(format!("page {page_id}: {e}")),
                }
                off = end;
            }
        }
    }
}

/// Checks the fixed header of a LiteDB v4 file. `bytes` only needs its first page.
pub fn probe(bytes: &[u8]) -> Result<(), DbError> {
    if bytes.len() < PAGE_SIZE {
        return Err(DbError(format!(
            "file is smaller than one {PAGE_SIZE}-byte page"
        )));
    }
    if &bytes[25..25 + MAGIC.len()] != MAGIC {
        return Err(DbError("not a LiteDB file (magic missing)".into()));
    }
    if bytes[52] != FILE_VERSION {
        return Err(DbError(format!(
            "unsupported LiteDB file version {} (expected {FILE_VERSION})",
            bytes[52]
        )));
    }
    if bytes[65..85].iter().any(|b| *b != 0) {
        return Err(DbError("encrypted LiteDB file (password set)".into()));
    }
    Ok(())
}

fn read_collections(bytes: &[u8]) -> Result<Vec<CollectionInfo>, DbError> {
    let count = usize::from(bytes[101]);
    let mut out = Vec::with_capacity(count);
    let mut off = 102;
    for _ in 0..count {
        let name_len = i32_at(bytes, off)?;
        if name_len < 0 {
            return Err(DbError(format!(
                "invalid collection name length {name_len}"
            )));
        }
        off += 4;
        let name_len = name_len as usize;
        need(bytes, off, name_len + 4)?;
        let name = String::from_utf8_lossy(&bytes[off..off + name_len]).into_owned();
        off += name_len;
        let page_id = u32_at(bytes, off)?;
        off += 4;
        out.push(CollectionInfo {
            name,
            page_id,
            document_count: collection_count(bytes, page_id).unwrap_or(0),
        });
    }
    Ok(out)
}

fn collection_count(bytes: &[u8], page_id: u32) -> Option<u64> {
    let page = page(bytes, page_id)?;
    if page[4] != 2 {
        return None;
    }
    let name_len = i32_at(page, 25).ok()?;
    if name_len < 0 {
        return None;
    }
    let count_at = 29usize.checked_add(name_len as usize)?;
    let count = i64_at(page, count_at).ok()?;
    u64::try_from(count).ok()
}

fn read_extend_chain(
    bytes: &[u8],
    start: u32,
    out: &mut Vec<u8>,
    last_page_id: u32,
) -> Result<(), DbError> {
    let mut seen = HashSet::new();
    let mut page_id = start;
    while page_id != NO_PAGE && page_id != 0 {
        if !seen.insert(page_id) {
            return Err(DbError(format!("cycle in Extend pages at page {page_id}")));
        }
        if seen.len() > last_page_id as usize + 1 {
            return Err(DbError("Extend chain is longer than the file".into()));
        }
        let page = page(bytes, page_id)
            .ok_or_else(|| DbError(format!("Extend page {page_id} is outside the file")))?;
        if page[4] != 5 {
            return Err(DbError(format!("page {page_id} is not an Extend page")));
        }
        let valid = usize::from(u16_at(page, 13)?);
        if valid > PAGE_SIZE - 25 {
            return Err(DbError(format!(
                "Extend page {page_id} says {valid} valid bytes"
            )));
        }
        out.extend_from_slice(&page[25..25 + valid]);
        page_id = u32_at(page, 9)?;
    }
    Ok(())
}

fn parse_bson(bytes: &[u8]) -> Result<Value, DbError> {
    let (fields, _) = parse_document_at(bytes, 0)?;
    Ok(Value::Doc(fields))
}

fn parse_document_at(bytes: &[u8], start: usize) -> Result<(Vec<(String, Value)>, usize), DbError> {
    let len = i32_at(bytes, start)?;
    if len < 5 {
        return Err(DbError(format!("invalid BSON document length {len}")));
    }
    let len = len as usize;
    let end = start
        .checked_add(len)
        .ok_or_else(|| DbError("BSON document length overflows".into()))?;
    if end > bytes.len() {
        return Err(DbError(format!(
            "BSON document needs {len} bytes, only {} left",
            bytes.len().saturating_sub(start)
        )));
    }
    let mut pos = start + 4;
    let mut fields = Vec::new();
    loop {
        if pos >= end {
            return Err(DbError("BSON document has no terminator".into()));
        }
        let ty = bytes[pos];
        pos += 1;
        if ty == 0 {
            break;
        }
        let name_len = bytes[pos..end]
            .iter()
            .position(|b| *b == 0)
            .ok_or_else(|| DbError("unterminated BSON key".into()))?;
        let name_end = pos + name_len;
        let name = String::from_utf8_lossy(&bytes[pos..name_end]).into_owned();
        pos = name_end + 1;
        let value = parse_value(ty, bytes, &mut pos, end)?;
        fields.push((name, value));
    }
    Ok((fields, end))
}

fn parse_value(ty: u8, bytes: &[u8], pos: &mut usize, end: usize) -> Result<Value, DbError> {
    match ty {
        0x01 => {
            let b = value_slice(bytes, pos, 8, end)?;
            Ok(Value::F64(f64::from_le_bytes(b.try_into().unwrap())))
        }
        0x02 => {
            let b = value_slice(bytes, pos, 4, end)?;
            let len = i32::from_le_bytes(b.try_into().unwrap());
            if len < 1 {
                return Err(DbError(format!("invalid BSON string length {len}")));
            }
            let s = value_slice(bytes, pos, len as usize, end)?;
            Ok(Value::Str(
                String::from_utf8_lossy(&s[..s.len() - 1]).into_owned(),
            ))
        }
        0x03 => {
            let (fields, next) = parse_document_at(bytes, *pos)?;
            if next > end {
                return Err(DbError("nested BSON document overflows".into()));
            }
            *pos = next;
            Ok(Value::Doc(fields))
        }
        0x04 => {
            let (mut fields, next) = parse_document_at(bytes, *pos)?;
            if next > end {
                return Err(DbError("BSON array overflows".into()));
            }
            *pos = next;
            fields.sort_by_key(|(key, _)| key.parse::<usize>().unwrap_or(usize::MAX));
            Ok(Value::Arr(fields.into_iter().map(|(_, v)| v).collect()))
        }
        0x05 => {
            let b = value_slice(bytes, pos, 4, end)?;
            let len = i32::from_le_bytes(b.try_into().unwrap());
            if len < 0 {
                return Err(DbError(format!("invalid BSON binary length {len}")));
            }
            value_slice(bytes, pos, 1, end)?;
            let data = value_slice(bytes, pos, len as usize, end)?;
            Ok(Value::Bin(data.to_vec()))
        }
        0x07 => {
            let b = value_slice(bytes, pos, 12, end)?;
            Ok(Value::Id(b.to_vec()))
        }
        0x08 => {
            let b = value_slice(bytes, pos, 1, end)?;
            Ok(Value::Bool(b[0] != 0))
        }
        0x09 => {
            let b = value_slice(bytes, pos, 8, end)?;
            Ok(Value::Date(i64::from_le_bytes(b.try_into().unwrap())))
        }
        0x0A => Ok(Value::Null),
        0x10 => {
            let b = value_slice(bytes, pos, 4, end)?;
            Ok(Value::I32(i32::from_le_bytes(b.try_into().unwrap())))
        }
        0x11 => {
            let b = value_slice(bytes, pos, 8, end)?;
            Ok(Value::I64(i64::from_le_bytes(b.try_into().unwrap())))
        }
        0x12 => {
            let b = value_slice(bytes, pos, 8, end)?;
            Ok(Value::I64(i64::from_le_bytes(b.try_into().unwrap())))
        }
        other => Err(DbError(format!("unsupported BSON type 0x{other:02X}"))),
    }
}

fn value_slice<'a>(
    bytes: &'a [u8],
    pos: &mut usize,
    len: usize,
    end: usize,
) -> Result<&'a [u8], DbError> {
    let start = *pos;
    let stop = start
        .checked_add(len)
        .ok_or_else(|| DbError("BSON value offset overflows".into()))?;
    if stop > end {
        return Err(DbError("truncated BSON value".into()));
    }
    *pos = stop;
    Ok(&bytes[start..stop])
}

fn need(bytes: &[u8], off: usize, len: usize) -> Result<(), DbError> {
    match off.checked_add(len) {
        Some(end) if end <= bytes.len() => Ok(()),
        _ => Err(DbError(format!("truncated header at offset {off}"))),
    }
}

fn page(bytes: &[u8], page_id: u32) -> Option<&[u8]> {
    let start = (page_id as usize).checked_mul(PAGE_SIZE)?;
    let end = start.checked_add(PAGE_SIZE)?;
    bytes.get(start..end)
}

fn u16_at(bytes: &[u8], off: usize) -> Result<u16, DbError> {
    need(bytes, off, 2)?;
    Ok(u16::from_le_bytes([bytes[off], bytes[off + 1]]))
}

fn u32_at(bytes: &[u8], off: usize) -> Result<u32, DbError> {
    need(bytes, off, 4)?;
    Ok(u32::from_le_bytes([
        bytes[off],
        bytes[off + 1],
        bytes[off + 2],
        bytes[off + 3],
    ]))
}

fn i32_at(bytes: &[u8], off: usize) -> Result<i32, DbError> {
    Ok(u32_at(bytes, off)? as i32)
}

fn i64_at(bytes: &[u8], off: usize) -> Result<i64, DbError> {
    need(bytes, off, 8)?;
    Ok(i64::from_le_bytes(bytes[off..off + 8].try_into().unwrap()))
}
