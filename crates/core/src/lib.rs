pub mod bible;
pub mod books;
pub mod channels;
pub mod ear;
pub mod formats;
pub mod hausa;
pub mod live;
pub mod reference;
pub mod service;
pub mod songs;
pub mod store;
pub mod text;
pub mod theme;
pub mod usfm;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    Db(rusqlite::Error),
    Io(std::io::Error),
    Json(serde_json::Error),
    /// A message the operator can act on.
    User(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Db(e) => write!(f, "Database problem: {e}"),
            Error::Io(e) => write!(f, "File problem: {e}"),
            Error::Json(e) => write!(f, "Unreadable data: {e}"),
            Error::User(m) => f.write_str(m),
        }
    }
}
impl std::error::Error for Error {}
impl From<rusqlite::Error> for Error { fn from(e: rusqlite::Error) -> Self { Error::Db(e) } }
impl From<std::io::Error> for Error { fn from(e: std::io::Error) -> Self { Error::Io(e) } }
impl From<serde_json::Error> for Error { fn from(e: serde_json::Error) -> Self { Error::Json(e) } }
