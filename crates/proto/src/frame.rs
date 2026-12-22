use crate::client::{ClientMessage, MAX_CLIENT_PAYLOAD, read_client_body, write_client_body};
use crate::codec::{Reader, Writer};
use crate::error::ProtoError;
use crate::server::{MAX_SERVER_PAYLOAD, ServerMessage, read_server_body, write_server_body};

pub const PROTO_MAGIC: [u8; 4] = *b"DQMP";
pub const PROTO_VERSION: u8 = 2;
pub const FRAME_HEADER_LEN: usize = 8;
pub const OPTIONAL_KIND: u8 = 1 << 7;
pub const MAX_CLIENT_FRAME: usize = FRAME_HEADER_LEN + MAX_CLIENT_PAYLOAD;
pub const MAX_SERVER_FRAME: usize = FRAME_HEADER_LEN + MAX_SERVER_PAYLOAD;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Incoming<M> {
    Message(M),
    Ignorable { kind: u8 },
}

pub fn encode_client_frame(message: &ClientMessage, out: &mut [u8]) -> Result<usize, ProtoError> {
    encode(out, message.kind(), MAX_CLIENT_PAYLOAD, |w| {
        write_client_body(w, message)
    })
}

pub fn decode_client_frame(data: &[u8]) -> Result<Incoming<ClientMessage>, ProtoError> {
    decode(data, MAX_CLIENT_PAYLOAD, read_client_body)
}

pub fn encode_server_frame(
    message: &ServerMessage<'_>,
    out: &mut [u8],
) -> Result<usize, ProtoError> {
    encode(out, message.kind(), MAX_SERVER_PAYLOAD, |w| {
        write_server_body(w, message)
    })
}

pub fn decode_server_frame(data: &[u8]) -> Result<Incoming<ServerMessage<'_>>, ProtoError> {
    decode(data, MAX_SERVER_PAYLOAD, read_server_body)
}

fn encode(
    out: &mut [u8],
    kind: u8,
    max_payload: usize,
    write_body: impl FnOnce(&mut Writer<'_>) -> Result<(), ProtoError>,
) -> Result<usize, ProtoError> {
    let available = out.len();
    let (header, body) =
        out.split_at_mut_checked(FRAME_HEADER_LEN)
            .ok_or(ProtoError::BufferTooSmall {
                required: FRAME_HEADER_LEN,
                available,
            })?;
    let mut w = Writer::new(body);
    write_body(&mut w)?;
    let size = w.written();
    let too_large = ProtoError::PayloadTooLarge {
        size,
        max: max_payload,
    };
    if size > max_payload {
        return Err(too_large);
    }
    let mut h = Writer::new(header);
    h.write_slice(&PROTO_MAGIC)?;
    h.write_slice(&[PROTO_VERSION, kind])?;
    h.write_u16(u16::try_from(size).map_err(|_| too_large)?)?;
    Ok(FRAME_HEADER_LEN + size)
}

fn decode<'a, M>(
    data: &'a [u8],
    max_payload: usize,
    read_body: impl FnOnce(u8, &mut Reader<'a>) -> Result<Option<M>, ProtoError>,
) -> Result<Incoming<M>, ProtoError> {
    let mut r = Reader::new(data);
    let kind = read_header(&mut r, max_payload)?;
    match read_body(kind, &mut r)? {
        Some(message) => r.finish().map(|()| Incoming::Message(message)),
        None if kind & OPTIONAL_KIND != 0 => Ok(Incoming::Ignorable { kind }),
        None => Err(ProtoError::UnknownFrameKind(kind)),
    }
}

fn read_header(r: &mut Reader<'_>, max_payload: usize) -> Result<u8, ProtoError> {
    let magic = r.read_array()?;
    if magic != PROTO_MAGIC {
        return Err(ProtoError::InvalidMagic {
            expected: PROTO_MAGIC,
            actual: magic,
        });
    }
    let version = r.read_u8()?;
    if version != PROTO_VERSION {
        return Err(ProtoError::UnsupportedVersion {
            expected: PROTO_VERSION,
            actual: version,
        });
    }
    let kind = r.read_u8()?;
    let declared = usize::from(r.read_u16()?);
    if declared > max_payload {
        return Err(ProtoError::PayloadTooLarge {
            size: declared,
            max: max_payload,
        });
    }
    if declared != r.remaining() {
        return Err(ProtoError::LengthMismatch {
            declared,
            actual: r.remaining(),
        });
    }
    Ok(kind)
}
