//! A text file as lines, written back exactly as read: BOM, `\r\n` or `\n`, final newline.

#[derive(Debug, Clone, PartialEq)]
pub struct Lines {
    pub lines: Vec<String>,
    bom: bool,
    crlf: bool,
    final_newline: bool,
}

impl Lines {
    pub fn parse(text: &str) -> Self {
        let bom = text.starts_with('\u{feff}');
        let body = text.strip_prefix('\u{feff}').unwrap_or(text);
        let crlf = body.contains("\r\n");
        let final_newline = body.is_empty() || body.ends_with('\n');
        let mut lines: Vec<String> = if body.is_empty() {
            Vec::new()
        } else {
            body.split('\n')
                .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
                .collect()
        };
        if !body.is_empty() && final_newline {
            lines.pop();
        }
        Self {
            lines,
            bom,
            crlf,
            final_newline,
        }
    }

    pub fn render(&self) -> String {
        let nl = if self.crlf { "\r\n" } else { "\n" };
        let mut s = String::new();
        if self.bom {
            s.push('\u{feff}');
        }
        s.push_str(&self.lines.join(nl));
        if self.final_newline && !self.lines.is_empty() {
            s.push_str(nl);
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untouched_text_comes_back_byte_for_byte() {
        for t in [
            "",
            "a\n",
            "a\r\nb\r\n",
            "\u{feff}[x]\r\nk=v",
            "a\n\nb\n",
            "no newline",
        ] {
            assert_eq!(Lines::parse(t).render(), t, "{t:?}");
        }
    }

    #[test]
    fn new_lines_follow_the_file_line_ends() {
        let mut l = Lines::parse("a\r\nb\r\n");
        l.lines.push("c".into());
        assert_eq!(l.render(), "a\r\nb\r\nc\r\n");
    }

    #[test]
    fn an_empty_file_gets_lf_and_a_final_newline() {
        let mut l = Lines::parse("");
        l.lines.push("k=v".into());
        assert_eq!(l.render(), "k=v\n");
    }
}
