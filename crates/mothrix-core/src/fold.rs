// SPDX-License-Identifier: MPL-2.0

//! Text made alike for finding it: what is typed on a keyboard without
//! the letter finds the name or word that has it. "noel" finds "Noël",
//! "muller" and "mueller" find "Müller", "strasse" finds "Straße". Used
//! wherever something is found by typing (messages, rooms, people).

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// Letters that do not come apart into a base letter and a mark.
fn plain(c: char) -> Option<&'static str> {
    Some(match c {
        'ß' => "ss",
        'æ' => "ae",
        'œ' => "oe",
        'ø' => "o",
        'ł' => "l",
        'đ' | 'ð' => "d",
        'þ' => "th",
        'ı' => "i",
        _ => return None,
    })
}

/// `text` in lower case with every letter as its base letter: no
/// accents, umlauts or other marks. What is typed is folded once, and
/// looked for with [`has`] and [`starts`].
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match plain(c) {
            Some(letters) => out.push_str(letters),
            None => out.extend(c.nfd().filter(|c| !is_combining_mark(*c))),
        }
    }
    out
}

/// One character of [`fold`] for each character of `text`, for finding
/// where in it something is (a letter that folds to two keeps its first).
pub fn fold_each(c: char) -> char {
    let lower = c.to_lowercase().next().unwrap_or(c);
    match plain(lower) {
        Some(letters) => letters.chars().next().unwrap_or(lower),
        None => lower
            .nfd()
            .find(|c| !is_combining_mark(*c))
            .unwrap_or(lower),
    }
}

/// As [`fold`], but with the German umlauts as they are written without
/// them: ä, ö, ü as ae, oe, ue.
fn spelled_out(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'ä' => out.push_str("ae"),
            'ö' => out.push_str("oe"),
            'ü' => out.push_str("ue"),
            c => out.push_str(&fold(c.encode_utf8(&mut [0; 4]))),
        }
    }
    out
}

/// Whether `text` has `needle` in it (`needle` folded already): by its
/// base letters, or with its umlauts spelled out.
pub fn has(text: &str, needle: &str) -> bool {
    fold(text).contains(needle) || (umlauts(text) && spelled_out(text).contains(needle))
}

/// Whether `text` starts with `needle` (folded already), likewise.
pub fn starts(text: &str, needle: &str) -> bool {
    fold(text).starts_with(needle) || (umlauts(text) && spelled_out(text).starts_with(needle))
}

fn umlauts(text: &str) -> bool {
    text.contains(['ä', 'ö', 'ü', 'Ä', 'Ö', 'Ü'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_fold_to_their_base_letters_in_lower_case() {
        assert_eq!(fold("Noël"), "noel");
        assert_eq!(fold("MÜLLER Straße"), "muller strasse");
        assert_eq!(
            fold("Æsop, Łódź, Søren, Đorđe"),
            "aesop, lodz, soren, dorde"
        );
        // Written with a mark of its own (e and a combining diaeresis).
        assert_eq!(fold("Noe\u{308}l"), "noel");
        // What has no marks stays, other scripts too.
        assert_eq!(fold("lunch 12:30 🍲 Привет"), "lunch 12:30 🍲 привет");
        assert_eq!("Zoë ß".chars().map(fold_each).collect::<String>(), "zoe s");
    }

    #[test]
    fn what_is_typed_without_the_letter_finds_it() {
        assert!(has("Noël Dupont", &fold("noel")));
        assert!(has("Noël Dupont", &fold("Noël")));
        assert!(has("Noel", &fold("noël")));
        // An umlaut by its base letter and as it is spelled out.
        assert!(has("Jürgen Müller", &fold("muller")));
        assert!(has("Jürgen Müller", &fold("mueller")));
        assert!(starts("Jürgen Müller", &fold("juer")));
        assert!(starts("Österreich", &fold("os")) && starts("Österreich", &fold("oest")));
        assert!(!starts("Jürgen Müller", &fold("mull")));
        assert!(!has("Muller", &fold("mueller")));
        assert!(!has("Noël", &fold("nol")));
    }
}
