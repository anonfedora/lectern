//! Talks to OBS Studio through obs-websocket 5, which comes with OBS 28 and later.

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};
use std::time::{Duration, Instant};
use tungstenite::{client, Message, WebSocket};

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// off | connecting | on | failed
    pub state: String,
    pub message: Option<String>,
    pub scenes: Vec<String>,
    pub scene: Option<String>,
    pub streaming: bool,
    pub recording: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Address { pub host: String, pub port: u16, #[serde(default)] pub password: String }
impl Default for Address { fn default() -> Self { Self { host: "127.0.0.1".into(), port: 4455, password: String::new() } } }

pub struct Obs { scenes: Sender<String>, stop: Arc<AtomicBool> }

impl Obs {
    /// Keeps trying until stopped, so OBS can be opened before or after Lectern.
    pub fn start(a: Address, tell: impl Fn(Status) + Send + 'static) -> Self {
        let (tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let halt = stop.clone();
        std::thread::spawn(move || {
            let mut st = Status { state: "connecting".into(), ..Default::default() };
            tell(st.clone());
            while !halt.load(Ordering::SeqCst) {
                let end = talk(&a, &rx, &halt, &mut st, &tell);
                if halt.load(Ordering::SeqCst) { return; }
                // Anything asked while OBS was away is stale by the time it is back.
                while rx.try_recv().is_ok() {}
                let (message, again) = match end { End::Refused(m) => (m, false), End::Lost(m) => (m, true) };
                st = Status { state: if again { "connecting" } else { "failed" }.into(), message: Some(message), ..Default::default() };
                tell(st.clone());
                if !again { return; }
                for _ in 0..30 { if halt.load(Ordering::SeqCst) { return; } std::thread::sleep(Duration::from_millis(100)); }
            }
        });
        Self { scenes: tx, stop }
    }
    /// Never waits, and never fails out loud: the projector matters more than the stream.
    pub fn scene(&self, name: &str) { let _ = self.scenes.send(name.into()); }
}
impl Drop for Obs { fn drop(&mut self) { self.stop.store(true, Ordering::SeqCst); } }

enum End { Lost(String), Refused(String) }

fn answer(password: &str, salt: &str, challenge: &str) -> String {
    let h = |s: String| B64.encode(Sha256::digest(s.as_bytes()));
    h(h(format!("{password}{salt}")) + challenge)
}

fn talk(a: &Address, rx: &Receiver<String>, halt: &AtomicBool, st: &mut Status, tell: &impl Fn(Status)) -> End {
    let lost = |m: &str| End::Lost(m.into());
    let away = "OBS isn’t answering. Open OBS, then turn on Tools, WebSocket Server Settings, Enable WebSocket server.";
    let Some(to) = (a.host.as_str(), a.port).to_socket_addrs().ok().and_then(|mut i| i.find(|x| x.is_ipv4())) else { return lost("That computer can’t be found on the network. Check the address.") };
    let Ok(tcp) = TcpStream::connect_timeout(&to, Duration::from_secs(3)) else { return lost(away) };
    let _ = tcp.set_read_timeout(Some(Duration::from_secs(4)));
    let _ = tcp.set_write_timeout(Some(Duration::from_secs(4)));
    let _ = tcp.set_nodelay(true);
    let Ok((mut ws, _)) = client(format!("ws://{}:{}", a.host, a.port), tcp) else { return lost("Something other than OBS is using that port. Check the port number in OBS.") };

    let Some(hello) = next(&mut ws).ok().flatten().filter(|m| m["op"] == 0) else { return lost(away) };
    // Bits: scenes 4, outputs 64
    let mut me = json!({"rpcVersion": 1, "eventSubscriptions": 4 | 64});
    let auth = &hello["d"]["authentication"];
    if auth.is_object() {
        if a.password.is_empty() { return End::Refused("OBS asks for a password. Copy it from Tools, WebSocket Server Settings, Show Connect Info.".into()); }
        me["authentication"] = json!(answer(&a.password, auth["salt"].as_str().unwrap_or(""), auth["challenge"].as_str().unwrap_or("")));
    }
    if send(&mut ws, json!({"op": 1, "d": me})).is_err() { return lost(away); }
    match next(&mut ws) {
        Ok(Some(m)) if m["op"] == 2 => {}
        Err(Some(4009)) => return End::Refused("OBS didn’t accept that password. Copy it again from OBS.".into()),
        _ => return lost("OBS closed the connection."),
    }
    for r in ["GetSceneList", "GetStreamStatus", "GetRecordStatus"] { if ask(&mut ws, r, json!({})).is_err() { return lost(away); } }
    let _ = ws.get_ref().set_read_timeout(Some(Duration::from_millis(40)));
    *st = Status { state: "on".into(), ..Default::default() };
    let (mut told, mut last, mut pinged) = (Status::default(), Instant::now(), false);
    loop {
        if halt.load(Ordering::SeqCst) { let _ = ws.close(None); return lost(""); }
        // Only the newest wish matters.
        let mut want = None;
        loop { match rx.try_recv() { Ok(s) => want = Some(s), Err(TryRecvError::Empty) => break, Err(TryRecvError::Disconnected) => return lost("") } }
        if let Some(s) = want { if st.scene.as_deref() != Some(&s) && ask(&mut ws, "SetCurrentProgramScene", json!({"sceneName": s})).is_err() { return lost(away); } }
        match next(&mut ws) {
            Ok(Some(m)) => { last = Instant::now(); pinged = false; if hear(&m, st) && ask(&mut ws, "GetSceneList", json!({})).is_err() { return lost(away); } }
            Ok(None) => {}
            Err(_) => return lost("OBS was closed. Lectern will connect again when it opens."),
        }
        if last.elapsed() > Duration::from_secs(10) {
            if pinged { return lost(away); }
            if ws.send(Message::Ping(Vec::new().into())).is_err() { return lost(away); }
            pinged = true;
            last = Instant::now();
        }
        // Say nothing until OBS has listed its scenes.
        if st.scene.is_some() && *st != told { told = st.clone(); tell(told.clone()); }
    }
}

/// Takes in one message. True when the list of scenes should be fetched again.
fn hear(m: &Value, st: &mut Status) -> bool {
    let d = &m["d"];
    let text = |v: &Value| v.as_str().map(str::to_string);
    if m["op"] == 7 {
        let r = &d["responseData"];
        match d["requestType"].as_str() {
            Some("GetSceneList") => {
                // OBS lists scenes from the bottom up.
                st.scenes = r["scenes"].as_array().map(|a| a.iter().rev().filter_map(|s| text(&s["sceneName"])).collect()).unwrap_or_default();
                st.scene = text(&r["currentProgramSceneName"]);
            }
            Some("GetStreamStatus") => st.streaming = r["outputActive"] == true,
            Some("GetRecordStatus") => st.recording = r["outputActive"] == true,
            Some("SetCurrentProgramScene") if d["requestStatus"]["result"] == false => return true,
            _ => {}
        }
    } else if m["op"] == 5 {
        match d["eventType"].as_str() {
            Some("CurrentProgramSceneChanged") => st.scene = text(&d["eventData"]["sceneName"]),
            Some("StreamStateChanged") => st.streaming = d["eventData"]["outputActive"] == true,
            Some("RecordStateChanged") => st.recording = d["eventData"]["outputActive"] == true,
            Some("SceneListChanged" | "SceneCreated" | "SceneRemoved" | "SceneNameChanged") => return true,
            _ => {}
        }
    }
    false
}

fn send(ws: &mut WebSocket<TcpStream>, v: Value) -> Result<(), ()> { ws.send(Message::Text(v.to_string().into())).map_err(|_| ()) }
fn ask(ws: &mut WebSocket<TcpStream>, kind: &str, data: Value) -> Result<(), ()> { send(ws, json!({"op": 6, "d": {"requestType": kind, "requestId": kind, "requestData": data}})) }

/// The next message, `None` when there is nothing yet, or an error with OBS's reason for hanging up.
fn next(ws: &mut WebSocket<TcpStream>) -> Result<Option<Value>, Option<u16>> {
    match ws.read() {
        Ok(Message::Text(t)) => Ok(serde_json::from_str(t.as_str()).ok()),
        Ok(Message::Close(c)) => Err(c.map(|c| c.code.into())),
        Ok(_) => Ok(Some(Value::Null)),
        Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => Ok(None),
        Err(_) => Err(None),
    }
}

/// Which scene goes with what is on the projector.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Rules { pub on: bool, pub scripture: Option<String>, pub song: Option<String>, pub other: Option<String>, pub nothing: Option<String> }

/// Changes scene only when the kind of thing on screen changes. Between changes,
/// whoever is at OBS can switch cameras freely.
#[derive(Default)]
pub struct Director { last: Option<&'static str> }
impl Director {
    pub fn cue<'a>(&mut self, r: &'a Rules, showing: Option<&str>) -> Option<&'a str> {
        let now = match showing { Some("scripture") => "scripture", Some("song") => "song", Some(_) => "other", None => "nothing" };
        let before = self.last.replace(now);
        if !r.on || before == Some(now) || before.is_none() && now == "nothing" { return None; }
        match now { "scripture" => &r.scripture, "song" => &r.song, "other" => &r.other, _ => &r.nothing }.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn password_answer_matches_the_published_example() {
        assert_eq!(answer("supersecretpassword", "lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI=", "+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY="), "1Ct943GAT+6YQUUX47Ia/ncufilbe6+oD6lY+5kaCu4=");
    }

    #[test]
    fn leaves_the_camera_operator_alone_between_changes() {
        let r = Rules { on: true, scripture: Some("Verse".into()), nothing: Some("Camera".into()), ..Default::default() };
        let mut d = Director::default();
        assert_eq!(d.cue(&r, None), None, "opening Lectern changes nothing");
        assert_eq!(d.cue(&r, Some("scripture")), Some("Verse"));
        assert_eq!(d.cue(&r, Some("scripture")), None, "next verse stays put");
        assert_eq!(d.cue(&r, Some("song")), None, "no scene chosen for songs");
        assert_eq!(d.cue(&r, None), Some("Camera"));
        assert_eq!(d.cue(&Rules::default(), Some("scripture")), None);
    }

    #[test]
    fn says_so_when_obs_is_closed_and_stops_quickly() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        drop(l);
        let (tx, rx) = channel();
        let o = Obs::start(Address { port, ..Default::default() }, move |s| { let _ = tx.send(s); });
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap().message, None);
        assert!(rx.recv_timeout(Duration::from_secs(5)).unwrap().message.unwrap().contains("isn’t answering"));
        o.scene("x");
        drop(o);
        assert!(rx.recv_timeout(Duration::from_secs(5)).is_err());
    }
}
