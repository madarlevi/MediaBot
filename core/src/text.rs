//! Title normalisation and similarity.
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

/// Replace accented letters by their base letter; everything else is kept.
pub fn strip_accents(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.nfd().filter(|c| !is_combining_mark(*c)) {
        match c {
            'ø' => out.push('o'),
            'Ø' => out.push('O'),
            'ł' => out.push('l'),
            'Ł' => out.push('L'),
            'đ' => out.push('d'),
            'Đ' => out.push('D'),
            'ı' => out.push('i'),
            'ß' => out.push_str("ss"),
            'æ' => out.push_str("ae"),
            'Æ' => out.push_str("AE"),
            'œ' => out.push_str("oe"),
            'Œ' => out.push_str("OE"),
            '’' | '‘' => out.push('\''),
            '“' | '”' | '„' => out.push('"'),
            '–' | '—' => out.push('-'),
            '…' => out.push_str("..."),
            c => out.push(c),
        }
    }
    out
}

/// Comparison key: accent-free, lower case, words separated by one space.
pub fn normalize(s: &str) -> String {
    let s = strip_accents(s).to_lowercase().replace('&', " and ").replace(['\'', '`'], "");
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

fn levenshtein(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + (ca != cb) as usize).min(cur + 1).min(row[j] + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

/// 0.0 ..= 1.0; 1.0 only when the normalised titles are equal.
pub fn similarity(a: &str, b: &str) -> f64 {
    let (a, b) = (normalize(a), normalize(b));
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    let (ca, cb): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let lev = 1.0 - levenshtein(&ca, &cb) as f64 / ca.len().max(cb.len()) as f64;
    let (wa, wb): (Vec<&str>, Vec<&str>) = (a.split(' ').collect(), b.split(' ').collect());
    let common = wa.iter().filter(|w| wb.contains(w)).count() as f64;
    let dice = 2.0 * common / (wa.len() + wb.len()) as f64;
    lev.max(dice * 0.95).min(0.99)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hungarian_accents() {
        assert_eq!(strip_accents("Árvíztűrő tükörfúrógép"), "Arvizturo tukorfurogep");
        assert_eq!(normalize("Macskafogó!"), "macskafogo");
        assert_eq!(similarity("Totál szívás", "total szivas"), 1.0);
    }
    #[test]
    fn similarity_orders_sensibly() {
        assert!(similarity("Firefly", "Firefly Lane") < 0.85);
        assert!(similarity("Game of Thrones", "The Game") < 0.6);
        assert!(similarity("Marvel's Daredevil", "Marvels Daredevil") == 1.0);
        assert_eq!(similarity("", "x"), 0.0);
    }
}
