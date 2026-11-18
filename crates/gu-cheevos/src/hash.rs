//! Game hashes as RetroAchievements computes them (rcheevos `rc_hash`). CHD discs are read
//! through rcheevos' CD reader callbacks, implemented with the `chd` crate.

use chd::metadata::Metadata;
use chd::read::ChdReader;
use chd::Chd;
use std::collections::HashSet;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::{Mutex, Once, OnceLock};

#[repr(C)]
struct CFileReader {
    open: Option<extern "C" fn(*const c_char) -> *mut c_void>,
    seek: Option<extern "C" fn(*mut c_void, i64, c_int)>,
    tell: Option<extern "C" fn(*mut c_void) -> i64>,
    read: Option<extern "C" fn(*mut c_void, *mut c_void, usize) -> usize>,
    close: Option<extern "C" fn(*mut c_void)>,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CCdReader {
    open_track: Option<extern "C" fn(*const c_char, u32) -> *mut c_void>,
    read_sector: Option<extern "C" fn(*mut c_void, u32, *mut c_void, usize) -> usize>,
    close_track: Option<extern "C" fn(*mut c_void)>,
    first_track_sector: Option<extern "C" fn(*mut c_void) -> u32>,
    open_track_iterator: Option<extern "C" fn(*const c_char, u32, *const c_void) -> *mut c_void>,
}

extern "C" {
    fn rc_hash_generate_from_file(hash: *mut c_char, console_id: u32, path: *const c_char)
        -> c_int;
    fn rc_hash_generate_from_buffer(
        hash: *mut c_char,
        console_id: u32,
        buffer: *const u8,
        buffer_size: usize,
    ) -> c_int;
    fn rc_hash_init_custom_filereader(reader: *mut CFileReader);
    fn rc_hash_get_default_cdreader(reader: *mut CCdReader);
    fn rc_hash_init_custom_cdreader(reader: *mut CCdReader);
}

static INIT: Once = Once::new();
static DEFAULT_CDREADER: OnceLock<CCdReader> = OnceLock::new();
static OUR_HANDLES: OnceLock<Mutex<HashSet<usize>>> = OnceLock::new();

fn our_handles() -> &'static Mutex<HashSet<usize>> {
    OUR_HANDLES.get_or_init(|| Mutex::new(HashSet::new()))
}

fn register(track: Box<ChdTrack>) -> *mut c_void {
    let raw = Box::into_raw(track);
    if let Ok(mut set) = our_handles().lock() {
        set.insert(raw as usize);
    }
    raw as *mut c_void
}

const FRAME_BYTES: u64 = 2448;
const DATA_BYTES: usize = 2352;
const TRACK_PADDING: u32 = 4;
const FIRST_DATA: u32 = u32::MAX;
const LAST: u32 = u32::MAX - 1;
const LARGEST: u32 = u32::MAX - 2;
const FIRST_OF_SECOND_SESSION: u32 = u32::MAX - 3;

extern "C" fn c_open(path: *const c_char) -> *mut c_void {
    if path.is_null() {
        return std::ptr::null_mut();
    }
    let path = unsafe { CStr::from_ptr(path) }.to_string_lossy();
    match File::open(path.as_ref()) {
        Ok(f) => Box::into_raw(Box::new(f)) as *mut c_void,
        Err(_) => std::ptr::null_mut(),
    }
}

extern "C" fn c_seek(handle: *mut c_void, offset: i64, origin: c_int) {
    if handle.is_null() {
        return;
    }
    let f = unsafe { &mut *(handle as *mut File) };
    let from = match origin {
        0 if offset >= 0 => SeekFrom::Start(offset as u64),
        0 => return,
        1 => SeekFrom::Current(offset),
        2 => SeekFrom::End(offset),
        _ => return,
    };
    let _ = f.seek(from);
}

extern "C" fn c_tell(handle: *mut c_void) -> i64 {
    if handle.is_null() {
        return -1;
    }
    let f = unsafe { &mut *(handle as *mut File) };
    match f.stream_position() {
        Ok(p) => p as i64,
        Err(_) => -1,
    }
}

extern "C" fn c_read(handle: *mut c_void, buffer: *mut c_void, requested: usize) -> usize {
    if handle.is_null() || buffer.is_null() {
        return 0;
    }
    let f = unsafe { &mut *(handle as *mut File) };
    let out = unsafe { std::slice::from_raw_parts_mut(buffer as *mut u8, requested) };
    f.read(out).unwrap_or(0)
}

