use playdqmj1_proto::{
    ALG_MASK_ED25519, FRAME_HEADER_LEN, Incoming, MAX_CLIENT_PAYLOAD, MAX_SERVER_PAYLOAD,
    PROTO_MAGIC, PROTO_VERSION, ProtoError, decode_client_frame, decode_server_frame,
    encode_client_frame,
};
use playdqmj1_proto::{ClientMessage, ServerMessage};

use crate::fixture::{
    TestResult, client_frame, client_frames, client_messages, server_frame, server_frames,
    server_messages,
};

fn frame(kind: u8, payload: &[u8]) -> TestResult<Vec<u8>> {
    let mut out = PROTO_MAGIC.to_vec();
    out.extend([PROTO_VERSION, kind]);
    out.extend(u16::try_from(payload.len())?.to_le_bytes());
    out.extend(payload);
    Ok(out)
}

fn assert_client_canonical(bytes: &[u8]) -> TestResult {
    if let Ok(Incoming::Message(message)) = decode_client_frame(bytes) {
        assert_eq!(client_frame(&message)?, bytes, "{message:?}");
    }
    Ok(())
}

fn assert_server_canonical(bytes: &[u8]) -> TestResult {
    match decode_server_frame(bytes) {
        Ok(Incoming::Message(ServerMessage::Hello(hello)))
            if hello.supported_alg_mask != ALG_MASK_ED25519 =>
        {
            let refused = ProtoError::InvalidAlgMask(hello.supported_alg_mask);
            assert_eq!(server_frame(&ServerMessage::Hello(hello)), Err(refused));
        }
        Ok(Incoming::Message(message)) => {
            assert_eq!(server_frame(&message)?, bytes, "{message:?}");
        }
        _ => {}
    }
    Ok(())
}

fn for_each_byte_change(frame: &[u8], check: impl Fn(&[u8]) -> TestResult) -> TestResult {
    let mut altered = frame.to_vec();
    for at in FRAME_HEADER_LEN..frame.len() {
        for value in 0..=u8::MAX {
            altered[at] = value;
            check(&altered)?;
        }
        altered[at] = frame[at];
    }
    Ok(())
}

#[test]
fn messages_round_trip_and_refuse_the_other_direction() -> TestResult {
    for message in client_messages()? {
        let bytes = client_frame(&message)?;
        assert_eq!(decode_client_frame(&bytes)?, Incoming::Message(message));
        assert_eq!(
            decode_server_frame(&bytes),
            Err(ProtoError::UnknownFrameKind(message.kind()))
        );
    }
    for message in server_messages()? {
        let bytes = server_frame(&message)?;
        assert_eq!(decode_server_frame(&bytes)?, Incoming::Message(message));
        assert!(!matches!(
            decode_client_frame(&bytes),
            Ok(Incoming::Message(_))
        ));
    }
    Ok(())
}

#[test]
fn altered_payload_bytes_are_refused_or_canonical() -> TestResult {
    for frame in client_frames()? {
        for_each_byte_change(&frame, assert_client_canonical)?;
    }
    for frame in server_frames()? {
        for_each_byte_change(&frame, assert_server_canonical)?;
    }
    Ok(())
}

fn truncations(frame: &[u8]) -> TestResult<Vec<Vec<u8>>> {
    let mut cuts = Vec::new();
    for len in 0..frame.len() {
        cuts.push(frame[..len].to_vec());
        if let Some(payload) = len.checked_sub(FRAME_HEADER_LEN) {
            let mut cut = frame[..len].to_vec();
            cut[6..8].copy_from_slice(&u16::try_from(payload)?.to_le_bytes());
            cuts.push(cut);
        }
    }
    Ok(cuts)
}

#[test]
fn every_truncation_is_refused() -> TestResult {
    for frame in client_frames()? {
        for cut in truncations(&frame)? {
            assert!(decode_client_frame(&cut).is_err(), "{cut:02x?}");
        }
    }
    for frame in server_frames()? {
        for cut in truncations(&frame)? {
            assert!(decode_server_frame(&cut).is_err(), "{cut:02x?}");
        }
    }
    Ok(())
}

#[test]
fn trailing_bytes_are_refused() -> TestResult {
    for bytes in client_frames()? {
        let mut payload = bytes[FRAME_HEADER_LEN..].to_vec();
        payload.push(0);
        assert_eq!(
            decode_client_frame(&frame(bytes[5], &payload)?),
            Err(ProtoError::TrailingBytes { remaining: 1 })
        );
    }
    for bytes in server_frames()? {
        let mut payload = bytes[FRAME_HEADER_LEN..].to_vec();
        payload.push(0);
        assert_eq!(
            decode_server_frame(&frame(bytes[5], &payload)?),
            Err(ProtoError::TrailingBytes { remaining: 1 })
        );
    }
    Ok(())
}

