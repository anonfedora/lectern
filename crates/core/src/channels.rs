//! Parsing a channel-list playlist (M3U) for the "Open Network Stream" style browser.
//! See src-tauri/src/channels.rs for the network fetch and the window that plays one.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Channel {
    pub name: String,
    pub url: String,
    pub logo: Option<String>,
    pub group: Option<String>,
}

/// True for a real HLS manifest (one stream, maybe several bitrates to choose from) - never a
/// channel list. IPTV channel lists use #EXTINF too, but only HLS itself defines the #EXT-X-*
/// tags, so their presence always means "this is a stream to play", not "a list to browse".
pub fn is_hls_manifest(text: &str) -> bool {
    text.lines().any(|l| l.trim_start().starts_with("#EXT-X-"))
}

fn attr<'a>(attrs: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("{key}=\"");
    let i = attrs.find(&pat)? + pat.len();
    let j = i + attrs[i..].find('"')?;
    Some(&attrs[i..j])
}

/// A channel list: every #EXTINF line (its name, and tvg-logo/group-title if it gives them)
/// paired with the URL on the line after it. Stops at `most` instead of growing without limit.
pub fn parse_m3u(text: &str, most: usize) -> Vec<Channel> {
    let mut out = Vec::new();
    let mut pending: Option<(String, Option<String>, Option<String>)> = None;
    for line in text.lines() {
        let line = line.trim();
        if out.len() >= most { break; }
        if let Some(rest) = line.strip_prefix("#EXTINF:") {
            let (attrs, name) = rest.split_once(',').unwrap_or((rest, ""));
            pending = Some((name.trim().to_string(), attr(attrs, "tvg-logo").map(str::to_string), attr(attrs, "group-title").map(str::to_string)));
        } else if !line.is_empty() && !line.starts_with('#') {
            let (name, logo, group) = pending.take().unwrap_or_default();
            out.push(Channel { name: if name.is_empty() { line.to_string() } else { name }, url: line.to_string(), logo, group });
        }
    }
    out
}

/// Favoriting is a toggle, since the operator presses the same star whether adding or taking
/// away: already there (by url - a channel can be re-listed under a slightly different name
/// another source) means take it off, otherwise add it.
pub fn toggle_favorite(favorites: &mut Vec<Channel>, channel: Channel) {
    match favorites.iter().position(|c| c.url == channel.url) {
        Some(i) => { favorites.remove(i); }
        None => favorites.push(channel),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starring_a_channel_twice_adds_then_removes_it() {
        let mut favorites = vec![];
        let a = Channel { name: "A".into(), url: "http://a".into(), logo: None, group: None };
        toggle_favorite(&mut favorites, a.clone());
        assert_eq!(favorites, vec![a.clone()]);
        toggle_favorite(&mut favorites, a);
        assert!(favorites.is_empty());
    }

    #[test]
    fn parses_names_logos_and_groups_from_a_channel_list() {
        let m3u = "#EXTM3U\n#EXTINF:-1 tvg-logo=\"http://x/a.png\" group-title=\"News\",Channel A\nhttp://a.example/stream.m3u8\n#EXTINF:-1,Channel B\nhttp://b.example/stream.m3u8\n";
        let ch = parse_m3u(m3u, 100);
        assert_eq!(ch.len(), 2);
        assert_eq!(ch[0], Channel { name: "Channel A".into(), url: "http://a.example/stream.m3u8".into(), logo: Some("http://x/a.png".into()), group: Some("News".into()) });
        assert_eq!(ch[1], Channel { name: "Channel B".into(), url: "http://b.example/stream.m3u8".into(), logo: None, group: None });
    }

    #[test]
    fn a_url_with_no_name_falls_back_to_the_url_itself() {
        let ch = parse_m3u("#EXTM3U\nhttp://a.example/stream.m3u8\n", 100);
        assert_eq!(ch[0].name, "http://a.example/stream.m3u8");
    }

    #[test]
    fn stops_at_the_cap_instead_of_growing_without_limit() {
        let mut m3u = String::from("#EXTM3U\n");
        for i in 0..50 { m3u += &format!("#EXTINF:-1,Channel {i}\nhttp://x/{i}.m3u8\n"); }
        assert_eq!(parse_m3u(&m3u, 10).len(), 10);
    }

    #[test]
    fn a_real_hls_manifest_is_never_mistaken_for_a_channel_list() {
        let one_stream = "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:10\n#EXTINF:9.009,\nsegment0.ts\n";
        assert!(is_hls_manifest(one_stream));
        let multi_bitrate = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1280000\nlow/index.m3u8\n";
        assert!(is_hls_manifest(multi_bitrate));
    }

    #[test]
    fn an_iptv_channel_list_is_not_an_hls_manifest() {
        let m3u = "#EXTM3U\n#EXTINF:-1 group-title=\"News\",Channel A\nhttp://a.example/stream.m3u8\n";
        assert!(!is_hls_manifest(m3u));
    }
}
