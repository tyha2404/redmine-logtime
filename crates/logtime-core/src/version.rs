//! Comparing released versions.

/// `a` is newer than `b`, both dotted numbers with or without a leading "v". A part that is not a
/// number counts as 0, so an odd tag never looks newer than it is.
pub fn is_newer(a: &str, b: &str) -> bool {
    let parts = |text: &str| -> Vec<u64> {
        let text = text.trim().trim_start_matches('v');
        text.split('.').map(|p| p.parse().unwrap_or(0)).collect()
    };
    let (a, b) = (parts(a), parts(b));
    let at = |parts: &[u64], n: usize| parts.get(n).copied().unwrap_or(0);
    let longest = a.len().max(b.len());
    let first_difference = (0..longest).map(|n| (at(&a, n), at(&b, n)));
    first_difference
        .into_iter()
        .find(|(a, b)| a != b)
        .is_some_and(|(a, b)| a > b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        for (a, b) in [
            ("0.12.0", "0.11.1"),
            ("0.11.10", "0.11.9"),
            ("v1.0", "0.99.9"),
        ] {
            assert!(is_newer(a, b), "{a} > {b}");
            assert!(!is_newer(b, a), "{b} < {a}");
        }
        for same in ["0.11.1", "v0.11.1", "0.11.1.0"] {
            assert!(!is_newer(same, "0.11.1"), "{same}");
        }
        assert!(!is_newer("nightly", "0.11.1"));
    }
}
