use crate::codec::Writer;
use crate::error::ProtoError;

const MAX_HOST_LEN: usize = 253;
const MAX_LABEL_LEN: usize = 63;
const MAX_PORT_LEN: usize = 5;
const UNWRITTEN_PORTS: [u16; 2] = [80, 443];

pub const MAX_SERVER_NAME_LEN: usize = MAX_HOST_LEN + 1 + MAX_PORT_LEN;
pub(crate) const MAX_SERVER_NAME_FIELD_LEN: usize = 2 + MAX_SERVER_NAME_LEN;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ServerName {
    len: u16,
    bytes: [u8; MAX_SERVER_NAME_LEN],
}

impl ServerName {
    pub fn parse(name: &str) -> Result<Self, ProtoError> {
        let (host, port) = match name.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (name, None),
        };
        if !is_host(host) || !port.is_none_or(is_port) {
            return Err(ProtoError::InvalidServerName);
        }
        let mut bytes = [0u8; MAX_SERVER_NAME_LEN];
        bytes
            .get_mut(..name.len())
            .ok_or(ProtoError::InvalidServerName)?
            .copy_from_slice(name.as_bytes());
        let len = u16::try_from(name.len()).map_err(|_| ProtoError::InvalidServerName)?;
        Ok(Self { len, bytes })
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..usize::from(self.len)]
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.as_bytes()).unwrap_or("")
    }
}

fn is_host(host: &str) -> bool {
    host.len() <= MAX_HOST_LEN && host.split('.').all(is_label)
}

fn is_label(label: &str) -> bool {
    (1..=MAX_LABEL_LEN).contains(&label.len())
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-'))
}

fn is_port(port: &str) -> bool {
    port.bytes().all(|byte| byte.is_ascii_digit())
        && !port.starts_with('0')
        && port
            .parse()
            .is_ok_and(|port| !UNWRITTEN_PORTS.contains(&port))
}

pub(crate) fn write_server_name(w: &mut Writer<'_>, name: &ServerName) -> Result<(), ProtoError> {
    w.write_u16(name.len)?;
    w.write_slice(name.as_bytes())
}