#[test]
fn unknown_kinds_are_ignorable_only_with_the_optional_bit() -> TestResult {
    let known_client = client_messages()?
        .iter()
        .map(ClientMessage::kind)
        .collect::<Vec<_>>();
    let known_server = server_messages()?
        .iter()
        .map(ServerMessage::kind)
        .collect::<Vec<_>>();
    for kind in 0..=u8::MAX {
        let bytes = frame(kind, &[1, 2, 3])?;
        let unknown = |known: &[u8]| !known.contains(&kind);
        if unknown(&known_client) && kind < 0x80 {
            assert_eq!(
                decode_client_frame(&bytes),
                Err(ProtoError::UnknownFrameKind(kind))
            );
        } else if unknown(&known_client) {
            assert_eq!(
                decode_client_frame(&bytes),
                Ok(Incoming::Ignorable { kind })
            );
        }
        if unknown(&known_server) && kind < 0x80 {
            assert_eq!(
                decode_server_frame(&bytes),
                Err(ProtoError::UnknownFrameKind(kind))
            );
        } else if unknown(&known_server) {
            assert_eq!(
                decode_server_frame(&bytes),
                Ok(Incoming::Ignorable { kind })
            );
        }
    }
    Ok(())
}

#[test]
fn unknown_codes_make_an_optional_frame_ignorable() -> TestResult {
    let match_id = [7; 8];
    for (kind, head, known) in [(0xCD, &[][..], 1..=1), (0xCB, &match_id[..], 1..=3)] {
        for code in (0..=u8::MAX).filter(|code| !known.contains(code)) {
            for tail in [&[][..], &[0; 8][..], &[0xFF; 40][..]] {
                let bytes = frame(kind, &[head, &[code], tail].concat())?;
                let ignored = Incoming::Ignorable { kind };
                assert_eq!(decode_server_frame(&bytes), Ok(ignored), "{code}");
            }
        }
        for len in 0..=head.len() {
            let cut = frame(kind, &head[..len])?;
            let refused = decode_server_frame(&cut);
            assert!(matches!(refused, Err(ProtoError::Truncated { .. })));
        }
    }
    Ok(())
}

#[test]
fn ignorable_frames_still_obey_the_header_and_the_limit() -> TestResult {
    let mut wrong_length = frame(0xF0, &[1, 2, 3])?;
    wrong_length.pop();
    assert_eq!(
        decode_server_frame(&wrong_length),
        Err(ProtoError::LengthMismatch {
            declared: 3,
            actual: 2
        })
    );
    for (size, max) in [
        (MAX_CLIENT_PAYLOAD + 1, MAX_CLIENT_PAYLOAD),
        (MAX_SERVER_PAYLOAD + 1, MAX_SERVER_PAYLOAD),
    ] {
        let bytes = frame(0xF0, &vec![0; size])?;
        let expected = ProtoError::PayloadTooLarge { size, max };
        if max == MAX_CLIENT_PAYLOAD {
            assert_eq!(decode_client_frame(&bytes), Err(expected));
        } else {
            assert_eq!(decode_server_frame(&bytes), Err(expected));
        }
    }
    Ok(())
}

#[test]
fn malformed_headers_are_refused() {
    assert_eq!(
        decode_client_frame(b"BAD"),
        Err(ProtoError::Truncated {
            expected: 4,
            actual: 3
        })
    );
    assert_eq!(
        decode_client_frame(b"XXXX\x02\x03\x00\x00"),
        Err(ProtoError::InvalidMagic {
            expected: *b"DQMP",
            actual: *b"XXXX"
        })
    );
    for version in [0, 1, 3, u8::MAX] {
        let mut bytes = *b"DQMP\x02\x03\x00\x00";
        bytes[4] = version;
        assert_eq!(
            decode_client_frame(&bytes),
            Err(ProtoError::UnsupportedVersion {
                expected: 2,
                actual: version
            })
        );
    }
}

#[test]
fn encoding_into_a_short_buffer_is_refused() -> TestResult {
    for message in client_messages()? {
        let full = client_frame(&message)?.len();
        for len in 0..full {
            assert!(matches!(
                encode_client_frame(&message, &mut vec![0; len]),
                Err(ProtoError::BufferTooSmall { .. })
            ));
        }
    }
    Ok(())
}
