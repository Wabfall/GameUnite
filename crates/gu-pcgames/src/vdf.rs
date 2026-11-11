//! Valve KeyValues text format (`.vdf`, `.acf`).

#[derive(Debug, Clone, PartialEq)]
pub enum Vdf {
    Str(String),
    Map(Vec<(String, Vdf)>),
}

impl Vdf {
    /// Case-insensitive child lookup, like Steam.
    pub fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Vdf::Map(m) => m
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v),
            Vdf::Str(_) => None,
        }
    }

    pub fn str(&self) -> Option<&str> {
        match self {
            Vdf::Str(s) => Some(s),
            Vdf::Map(_) => None,
        }
    }

    pub fn entries(&self) -> &[(String, Vdf)] {
        match self {
            Vdf::Map(m) => m,
            Vdf::Str(_) => &[],
        }
    }
}

enum Tok {
    Str(String),
    Open,
    Close,
}

pub fn parse(s: &str) -> Result<Vdf, String> {
    let toks = tokenize(s)?;
    let mut i = 0;
    Ok(Vdf::Map(parse_map(&toks, &mut i, false)?))
}

fn tokenize(s: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => out.push(Tok::Open),
            '}' => out.push(Tok::Close),
            '"' => {
                let mut v = String::new();
                loop {
                    match chars.next() {
                        None => return Err("unterminated string".into()),
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some('n') => v.push('\n'),
                            Some('t') => v.push('\t'),
                            Some(o) => v.push(o),
                            None => return Err("unterminated string".into()),
                        },
                        Some(o) => v.push(o),
                    }
                }
                out.push(Tok::Str(v));
            }
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            c if c.is_whitespace() => {}
            c => {
                let mut v = String::from(c);
                while let Some(&n) = chars.peek() {
                    if n.is_whitespace() || n == '{' || n == '}' || n == '"' {
                        break;
                    }
                    v.push(n);
                    chars.next();
                }
                out.push(Tok::Str(v));
            }
        }
    }
    Ok(out)
}

fn parse_map(t: &[Tok], i: &mut usize, nested: bool) -> Result<Vec<(String, Vdf)>, String> {
    let mut m = Vec::new();
    loop {
        match t.get(*i) {
            None if nested => return Err("missing }".into()),
            None => return Ok(m),
            Some(Tok::Close) if nested => {
                *i += 1;
                return Ok(m);
            }
            Some(Tok::Close) => return Err("unexpected }".into()),
            Some(Tok::Open) => return Err("unexpected {".into()),
            Some(Tok::Str(k)) => {
                let key = k.clone();
                *i += 1;
                match t.get(*i) {
                    Some(Tok::Str(v)) => {
                        m.push((key, Vdf::Str(v.clone())));
                        *i += 1;
                    }
                    Some(Tok::Open) => {
                        *i += 1;
                        let sub = parse_map(t, i, true)?;
                        m.push((key, Vdf::Map(sub)));
                    }
                    _ => return Err(format!("missing value for {key}")),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_libraryfolders() {
        let v = parse(
            r#"// comment
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"apps" { "228980" "1" }
	}
	"1" { "path" "D:\\SteamLibrary" }
}"#,
        )
        .unwrap();
        let lf = v.get("LibraryFolders").expect("keys are case-insensitive");
        assert_eq!(lf.entries().len(), 2);
        assert_eq!(
            lf.get("0").unwrap().get("path").unwrap().str(),
            Some(r"C:\Program Files (x86)\Steam")
        );
        assert_eq!(
            lf.get("1").unwrap().get("path").unwrap().str(),
            Some(r"D:\SteamLibrary")
        );
    }

    #[test]
    fn rejects_unbalanced_braces() {
        assert!(parse(r#""a" { "b" "c" "#).is_err());
        assert!(parse(r#""a" "b" }"#).is_err());
        assert!(parse(r#""a" "unterminated"#).is_err());
    }
}