extern "C" fn c_close(handle: *mut c_void) {
    if !handle.is_null() {
        drop(unsafe { Box::from_raw(handle as *mut File) });
    }
}

struct ChdTrack {
    reader: ChdReader<File>,
    first_sector: u32,
    pregap: u32,
    frames: u32,
}

#[derive(Debug, Clone, Copy)]
struct Track {
    number: u32,
    kind: u32,
    frames: u32,
    pregap: u32,
    first_sector: u32,
}

fn tag(text: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*text)
}

fn words(value: &[u8]) -> Vec<u32> {
    value
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_be_bytes(*w))
        .collect()
}

fn parse_tracks(metadata: &[Metadata]) -> Vec<Track> {
    let mut chtr = Vec::new();
    let mut cht2 = Vec::new();
    for entry in metadata {
        match entry.metatag {
            t if t == tag(b"CHT2") => {
                let words = words(&entry.value);
                cht2.extend(
                    words
                        .as_chunks::<7>()
                        .0
                        .iter()
                        .map(|w| (w[0], w[1], w[5], w[6])),
                );
            }
            t if t == tag(b"CHTR") => {
                let words = words(&entry.value);
                chtr.extend(
                    words
                        .as_chunks::<6>()
                        .0
                        .iter()
                        .map(|w| (w[0], w[1], w[5], 0)),
                );
            }
            _ => {}
        }
    }
    let mut raw: Vec<(u32, u32, u32, u32)> = if cht2.is_empty() { chtr } else { cht2 };
    raw.sort_by_key(|t| t.0);
    let mut first = 0u32;
    raw.into_iter()
        .map(|(number, kind, frames, pregap)| {
            let track = Track {
                number,
                kind,
                frames,
                pregap,
                first_sector: first,
            };
            first = first.saturating_add(frames).saturating_add(pregap);
            track
        })
        .collect()
}

fn select_track(tracks: &[Track], wanted: u32) -> Option<Track> {
    let is_data = |t: &Track| t.kind != 7;
    match wanted {
        FIRST_DATA => tracks.iter().find(|t| is_data(t)).copied(),
        LAST => tracks.last().copied(),
        LARGEST => tracks.iter().max_by_key(|t| t.frames).copied(),
        FIRST_OF_SECOND_SESSION => tracks
            .iter()
            .filter(|t| is_data(t))
            .nth(1)
            .or_else(|| tracks.iter().find(|t| is_data(t)))
            .copied(),
        number => tracks.iter().find(|t| t.number == number).copied(),
    }
}

fn open_chd(path: &str, wanted: u32) -> Option<Box<ChdTrack>> {
    let file = File::open(path).ok()?;
    let mut chd = Chd::open(file, None).ok()?;
    let metadata: Vec<Metadata> = chd.metadata_refs().try_into().ok()?;
    let tracks = parse_tracks(&metadata);
    let track = select_track(&tracks, wanted).or_else(|| {
        (wanted == 1 || wanted == FIRST_DATA).then_some(Track {
            number: 1,
            kind: 0,
            frames: u32::MAX,
            pregap: 0,
            first_sector: 0,
        })
    })?;
    Some(Box::new(ChdTrack {
        reader: ChdReader::new(chd),
        first_sector: track.first_sector,
        pregap: track.pregap,
        frames: track.frames,
    }))
}

fn chd_path(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".chd")
}

fn any_track(path: *const c_char, wanted: u32, iterator: *const c_void) -> *mut c_void {
    if path.is_null() {
        return std::ptr::null_mut();
    }
    let name = unsafe { CStr::from_ptr(path) }.to_string_lossy();
    if chd_path(&name) {
        return match open_chd(&name, wanted) {
            Some(t) => register(t),
            None => std::ptr::null_mut(),
        };
    }
    let Some(default) = DEFAULT_CDREADER.get() else {
        return std::ptr::null_mut();
    };
    if let Some(open) = default.open_track_iterator {
        return open(path, wanted, iterator);
    }
    if let Some(open) = default.open_track {
        return open(path, wanted);
    }
    std::ptr::null_mut()
}

extern "C" fn c_open_track_iterator(
    path: *const c_char,
    wanted: u32,
    iterator: *const c_void,
) -> *mut c_void {
    any_track(path, wanted, iterator)
}

