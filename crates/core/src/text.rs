/// Lower-cases, maps Hausa hooked letters and accents to plain ones and drops
/// apostrophes, so "kauna" finds "ƙauna" and "yaku" finds "Yaƙu".
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(|c| c.to_lowercase()) {
        match c {
            'ɓ' => out.push('b'),
            'ɗ' => out.push('d'),
            'ƙ' => out.push('k'),
            'ƴ' => out.push('y'),
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'ā' | 'ă' => out.push('a'),
            'è' | 'é' | 'ê' | 'ë' | 'ē' => out.push('e'),
            'ì' | 'í' | 'î' | 'ï' | 'ī' => out.push('i'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ō' | 'ọ' => out.push('o'),
            'ù' | 'ú' | 'û' | 'ü' | 'ū' => out.push('u'),
            'ẹ' => out.push('e'),
            'ṣ' => out.push('s'),
            '\'' | '’' | '‘' | 'ʼ' | '`' => {}
            '\u{0300}'..='\u{036f}' => {}
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn folds_hausa() {
        assert_eq!(super::fold("Ƙauna, waɗansu ƙuri’a"), "kauna, wadansu kuria");
    }
}
