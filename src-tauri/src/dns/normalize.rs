//! Domain normalization (spec 09 §4): trim, strip one trailing dot, ASCII-lowercase, validate.
//! Malformed names are rejected with a reason; they are never "repaired" into valid-looking names.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainError {
    Empty,
    TooLong(usize),
    EmptyLabel,
    LabelTooLong(usize),
    InvalidChar(char),
}

impl std::fmt::Display for DomainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "empty domain"),
            Self::TooLong(n) => write!(f, "domain is {n} characters (max 253)"),
            Self::EmptyLabel => write!(f, "domain contains an empty label"),
            Self::LabelTooLong(n) => write!(f, "label is {n} characters (max 63)"),
            Self::InvalidChar(c) => write!(f, "invalid character {c:?}"),
        }
    }
}

/// Returns the normalized domain and, when it differs from the input, the original value.
pub fn normalize_domain(raw: &str) -> Result<(String, Option<String>), DomainError> {
    let trimmed = raw.trim();
    let no_dot = trimmed.strip_suffix('.').unwrap_or(trimmed);
    if no_dot.is_empty() {
        return Err(DomainError::Empty);
    }
    if no_dot.len() > 253 {
        return Err(DomainError::TooLong(no_dot.len()));
    }
    for label in no_dot.split('.') {
        if label.is_empty() {
            return Err(DomainError::EmptyLabel);
        }
        if label.len() > 63 {
            return Err(DomainError::LabelTooLong(label.len()));
        }
        // Underscore is legal in DNS (e.g. _dmarc, SRV names); IDNs arrive as xn-- ASCII.
        if let Some(c) = label
            .chars()
            .find(|c| !(c.is_ascii_alphanumeric() || *c == '-' || *c == '_'))
        {
            return Err(DomainError::InvalidChar(c));
        }
    }
    let normalized = no_dot.to_ascii_lowercase();
    let original = (normalized != raw).then(|| raw.to_string());
    Ok((normalized, original))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_case_whitespace_and_trailing_dot() {
        assert_eq!(
            normalize_domain("Example.COM.").unwrap(),
            ("example.com".into(), Some("Example.COM.".into()))
        );
        assert_eq!(normalize_domain(" a.b ").unwrap().0, "a.b");
        assert_eq!(
            normalize_domain("example.com").unwrap(),
            ("example.com".into(), None)
        );
    }

    #[test]
    fn accepts_single_label_underscore_and_punycode() {
        assert!(normalize_domain("wpad").is_ok());
        assert!(normalize_domain("_dmarc.example.com").is_ok());
        assert!(normalize_domain("xn--bcher-kva.example").is_ok());
    }

    #[test]
    fn rejects_malformed_names() {
        assert_eq!(normalize_domain(""), Err(DomainError::Empty));
        assert_eq!(normalize_domain("."), Err(DomainError::Empty));
        assert_eq!(normalize_domain("a..b"), Err(DomainError::EmptyLabel));
        assert_eq!(
            normalize_domain("a b.com"),
            Err(DomainError::InvalidChar(' '))
        );
        assert_eq!(
            normalize_domain("bücher.de"),
            Err(DomainError::InvalidChar('ü'))
        );
        assert_eq!(
            normalize_domain(&format!("{}.com", "a".repeat(64))),
            Err(DomainError::LabelTooLong(64))
        );
        let long = vec!["abcdefghi"; 26].join("."); // 259 chars
        assert_eq!(normalize_domain(&long), Err(DomainError::TooLong(259)));
    }
}
