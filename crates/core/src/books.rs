use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Book {
    /// 1..=66
    pub id: u8,
    pub name: &'static str,
    pub hausa: &'static str,
    pub chapters: u8,
    /// Folded short forms and other spellings. Numbered books list them without the number.
    #[serde(skip)]
    pub aliases: &'static [&'static str],
}

macro_rules! books { ($(($id:expr, $n:expr, $h:expr, $c:expr, [$($a:expr),*])),* $(,)?) => {
    pub const BOOKS: [Book; 66] = [$(Book { id: $id, name: $n, hausa: $h, chapters: $c, aliases: &[$($a),*] }),*];
}}

books![
    (1, "Genesis", "Farawa", 50, ["gen", "ge", "gn"]),
    (2, "Exodus", "Fitowa", 40, ["ex", "exo", "exod"]),
    (3, "Leviticus", "Firistoci", 27, ["lev", "lv"]),
    (4, "Numbers", "Ƙidaya", 36, ["num", "nm", "number"]),
    (5, "Deuteronomy", "Maimaitawar Shari’a", 34, ["deut", "dt", "maimaitawa"]),
    (6, "Joshua", "Yoshuwa", 24, ["josh", "jos"]),
    (7, "Judges", "Mahukunta", 21, ["judg", "jdg", "alkalai"]),
    (8, "Ruth", "Rut", 4, ["ru"]),
    (9, "1 Samuel", "1 Sama’ila", 31, ["sam", "sa", "sm"]),
    (10, "2 Samuel", "2 Sama’ila", 24, ["sam", "sa", "sm"]),
    (11, "1 Kings", "1 Sarakuna", 22, ["kgs", "ki", "king"]),
    (12, "2 Kings", "2 Sarakuna", 25, ["kgs", "ki", "king"]),
    (13, "1 Chronicles", "1 Tarihi", 29, ["chr", "chron", "ch", "chronicle"]),
    (14, "2 Chronicles", "2 Tarihi", 36, ["chr", "chron", "ch", "chronicle"]),
    (15, "Ezra", "Ezra", 10, ["ezr"]),
    (16, "Nehemiah", "Nehemiya", 13, ["neh"]),
    (17, "Esther", "Esta", 10, ["est", "esth"]),
    (18, "Job", "Ayuba", 42, ["jb"]),
    (19, "Psalms", "Zabura", 150, ["ps", "psa", "psalm", "pss", "pslm", "salm"]),
    (20, "Proverbs", "Karin Magana", 31, ["prov", "pr", "prv", "proverb", "misalai"]),
    (21, "Ecclesiastes", "Mai Wa’azi", 12, ["eccl", "ecc", "eccles", "mai hadishi"]),
    (22, "Song of Solomon", "Waƙar Waƙoƙi", 8, ["song", "sos", "song of songs", "songs of solomon", "waka"]),
    (23, "Isaiah", "Ishaya", 66, ["isa", "is"]),
    (24, "Jeremiah", "Irmiya", 52, ["jer"]),
    (25, "Lamentations", "Makoki", 5, ["lam", "lamentation"]),
    (26, "Ezekiel", "Ezekiyel", 48, ["ezek", "eze", "ezk"]),
    (27, "Daniel", "Daniyel", 12, ["dan", "dn"]),
    (28, "Hosea", "Hosiya", 14, ["hos", "yusha"]),
    (29, "Joel", "Yowel", 3, ["jl"]),
    (30, "Amos", "Amos", 9, ["am"]),
    (31, "Obadiah", "Obadiya", 1, ["ob", "obad"]),
    (32, "Jonah", "Yona", 4, ["jon", "yunana"]),
    (33, "Micah", "Mika", 7, ["mic"]),
    (34, "Nahum", "Nahum", 3, ["nah"]),
    (35, "Habakkuk", "Habakkuk", 3, ["hab", "habakuk"]),
    (36, "Zephaniah", "Zefaniya", 3, ["zeph", "zep"]),
    (37, "Haggai", "Haggai", 2, ["hag"]),
    (38, "Zechariah", "Zakariya", 14, ["zech", "zec", "zachariah"]),
    (39, "Malachi", "Malaki", 4, ["mal"]),
    (40, "Matthew", "Mattiyu", 28, ["matt", "mt", "mat", "mathew", "matta"]),
    (41, "Mark", "Markus", 16, ["mk", "mrk"]),
    (42, "Luke", "Luka", 24, ["lk", "luk"]),
    (43, "John", "Yohanna", 21, ["jn", "jhn", "joh"]),
    (44, "Acts", "Ayyukan Manzanni", 28, ["ac", "act", "acts of the apostles", "ayyukan", "ayyukan manzani"]),
    (45, "Romans", "Romawa", 16, ["rom", "ro", "rm", "roman"]),
    (46, "1 Corinthians", "1 Korintiyawa", 16, ["cor", "co", "corinthian", "korintiyawa"]),
    (47, "2 Corinthians", "2 Korintiyawa", 13, ["cor", "co", "corinthian", "korintiyawa"]),
    (48, "Galatians", "Galatiyawa", 6, ["gal", "galatian"]),
    (49, "Ephesians", "Afisawa", 6, ["eph", "ephesian"]),
    (50, "Philippians", "Filibbiyawa", 4, ["phil", "php", "philippian", "philipians", "filibiyawa"]),
    (51, "Colossians", "Kolosiyawa", 4, ["col", "colossian", "kolossiyawa"]),
    (52, "1 Thessalonians", "1 Tessalonikawa", 5, ["thess", "th", "thes", "thessalonian", "tasalonikawa"]),
    (53, "2 Thessalonians", "2 Tessalonikawa", 3, ["thess", "th", "thes", "thessalonian", "tasalonikawa"]),
    (54, "1 Timothy", "1 Timoti", 6, ["tim", "ti", "timotawus"]),
    (55, "2 Timothy", "2 Timoti", 4, ["tim", "ti", "timotawus"]),
    (56, "Titus", "Titus", 3, ["tit"]),
    (57, "Philemon", "Filemon", 1, ["phlm", "phm"]),
    (58, "Hebrews", "Ibraniyawa", 13, ["heb", "hebrew"]),
    (59, "James", "Yaƙub", 5, ["jas", "jm", "yakubu"]),
    (60, "1 Peter", "1 Bitrus", 5, ["pet", "pe", "pt"]),
    (61, "2 Peter", "2 Bitrus", 3, ["pet", "pe", "pt"]),
    (62, "1 John", "1 Yohanna", 5, ["jn", "jhn", "joh"]),
    (63, "2 John", "2 Yohanna", 1, ["jn", "jhn", "joh"]),
    (64, "3 John", "3 Yohanna", 1, ["jn", "jhn", "joh"]),
    (65, "Jude", "Yahuda", 1, ["jud", "yahuza"]),
    (66, "Revelation", "Ru’uya ta Yohanna", 22, ["rev", "rv", "re", "revelations", "ruya", "ruuya", "wahayi"]),
];

/// USFM codes in canonical order, as used by the open text sources.
pub const USFM: [&str; 66] = [
    "GEN", "EXO", "LEV", "NUM", "DEU", "JOS", "JDG", "RUT", "1SA", "2SA", "1KI", "2KI", "1CH", "2CH", "EZR", "NEH",
    "EST", "JOB", "PSA", "PRO", "ECC", "SNG", "ISA", "JER", "LAM", "EZK", "DAN", "HOS", "JOL", "AMO", "OBA", "JON",
    "MIC", "NAM", "HAB", "ZEP", "HAG", "ZEC", "MAL", "MAT", "MRK", "LUK", "JHN", "ACT", "ROM", "1CO", "2CO", "GAL",
    "EPH", "PHP", "COL", "1TH", "2TH", "1TI", "2TI", "TIT", "PHM", "HEB", "JAS", "1PE", "2PE", "1JN", "2JN", "3JN",
    "JUD", "REV",
];

pub fn book(id: u8) -> Option<&'static Book> {
    BOOKS.get((id as usize).checked_sub(1)?)
}
