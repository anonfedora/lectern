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
