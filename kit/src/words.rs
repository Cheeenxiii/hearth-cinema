//! How names are compared with what is typed.

use icu_normalizer::DecomposingNormalizerBorrowed;

/// The letters and the digits alone, without accents nor capitals, and a space
/// between the words.
pub fn words_of(text: &str) -> String {
    let mut words = String::with_capacity(text.len());
    for letter in DecomposingNormalizerBorrowed::new_nfkd().normalize_iter(text.chars()) {
        match letter {
            // The accents, now on their own, and the apostrophes.
            '\u{300}'..='\u{36f}' | '\'' | '’' => {}
            'œ' | 'Œ' => words.push_str("oe"),
            'æ' | 'Æ' => words.push_str("ae"),
            'ß' => words.push_str("ss"),
            'þ' | 'Þ' => words.push_str("th"),
            'ø' | 'Ø' => words.push('o'),
            'ł' | 'Ł' => words.push('l'),
            'đ' | 'Đ' | 'ð' | 'Ð' => words.push('d'),
            'ı' => words.push('i'),
            letter if letter.is_alphanumeric() => words.extend(letter.to_lowercase()),
            _ if words.is_empty() || words.ends_with(' ') => {}
            _ => words.push(' '),
        }
    }
    words.truncate(words.trim_end().len());
    words
}

/// Whether `text` starts a word of `name`, and goes on to the words after it. Both
/// are as [`words_of`] gives them.
pub fn has_word(name: &str, text: &str) -> bool {
    name.match_indices(text)
        .any(|(at, _)| at == 0 || name[..at].ends_with(' '))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_compared_without_its_accents_nor_its_signs() {
        assert_eq!(words_of("L’Été dernier"), "lete dernier");
        assert_eq!(words_of("  Le Cœur — Miłość ! "), "le coeur milosc");
        assert_eq!(words_of("AC/DC"), "ac dc");
    }

    #[test]
    fn a_text_starts_at_a_word() {
        assert!(has_word("la derniere vague", "der"));
        assert!(has_word("la derniere vague", "derniere v"));
        assert!(!has_word("la derniere vague", "ague"));
    }
}
