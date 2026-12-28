use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Background {
    Color { color: String },
    Gradient { from: String, to: String, angle: u16 },
    Image { path: String, dim: u8 },
}

/// How one slide replaces another. Belongs to the theme, not a global setting, so a quiet Lent
/// theme can stay on a slow fade while a livelier one pushes slides in from the side.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Transition {
    /// "cut" | "fade" | "slide"
    pub kind: String,
    pub ms: u32,
}
impl Default for Transition {
    fn default() -> Self { Self { kind: "fade".into(), ms: 180 } }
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
    pub transition: Transition,
    pub built_in: bool,
}

impl Default for Theme {
    fn default() -> Self { built_in().remove(0) }
}

pub fn built_in() -> Vec<Theme> {
    let t = |id: &str, name: &str, bg: Background, font: &str, text: &str, accent: &str, align: &str, shadow: bool| Theme {
        id: id.into(), name: name.into(), background: bg, font: font.into(), text: text.into(), accent: accent.into(),
        align: align.into(), position: "middle".into(), max_size: 9.0, shadow, transition: Transition::default(), built_in: true,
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
        t("midnight", "Midnight", g("#0b0f17", "#0a2e3a", 170), "sans", "#e6e9f0", "#9db4e0", "center", false),
        t("dusk", "Dusk", g("#472128", "#1a0e2e", 170), "serif", "#f2e9e7", "#e3b6c2", "center", false),
        t("psalter", "Psalter", g("#f3ecda", "#c9a35f", 180), "serif", "#2a2118", "#8c5a2b", "center", false),
        // Plain white stays flat on purpose, the light twin of Plain black.
        t("plainwhite", "Plain white", c("#f5f5f2"), "sans", "#101010", "#555555", "center", false),
        t("vigil", "Vigil", g("#1c1712", "#3a1510", 190), "serif", "#f1e8d9", "#b97b45", "center", false),
        t("pine", "Pine", g("#0e1712", "#081c2e", 180), "sans", "#e6ede7", "#bcd98f", "center", false),
        t("mist", "Mist", g("#edf0f4", "#8fa3b8", 180), "sans", "#1c2431", "#39577c", "center", false),
        t("gazette", "Gazette", g("#f3efe6", "#2b2420", 170), "serif", "#241f1a", "#a85d2e", "center", false),
        t("noon", "Noon", g("#ffffff", "#bcd4ea", 165), "sans", "#0a0a0a", "#2f6fb3", "center", false),
        t("watch", "Watch", g("#0b0d0c", "#0f3322", 175), "sans", "#d4ded6", "#79d9a0", "center", false),
        t("candlelight", "Candlelight", g("#0a0a0a", "#4a2f14", 200), "serif", "#f3ede2", "#c9a66b", "center", false),
        t("canvas", "Canvas", g("#f5f3f0", "#c7b9a8", 180), "sans", "#201e1c", "#2f7a6e", "center", false),
        t("scholar", "Scholar", g("#efe6d4", "#5a4a30", 180), "serif", "#2e2015", "#2f6b63", "center", false),
        t("bulletin", "Bulletin", g("#17181a", "#3a1012", 165), "sans", "#f1f0ec", "#e0922f", "center", false),
        t("welcome", "Welcome", g("#f6f1ea", "#e3a988", 160), "sans", "#2b2724", "#e08a6b", "center", false),
        t("indigo", "Indigo", g("#10151c", "#0f4c75", 170), "sans", "#edf1f5", "#5ab0e0", "center", false),
        t("pulpit", "Pulpit", g("#1b1815", "#4a3318", 190), "serif", "#ede6d8", "#d1a848", "center", false),
        t("meridian", "Meridian", g("#edeae3", "#a8714a", 180), "sans", "#141a22", "#c17a4a", "center", false),
        t("chronicle", "Chronicle", g("#f3eee2", "#7a5a33", 180), "serif", "#1b1712", "#8a4a2e", "center", false),
        t("bookmark", "Bookmark", g("#18181a", "#3d2416", 200), "serif", "#e7e4de", "#c7b89a", "center", false),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_theme_keeps_the_old_fade_by_default() {
        for theme in built_in() {
            assert_eq!(theme.transition.kind, "fade", "{}", theme.id);
            assert_eq!(theme.transition.ms, 180, "{}", theme.id);
        }
    }

    #[test]
    fn a_theme_saved_before_transitions_existed_still_loads() {
        // No "transition" key at all, as an old settings.json would have.
        let old = r##"{"id":"evening","name":"Evening service","background":{"kind":"color","color":"#000"},
            "font":"serif","text":"#fff","accent":"#fff","align":"center","position":"middle","maxSize":9,"shadow":false,"builtIn":true}"##;
        let theme: Theme = serde_json::from_str(old).unwrap();
        assert_eq!(theme.transition, Transition::default());
    }
}
