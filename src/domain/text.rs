/// `s` cut to at most `max` characters, with an ellipsis when cut.
pub fn clip(s: &str, max: usize) -> String {
    let s = s.trim();
    match s.char_indices().nth(max) {
        None => s.to_string(),
        Some((at, _)) => format!("{}…", s[..at].trim_end()),
    }
}

/// The first non-empty line of `s`, clipped.
pub fn headline(s: &str, max: usize) -> String {
    clip(s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or(""), max)
}

/// The text between `<tag>` and `</tag>`, if `s` has the opening tag.
pub fn between<'a>(s: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let start = s.find(&open)? + open.len();
    let rest = &s[start..];
    let end = rest.find(&format!("</{tag}>")).unwrap_or(rest.len());
    Some(rest[..end].trim())
}

/// `s` with every `<tag>…</tag>` section removed.
pub fn strip_tag(s: &str, tag: &str) -> String {
    let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find(&open) {
        out.push_str(&rest[..i]);
        match rest[i..].find(&close) {
            Some(j) => rest = &rest[i + j + close.len()..],
            None => {
                rest = "";
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_counts_chars_not_bytes() {
        assert_eq!(clip("héllo wörld", 5), "héllo…");
        assert_eq!(clip("short", 10), "short");
    }

    #[test]
    fn tags() {
        assert_eq!(between("x<q> hi </q>y", "q"), Some("hi"));
        assert_eq!(between("x<q> open", "q"), Some("open"));
        assert_eq!(strip_tag("a<r>gone</r>b<r>x</r>c", "r"), "abc");
    }
}
