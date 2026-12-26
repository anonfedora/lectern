//! Reads verse text out of USFM, the format Bible translators publish in.
use crate::bible::Verse;
use crate::books::USFM;

/// Paragraph markers whose own text is not part of a verse: titles, headings, introductions.
const SKIP: [&str; 22] = ["h", "toc1", "toc2", "toc3", "mt", "mt1", "mt2", "mt3", "ms", "ms1", "mr", "s", "s1", "s2", "s3", "sr", "r", "d", "sp", "cl", "rem", "ide"];

pub fn parse(src: &str) -> Vec<Verse> {
    let mut out: Vec<Verse> = Vec::new();
    let (mut book, mut chapter, mut verse, mut skipping, mut note) = (0u8, 0u16, 0u16, true, None::<String>);
    let mut parts = src.split('\\');
    parts.next();
    for p in parts {
        let end = p.find(|c: char| c.is_whitespace() || c == '*').unwrap_or(p.len());
        let closing = p[end..].starts_with('*');
        let marker = p[..end].trim_start_matches('+');
        let text = &p[(end + closing as usize).min(p.len())..];
        if let Some(n) = &note {
            if closing && marker == n { note = None; push(&mut out, book, chapter, verse, skipping, text); }
            continue;
        }
        match marker {
            _ if closing => push(&mut out, book, chapter, verse, skipping, text),
            "f" | "x" | "fe" | "fig" => note = Some(marker.into()),
            "id" => { book = USFM.iter().position(|u| text.trim_start().starts_with(u)).map_or(0, |i| i as u8 + 1); skipping = true; }
            "c" => { chapter = lead(text); verse = 0; skipping = true; }
            "v" => {
                verse = lead(text);
                skipping = false;
                let t = text.trim_start();
                let t = t.split_once(char::is_whitespace).map_or("", |x| x.1);
                if book > 0 && chapter > 0 && verse > 0 { out.push(Verse { book, chapter, verse, text: String::new() }); }
                push(&mut out, book, chapter, verse, false, t);
            }
            m if SKIP.contains(&m) || m.starts_with('i') && m.len() <= 4 && m != "it" => skipping = true,
            // Word-level markers carry attributes after a bar: \\w grace|strong="H2580"\\w*
            "w" | "nd" | "wj" | "add" | "qs" | "bk" | "it" | "bd" | "em" | "sc" | "tl" | "pn" | "k" | "sls" => push(&mut out, book, chapter, verse, skipping, text.split('|').next().unwrap_or("")),
            // Any other paragraph marker (p, m, q1, li1, b …) carries the verse on.
            _ => { skipping = verse == 0; push(&mut out, book, chapter, verse, skipping, &format!(" {text}")); }
        }
    }
    for v in &mut out { v.text = v.text.split_whitespace().collect::<Vec<_>>().join(" "); }
    out.retain(|v| !v.text.is_empty());
    out
}

fn lead(s: &str) -> u16 { s.trim_start().chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0) }

fn push(out: &mut [Verse], book: u8, chapter: u16, verse: u16, skipping: bool, text: &str) {
    if skipping { return; }
    if let Some(v) = out.last_mut() { if (v.book, v.chapter, v.verse) == (book, chapter, verse) { v.text.push_str(text); } }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_usfm() {
        let s = "\\id PSA Hausa\n\\h Zabura\n\\mt1 Zabura\n\\c 23\n\\s1 Heading\n\\d Zabura ta Dawuda.\n\\q1\n\\v 1 \\nd Ubangiji\\nd* ne yake\\f + \\fr 23.1 \\ft note \\+wh x\\+wh* y\\f* kiwona,\n\\q2 ba zan rasa ba.\n\\s1 Another heading\n\\p\n\\v 2-3 \\w Yana|strong=\"H1\"\\w* sa ni\n";
        let v = super::parse(s);
        assert_eq!(v.len(), 2);
        assert_eq!((v[0].book, v[0].chapter, v[0].verse, v[0].text.as_str()), (19, 23, 1, "Ubangiji ne yake kiwona, ba zan rasa ba."));
        assert_eq!((v[1].verse, v[1].text.as_str()), (2, "Yana sa ni"));
    }
}
