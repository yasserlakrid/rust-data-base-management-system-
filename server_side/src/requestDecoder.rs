use std::str;
#[derive(Debug, PartialEq)]
pub enum RequestT {
    Read,
    Insert,
    Search,
}
pub struct StartupMessage {
    pub tag: u8,
    pub user: String,
    pub database: String,
}
pub struct RequestMessage {
    pub typeR: RequestT,
    pub length: i32,
    pub body: i32, //for now the body is just an integer
}
#[derive(Debug, PartialEq)]
pub enum DecodeError {
    TooShort,
    LengthMismatch { declared: i32, actual: usize },
    BadTag(u8),
    MissingTerminator,
    InvalidUtf8,
    UnexpectedKey(String),
    MalformedHttp,
    UnsupportedTransferEncoding,
}

pub struct HttpRequest {
    pub header: String,
    pub body: Vec<u8>,
    pub consumed: usize,
}

const MAX_HEADER_SIZE: usize = 64 * 1024;
const MAX_BODY_SIZE: usize = 8 * 1024 * 1024;

/// Splits one HTTP request into its header and its body.
/// The HTTP method is ignored: the HTTP request is only used as a syntax
/// wrapper, the body is what the old decoders (`split_startup`,
/// `split_request`) must receive.
/// Returns `Ok(None)` while the request is not fully received yet.
pub fn split_http_request(buf: &[u8]) -> Result<Option<HttpRequest>, DecodeError> {
    let header_end = match buf.windows(4).position(|w| w == b"\r\n\r\n") {
        Some(pos) => pos,
        None => {
            if buf.len() > MAX_HEADER_SIZE {
                return Err(DecodeError::MalformedHttp);
            }
            return Ok(None);
        }
    };
    if header_end > MAX_HEADER_SIZE {
        return Err(DecodeError::MalformedHttp);
    }

    let header =
        str::from_utf8(&buf[..header_end]).map_err(|_| DecodeError::InvalidUtf8)?;
    let mut content_length = 0usize;

    // The first line is the request line (METHOD /path HTTP/1.1): ignored.
    for line in header.split("\r\n").skip(1) {
        let (name, value) = line.split_once(':').ok_or(DecodeError::MalformedHttp)?;
        let name = name.trim();
        let value = value.trim();
        if name.eq_ignore_ascii_case("content-length") {
            content_length = value.parse().map_err(|_| DecodeError::MalformedHttp)?;
        } else if name.eq_ignore_ascii_case("transfer-encoding")
            && !value.eq_ignore_ascii_case("identity")
        {
            return Err(DecodeError::UnsupportedTransferEncoding);
        }
    }
    if content_length > MAX_BODY_SIZE {
        return Err(DecodeError::MalformedHttp);
    }

    let body_start = header_end + 4;
    let total = body_start + content_length;
    if buf.len() < total {
        return Ok(None);
    }

    Ok(Some(HttpRequest {
        header: header.to_string(),
        body: buf[body_start..total].to_vec(),
        consumed: total,
    }))
}

/// Reads one null-terminated string; returns it and the remaining bytes.
fn read_cstr(buf: &[u8]) -> Result<(&str, &[u8]), DecodeError> {
    let end = buf
        .iter()
        .position(|&b| b == 0)
        .ok_or(DecodeError::MissingTerminator)?;
    let s = str::from_utf8(&buf[..end]).map_err(|_| DecodeError::InvalidUtf8)?;
    Ok((s, &buf[end + 1..]))
}

pub fn split_startup(buf: &[u8]) -> Result<StartupMessage, DecodeError> {
    // length (4) + tag (1) + final terminator (1) = minimum 6 bytes
    if buf.len() < 6 {
        return Err(DecodeError::TooShort);
    }

    // 1. Length prefix (counts its own 4 bytes)
    let declared = i32::from_be_bytes(buf[0..4].try_into().unwrap());
    if declared < 0 || declared as usize != buf.len() {
        return Err(DecodeError::LengthMismatch {
            declared,
            actual: buf.len(),
        });
    }

    // 2. Tag byte
    let tag = buf[4];
    if tag != b'S' {
        return Err(DecodeError::BadTag(tag));
    }

    // 3. Strip the final parameter-list terminator
    let params = match buf[5..].split_last() {
        Some((0, params)) => params,
        _ => return Err(DecodeError::MissingTerminator),
    };

    // 4. Read "user\0<value>\0" then "database\0<value>\0"
    let (key, rest) = read_cstr(params)?;
    if key != "user" {
        return Err(DecodeError::UnexpectedKey(key.to_string()));
    }
    let (user, rest) = read_cstr(rest)?;

    let (key, rest) = read_cstr(rest)?;
    if key != "database" {
        return Err(DecodeError::UnexpectedKey(key.to_string()));
    }
    let (database, _rest) = read_cstr(rest)?;

    Ok(StartupMessage {
        tag,
        user: user.to_string(),
        database: database.to_string(),
    })
}
pub fn split_request(buf: &[u8], _start: usize) -> Result<RequestMessage, DecodeError> {
    let typeR = match buf[0] {
        b'I' | b'i' => RequestT::Insert,
        b'R' | b'r' => RequestT::Read,
        b'S' | b's' => RequestT::Search,
        _ => return Err(DecodeError::UnexpectedKey(buf[0].to_string())),
    };
    if typeR == RequestT::Insert || typeR == RequestT::Search {
        let buf = std::str::from_utf8(buf).unwrap();
        let mut parts = buf.split_whitespace();

        let _cmd = parts.next().unwrap();
        let length: i32 = parts.next().unwrap().parse().unwrap();
        let body: i32 = parts.next().unwrap().parse().unwrap();

        // for further development i'm tired tonigh
        // for i in 0..length {

        // }

        return Ok(RequestMessage {
            typeR,
            length,
            body,
        });
    }
    Ok(RequestMessage {
        typeR,
        length: 0,
        body: 0,
    })
}
