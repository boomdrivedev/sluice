//! A request and an answer of HTTP, as the tests' fakes read and write
//! them.

#[derive(Clone, Debug)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// An answer: its status, its headers and its body.
pub type Answer = (u16, Vec<(String, String)>, String);

/// The header an answer names to have its body, base64, sent as the bytes
/// it says: one no string holds, as an object S3 keeps.
pub const BYTES: &str = "x-fake-body-base64";

/// An answer of `bytes`, as `content_type`.
pub fn bytes(status: u16, content_type: &str, bytes: &[u8]) -> Answer {
    use base64::Engine as _;
    (
        status,
        vec![
            ("Content-Type".into(), content_type.into()),
            (BYTES.into(), "1".into()),
        ],
        base64::engine::general_purpose::STANDARD.encode(bytes),
    )
}
