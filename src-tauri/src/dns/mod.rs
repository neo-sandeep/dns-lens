pub mod normalize;

use serde::Serialize;

/// A validated event ready to persist. Optional fields stay `None` when the source does not provide them.
#[derive(Debug, Clone, PartialEq)]
pub struct NewEvent {
    pub observed_at: i64, // unix ms UTC
    pub domain: String,
    pub domain_original: Option<String>,
    pub query_type: Option<u16>,
    pub status_code: Option<u32>,
    pub answers: Option<String>,
    pub app: Option<String>,
    pub source_record_id: Option<i64>,
}

/// A stored event as returned to the UI.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DnsEvent {
    pub id: i64,
    pub observed_at: i64,
    pub domain: String,
    pub query_type: Option<u16>,
    pub status_code: Option<u32>,
    pub answers: Option<String>,
    pub app: Option<String>,
    pub source_id: i64,
    /// Registrable domain (eTLD+1) from the bundled Public Suffix List; `None` for single-label
    /// names such as `wpad` (Q14). Derived on read, never stored, so a list update applies to all rows.
    pub site: Option<String>,
}

/// `www.reddit.com` → `reddit.com`, `a.b.co.uk` → `b.co.uk`, `wpad` → None.
pub fn site_of(domain: &str) -> Option<String> {
    psl::domain_str(domain).map(str::to_string)
}

pub const MAX_ANSWERS_BYTES: usize = 1024;

/// Bounds the answers text; truncation is marked so it is never mistaken for the full value.
pub fn bound_answers(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if s.len() <= MAX_ANSWERS_BYTES {
        return Some(s.to_string());
    }
    let mut end = MAX_ANSWERS_BYTES;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    Some(format!("{}…", &s[..end]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_is_the_registrable_domain() {
        assert_eq!(site_of("www.reddit.com").as_deref(), Some("reddit.com"));
        assert_eq!(site_of("reddit.com").as_deref(), Some("reddit.com"));
        assert_eq!(site_of("news.bbc.co.uk").as_deref(), Some("bbc.co.uk"));
        assert_eq!(site_of("user.github.io").as_deref(), Some("user.github.io")); // private suffix
        assert_eq!(site_of("wpad"), None);
        assert_eq!(site_of("co.uk"), None);
    }

    #[test]
    fn answers_are_bounded_and_marked() {
        assert_eq!(bound_answers("  "), None);
        assert_eq!(bound_answers("1.2.3.4;").as_deref(), Some("1.2.3.4;"));
        let long = "é".repeat(800); // 1600 bytes
        let b = bound_answers(&long).unwrap();
        assert!(b.ends_with('…'));
        assert!(b.len() <= MAX_ANSWERS_BYTES + '…'.len_utf8());
    }
}
