//! Finding an issue or a command by what the user types, accents or not.

/// Lower case without Vietnamese accents, so "cong no" finds "Công nợ".
pub fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        // Combining accents, as some keyboards send them.
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(plain)
        .collect()
}

fn plain(c: char) -> char {
    const LETTERS: [(char, &str); 7] = [
        ('a', "àáảãạăằắẳẵặâầấẩẫậ"),
        ('e', "èéẻẽẹêềếểễệ"),
        ('i', "ìíỉĩị"),
        ('o', "òóỏõọôồốổỗộơờớởỡợ"),
        ('u', "ùúủũụưừứửữự"),
        ('y', "ỳýỷỹỵ"),
        ('d', "đ"),
    ];
    let found = LETTERS.iter().find(|(_, accented)| accented.contains(c));
    found.map_or(c, |(plain, _)| *plain)
}

/// `#12` or `12` finds ids starting with 12; words are found in `text` in any order.
pub fn matches(id: u32, text: &str, query: &str) -> bool {
    let query = query.trim();
    let number = query.strip_prefix('#').unwrap_or(query);
    if is_number(number) && id.to_string().starts_with(number) {
        return true;
    }
    let text = fold(text);
    fold(query)
        .split_whitespace()
        .all(|word| text.contains(word))
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// Worth asking Redmine: a number, or two letters or more.
pub fn searchable(query: &str) -> bool {
    let query = query.trim();
    is_number(query.strip_prefix('#').unwrap_or(query)) || query.chars().count() >= 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_without_accents_and_by_number() {
        assert_eq!(fold("Đổi CÔNG NỢ Ưu Ỹ"), "doi cong no uu y");
        // As some keyboards send it: letters followed by combining accents.
        assert_eq!(fold("Co\u{302}ng no\u{31b}\u{323}"), "cong no");

        let found = |q| matches(1234, "Sửa feedback công nợ", q);
        assert!(found("#12") && found("1234") && found(""));
        assert!(!found("234") && !found("#13"));
        assert!(found("no cong") && found("  SUA "));
        assert!(!found("cong nghe"));
        assert!(matches(5, "Sprint 12", "12"), "a number may be in the name");

        assert!(searchable("#1") && searchable("7") && searchable("ab"));
        assert!(!searchable("a") && !searchable("") && !searchable("#"));
    }
}
