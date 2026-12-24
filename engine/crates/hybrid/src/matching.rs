//! Cross-network name/size matching helpers for eDonkey/Kad ↔ BitTorrent.

use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchConfidence {
    Medium,
    High,
}

impl MatchConfidence {
    pub fn label(self) -> &'static str {
        match self {
            Self::High => "High",
            Self::Medium => "Medium",
        }
    }
}

/// Lowercase/trim and collapse whitespace without changing meaningful words.
pub fn normalize_name(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Lowercase alphanumeric tokens: punctuation and separators become spaces.
pub fn canonical_name(name: &str) -> String {
    let mut tokens = Vec::new();
    let mut current = String::new();
    for ch in name.chars().flat_map(char::to_lowercase) {
        if ch.is_alphanumeric() {
            current.push(ch);
        } else if !current.is_empty() {
            tokens.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens.join(" ")
}

/// Returns a confidence when two names can refer to the same file of exactly
/// equal non-zero size. A different size is always rejected.
pub fn match_confidence(
    name_a: &str,
    size_a: u64,
    name_b: &str,
    size_b: u64,
) -> Option<MatchConfidence> {
    if size_a == 0 || size_a != size_b {
        return None;
    }
    let normalized_a = normalize_name(name_a);
    let normalized_b = normalize_name(name_b);
    if normalized_a.is_empty() || normalized_b.is_empty() {
        return None;
    }
    if normalized_a == normalized_b {
        return Some(MatchConfidence::High);
    }
    let canonical_a = canonical_name(name_a);
    let canonical_b = canonical_name(name_b);
    if canonical_a.is_empty() || canonical_b.is_empty() {
        return None;
    }
    if canonical_a == canonical_b {
        return Some(MatchConfidence::High);
    }
    let tokens_a: HashSet<&str> = canonical_a.split_whitespace().collect();
    let tokens_b: HashSet<&str> = canonical_b.split_whitespace().collect();
    let intersection = tokens_a.intersection(&tokens_b).count();
    let union = tokens_a.union(&tokens_b).count();
    if intersection > 0 && intersection * 4 >= union * 3 {
        return Some(MatchConfidence::Medium);
    }
    let shorter = canonical_a.len().min(canonical_b.len());
    if shorter >= 4 && (canonical_a.contains(&canonical_b) || canonical_b.contains(&canonical_a)) {
        return Some(MatchConfidence::Medium);
    }
    None
}

/// Builds an `ed2k://|file|...|/` link, escaping characters that would break
/// the pipe-delimited wire syntax.
pub fn format_ed2k_link(name: &str, size: u64, file_hash: &[u8; 16]) -> String {
    let safe_name: String = name
        .chars()
        .map(|ch| match ch {
            '|' | '\r' | '\n' => '_',
            other => other,
        })
        .collect();
    let mut hash_hex = String::with_capacity(32);
    for byte in file_hash {
        use std::fmt::Write as _;
        let _ = write!(hash_hex, "{byte:02X}");
    }
    format!("ed2k://|file|{safe_name}|{size}|{hash_hex}|/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_names_match_case_and_separator_differences() {
        assert_eq!(
            match_confidence(
                "Ubuntu 26.04 Desktop amd64.iso",
                100,
                "ubuntu-26.04-desktop-amd64.iso",
                100
            ),
            Some(MatchConfidence::High)
        );
        assert_eq!(
            match_confidence("The.Movie.(2024).mkv", 1000, "the movie 2024 mkv", 1000),
            Some(MatchConfidence::High)
        );
        assert_eq!(
            match_confidence(
                "The.Movie.2024.1080p.mkv",
                1000,
                "The Movie 2024 1080p.mkv",
                1000
            ),
            Some(MatchConfidence::High)
        );
    }

    #[test]
    fn rejects_size_or_unrelated_name_mismatches() {
        assert_eq!(match_confidence("same.bin", 100, "same.bin", 101), None);
        assert_eq!(match_confidence("same.bin", 0, "same.bin", 0), None);
        assert_eq!(match_confidence("alpha.bin", 100, "beta.bin", 100), None);
        assert_eq!(match_confidence("", 100, "", 100), None);
    }

    #[test]
    fn medium_confidence_for_partial_token_overlap_and_containment() {
        assert_eq!(
            match_confidence("Movie.2024.mkv", 100, "Movie 2024 1080p.mkv", 100),
            Some(MatchConfidence::Medium)
        );
        assert_eq!(
            match_confidence("ubuntu-26.04.iso", 100, "ubuntu-26.04-desktop.iso", 100),
            Some(MatchConfidence::Medium)
        );
    }

    #[test]
    fn formats_ed2k_link_with_uppercase_hash_and_safe_name() {
        let hash = [0xAB; 16];
        assert_eq!(
            format_ed2k_link("a|b\n.bin", 42, &hash),
            format!("ed2k://|file|a_b_.bin|42|{}|/", "AB".repeat(16))
        );
    }
}
