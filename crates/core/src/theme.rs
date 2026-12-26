use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Background {
    Color { color: String },
    Gradient { from: String, to: String, angle: u16 },
    Image { path: String, dim: u8 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub background: Background,
    /// "serif" (Gentium Book Plus) or "sans" (Fira Sans). Both carry ɓ ɗ ƙ ƴ.
    pub font: String,
    pub text: String,
    pub accent: String,
    /// left | center
    pub align: String,
    /// top | middle | bottom
    pub position: String,
    /// Largest text size, as a percentage of screen height. Long verses shrink from here.
    pub max_size: f32,
    pub shadow: bool,
    pub built_in: bool,
}

impl Default for Theme {
    fn default() -> Self { built_in().remove(0) }
}

pub fn built_in() -> Vec<Theme> {
    let t = |id: &str, name: &str, bg: Background, font: &str, text: &str, accent: &str, align: &str, shadow: bool| Theme {
        id: id.into(), name: name.into(), background: bg, font: font.into(), text: text.into(), accent: accent.into(),
        align: align.into(), position: "middle".into(), max_size: 9.0, shadow, built_in: true,
    };
    let g = |from: &str, to: &str, angle| Background::Gradient { from: from.into(), to: to.into(), angle };
    let c = |x: &str| Background::Color { color: x.into() };
    vec![
        t("evening", "Evening service", g("#1d2a5c", "#4b2350", 160), "serif", "#ffffff", "#f3c987", "center", false),
        t("harmattan", "Harmattan", g("#6b4226", "#2b2020", 190), "serif", "#fff6e6", "#ffd08a", "center", false),
        t("hymnboard", "Hymn board", c("#1c1c1c"), "sans", "#ffffff", "#f2c14e", "left", false),
        t("daylight", "Daylight", c("#f7f8fa"), "serif", "#14213d", "#8a2f1d", "center", false),
        t("river", "River", g("#0b4a5e", "#0a2540", 180), "sans", "#ffffff", "#9fe0d6", "center", false),
        t("black", "Plain black", c("#000000"), "sans", "#ffffff", "#d0d4da", "center", false),
        t("midnight", "Midnight", c("#0b0f17"), "sans", "#e6e9f0", "#9db4e0", "center", false),
        t("dusk", "Dusk", c("#472128"), "serif", "#f2e9e7", "#e3b6c2", "center", false),
        t("psalter", "Psalter", c("#f3ecda"), "serif", "#2a2118", "#8c5a2b", "center", false),
        t("plainwhite", "Plain white", c("#f5f5f2"), "sans", "#101010", "#555555", "center", false),
        t("vigil", "Vigil", c("#1c1712"), "serif", "#f1e8d9", "#b97b45", "center", false),
        t("pine", "Pine", c("#0e1712"), "sans", "#e6ede7", "#bcd98f", "center", false),
        t("mist", "Mist", c("#edf0f4"), "sans", "#1c2431", "#39577c", "center", false),
        t("gazette", "Gazette", c("#f3efe6"), "serif", "#241f1a", "#a85d2e", "center", false),
        t("noon", "Noon", c("#ffffff"), "sans", "#0a0a0a", "#2f6fb3", "center", false),
        t("watch", "Watch", c("#0b0d0c"), "sans", "#d4ded6", "#79d9a0", "center", false),
        t("candlelight", "Candlelight", c("#0a0a0a"), "serif", "#f3ede2", "#c9a66b", "center", false),
        t("canvas", "Canvas", c("#f5f3f0"), "sans", "#201e1c", "#2f7a6e", "center", false),
        t("scholar", "Scholar", c("#efe6d4"), "serif", "#2e2015", "#2f6b63", "center", false),
        t("bulletin", "Bulletin", c("#17181a"), "sans", "#f1f0ec", "#e0922f", "center", false),
        t("welcome", "Welcome", c("#f6f1ea"), "sans", "#2b2724", "#e08a6b", "center", false),
        t("indigo", "Indigo", c("#10151c"), "sans", "#edf1f5", "#5ab0e0", "center", false),
        t("pulpit", "Pulpit", c("#1b1815"), "serif", "#ede6d8", "#d1a848", "center", false),
        t("meridian", "Meridian", c("#edeae3"), "sans", "#141a22", "#c17a4a", "center", false),
        t("chronicle", "Chronicle", c("#f3eee2"), "serif", "#1b1712", "#8a4a2e", "center", false),
        t("bookmark", "Bookmark", c("#18181a"), "serif", "#e7e4de", "#c7b89a", "center", false),
    ]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Logo {
    pub path: Option<String>,
    /// Show the mark in a corner over every slide.
    pub watermark: bool,
    /// tl | tr | bl | br
    pub corner: String,
    /// Percentage of screen height
    pub size: f32,
    /// 10..=100
    pub opacity: u8,
}
impl Default for Logo {
    fn default() -> Self { Self { path: None, watermark: false, corner: "br".into(), size: 10.0, opacity: 70 } }
}