extern "C" fn c_open_track(path: *const c_char, wanted: u32) -> *mut c_void {
    any_track(path, wanted, std::ptr::null())
}

fn our_handle(handle: *mut c_void) -> Option<&'static mut ChdTrack> {
    if handle.is_null() {
        return None;
    }
    let known = our_handles()
        .lock()
        .ok()
        .is_some_and(|set| set.contains(&(handle as usize)));
    known.then(|| unsafe { &mut *(handle as *mut ChdTrack) })
}

extern "C" fn c_read_sector(
    handle: *mut c_void,
    sector: u32,
    buffer: *mut c_void,
    requested: usize,
) -> usize {
    if buffer.is_null() {
        return 0;
    }
    let Some(track) = our_handle(handle) else {
        return DEFAULT_CDREADER
            .get()
            .and_then(|d| d.read_sector)
            .map(|f| f(handle, sector, buffer, requested))
            .unwrap_or(0);
    };
    let out = unsafe { std::slice::from_raw_parts_mut(buffer as *mut u8, requested) };
    let mut done = 0;
    let mut current = sector;
    while done < requested {
        let Some(relative) = current.checked_sub(track.first_sector) else {
            break;
        };
        if relative >= track.pregap.saturating_add(track.frames) {
            break;
        }
        let frame = u64::from(relative) + u64::from(TRACK_PADDING);
        if track
            .reader
            .seek(SeekFrom::Start(frame.saturating_mul(FRAME_BYTES)))
            .is_err()
        {
            break;
        }
        let take = (requested - done).min(DATA_BYTES);
        if track
            .reader
            .read_exact(&mut out[done..done + take])
            .is_err()
        {
            break;
        }
        done += take;
        current = current.saturating_add(1);
    }
    done
}

extern "C" fn c_first_track_sector(handle: *mut c_void) -> u32 {
    let Some(track) = our_handle(handle) else {
        return DEFAULT_CDREADER
            .get()
            .and_then(|d| d.first_track_sector)
            .map(|f| f(handle))
            .unwrap_or(0);
    };
    track.first_sector.saturating_add(track.pregap)
}

extern "C" fn c_close_track(handle: *mut c_void) {
    if handle.is_null() {
        return;
    }
    if our_handle(handle).is_some() {
        if let Ok(mut set) = our_handles().lock() {
            set.remove(&(handle as usize));
        }
        drop(unsafe { Box::from_raw(handle as *mut ChdTrack) });
    } else if let Some(close) = DEFAULT_CDREADER.get().and_then(|d| d.close_track) {
        close(handle);
    }
}

fn install() {
    INIT.call_once(|| {
        let mut files = CFileReader {
            open: Some(c_open),
            seek: Some(c_seek),
            tell: Some(c_tell),
            read: Some(c_read),
            close: Some(c_close),
        };
        let mut default: CCdReader = unsafe { std::mem::zeroed() };
        unsafe {
            rc_hash_init_custom_filereader(&mut files);
            rc_hash_get_default_cdreader(&mut default);
        }
        let _ = DEFAULT_CDREADER.set(default);
        let mut reader = CCdReader {
            open_track: Some(c_open_track),
            read_sector: Some(c_read_sector),
            close_track: Some(c_close_track),
            first_track_sector: Some(c_first_track_sector),
            open_track_iterator: Some(c_open_track_iterator),
        };
        unsafe { rc_hash_init_custom_cdreader(&mut reader) };
    });
}

fn hash_buffer(console_id: u32, data: &[u8]) -> Option<String> {
    let mut buffer = [0 as c_char; 33];
    // SAFETY: `buffer` has the 33 bytes rc_hash writes; `data` is a valid slice.
    let ok = unsafe {
        rc_hash_generate_from_buffer(buffer.as_mut_ptr(), console_id, data.as_ptr(), data.len())
    };
    if ok == 0 {
        return None;
    }
    // SAFETY: rc_hash wrote a NUL-terminated string.
    Some(
        unsafe { CStr::from_ptr(buffer.as_ptr()) }
            .to_string_lossy()
            .into_owned(),
    )
}

fn zipped_rom(path: &Path) -> Option<Vec<u8>> {
    let file = File::open(path).ok()?;
    let mut archive = zip::ZipArchive::new(file).ok()?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).ok()?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().ok()?.to_ascii_lowercase();
        if name.ends_with(".txt") || name.ends_with(".xml") || name.ends_with(".nfo") {
            continue;
        }
        let mut data = Vec::new();
        entry.read_to_end(&mut data).ok()?;
        return Some(data);
    }
    None
}

/// The RetroAchievements hash of a game file, `None` if rcheevos cannot hash it.
pub fn hash(console_id: u32, path: &Path) -> Option<String> {
    install();
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
    {
        if let Some(data) = zipped_rom(path) {
            if let Some(hash) = hash_buffer(console_id, &data) {
                return Some(hash);
            }
        }
    }
    let path = CString::new(path.to_string_lossy().as_bytes()).ok()?;
    let mut buffer = [0 as c_char; 33];
    // SAFETY: `buffer` has the 33 bytes rc_hash writes; `path` is a valid C string.
    let ok = unsafe { rc_hash_generate_from_file(buffer.as_mut_ptr(), console_id, path.as_ptr()) };
    if ok == 0 {
        return None;
    }
    // SAFETY: rc_hash wrote a NUL-terminated string.
    Some(
        unsafe { CStr::from_ptr(buffer.as_ptr()) }
            .to_string_lossy()
            .into_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nes(content: &[u8]) -> Vec<u8> {
        let mut rom = b"NES\x1a".to_vec();
        rom.extend_from_slice(&[0u8; 12]);
        rom.extend_from_slice(content);
        rom
    }

    #[test]
    fn a_cartridge_hash_is_the_md5_of_its_content() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("game.nes");
        std::fs::write(&p, nes(b"hello world")).unwrap();
        assert_eq!(
            hash(7, &p).as_deref(),
            Some("5eb63bbbe01eeed093cb22bb8f5acdc3"),
            "md5('hello world')"
        );
    }

    #[test]
    fn unicode_names_are_read() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("Pokémon (France).nes");
        std::fs::write(&p, nes(b"hello world")).unwrap();
        assert_eq!(
            hash(7, &p).as_deref(),
            Some("5eb63bbbe01eeed093cb22bb8f5acdc3")
        );
    }

    fn crc32(data: &[u8]) -> u32 {
        let mut c = 0xffff_ffffu32;
        for &b in data {
            c ^= u32::from(b);
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xedb8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        c ^ 0xffff_ffff
    }

    fn zip_one(name: &str, data: &[u8]) -> Vec<u8> {
        let name = name.as_bytes();
        let crc = crc32(data);
        let mut local = Vec::new();
        local.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        local.extend_from_slice(&20u16.to_le_bytes());
        local.extend_from_slice(&0x0800u16.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&crc.to_le_bytes());
        local.extend_from_slice(&(data.len() as u32).to_le_bytes());
        local.extend_from_slice(&(data.len() as u32).to_le_bytes());
        local.extend_from_slice(&(name.len() as u16).to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(name);
        local.extend_from_slice(data);

        let mut central = Vec::new();
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(name);

        let mut end = Vec::new();
        end.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        end.extend_from_slice(&0u16.to_le_bytes());
        end.extend_from_slice(&0u16.to_le_bytes());
        end.extend_from_slice(&1u16.to_le_bytes());
        end.extend_from_slice(&1u16.to_le_bytes());
        end.extend_from_slice(&(central.len() as u32).to_le_bytes());
        end.extend_from_slice(&(local.len() as u32).to_le_bytes());
        end.extend_from_slice(&0u16.to_le_bytes());

        [local, central, end].concat()
    }

    #[test]
    fn a_zipped_rom_is_hashed_from_its_content() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("game.zip");
        std::fs::write(&p, zip_one("metroid.sfc", b"hello world")).unwrap();
        assert_eq!(
            hash(3, &p).as_deref(),
            Some("5eb63bbbe01eeed093cb22bb8f5acdc3")
        );
    }

    #[test]
    fn unknown_files_have_no_hash() {
        assert_eq!(hash(7, Path::new("does-not-exist.nes")), None);
    }

    #[test]
    #[ignore = "needs a real CHD: set GU_TEST_CHD (and optionally GU_TEST_CHD_HASH)"]
    fn a_known_chd_hash() {
        let Ok(path) = std::env::var("GU_TEST_CHD") else {
            return;
        };
        let hash = hash(12, Path::new(&path));
        if let Ok(expected) = std::env::var("GU_TEST_CHD_HASH") {
            assert_eq!(hash.as_deref(), Some(expected.as_str()));
        } else {
            println!("{hash:?}");
            assert!(hash.is_some());
        }
    }
}
