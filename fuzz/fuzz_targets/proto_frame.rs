#![no_main]

mod proto;

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::proto::{
    ALG_MASK_ED25519, AuthChallenge, ClientMessage, Incoming, KeyId, MAX_CLIENT_FRAME,
    MAX_SERVER_FRAME, MAX_SERVER_NAME_LEN, PROTO_MAGIC, ProtoError, ServerMessage, ServerName,
    SignatureAlgorithm, SignatureVerifier, decode_client_frame, decode_server_frame,
    encode_client_frame, encode_server_frame, seed_commitment, verify_client_auth, verify_seed,
};
use proto::source::Source;

struct AcceptAllVerifier;

impl SignatureVerifier for AcceptAllVerifier {
    fn verify(
        &self,
        _alg: SignatureAlgorithm,
        _public_key: &[u8; 32],
        _message: &[u8],
        _signature: &[u8; 64],
    ) -> bool {
        true
    }
}

fn check_client(message: &ClientMessage) -> Vec<u8> {
    let mut out = [0u8; MAX_CLIENT_FRAME];
    let len = encode_client_frame(message, &mut out).expect("valid message must encode");
    assert_eq!(
        decode_client_frame(&out[..len]),
        Ok(Incoming::Message(*message))
    );
    if let ClientMessage::Auth(auth) = message {
        let name = ServerName::parse("play.dqmj1.wiki").expect("valid name");
        let challenge = AuthChallenge {
            nonce: [0x5A; 32],
            expires_at_ms: 1_750_000_000_000,
            pow_difficulty: 0,
        };
        let check =
            |now_ms| verify_client_auth(&name, &challenge, now_ms, auth, &AcceptAllVerifier);
        assert!(check(challenge.expires_at_ms).is_err());
        let verdict = check(0);
        let derived = KeyId::derive(auth.claims.alg, &auth.claims.public_key);
        assert_eq!(verdict.is_ok(), derived == auth.claims.key_id);
    }
    out[..len].to_vec()
}

fn check_server(message: &ServerMessage<'_>) -> Vec<u8> {
    let mut out = [0u8; MAX_SERVER_FRAME];
    let len = encode_server_frame(message, &mut out).expect("valid message must encode");
    assert_eq!(
        decode_server_frame(&out[..len]),
        Ok(Incoming::Message(*message))
    );
    if let ServerMessage::MatchEnded(ended) = message {
        let commitment = seed_commitment(ended.match_id, &ended.seed);
        assert_eq!(
            verify_seed(ended.match_id, &ended.seed, &commitment),
            Ok(())
        );
    }
    out[..len].to_vec()
}

fn check_bytes(data: &[u8]) {
    if let Ok(Incoming::Message(message)) = decode_client_frame(data) {
        assert_eq!(check_client(&message), data);
    }
    match decode_server_frame(data) {
        Ok(Incoming::Message(ServerMessage::Hello(hello)))
            if hello.supported_alg_mask != ALG_MASK_ED25519 =>
        {
            assert_ne!(hello.supported_alg_mask & ALG_MASK_ED25519, 0);
            assert_eq!(
                encode_server_frame(&ServerMessage::Hello(hello), &mut [0; MAX_SERVER_FRAME]),
                Err(ProtoError::InvalidAlgMask(hello.supported_alg_mask))
            );
        }
        Ok(Incoming::Message(message)) => assert_eq!(check_server(&message), data),
        _ => {}
    }
}

fn check_server_name(data: &[u8]) {
    let Ok(text) = core::str::from_utf8(data) else {
        return;
    };
    if let Ok(name) = ServerName::parse(text) {
        assert_eq!(name.as_str(), text);
        assert!(text.len() <= MAX_SERVER_NAME_LEN);
        assert!(!text.ends_with(":80") && !text.ends_with(":443"));
        assert!(!text.bytes().any(|byte| byte.is_ascii_uppercase()));
    }
}

fuzz_target!(|data: &[u8]| {
    check_server_name(data);
    if data.starts_with(&PROTO_MAGIC) {
        check_bytes(data);
        return;
    }
    let mut source = Source(data);
    let at = usize::from(source.word());
    let value = source.byte();
    let mut frame = if source.flag() {
        check_client(&source.client_message())
    } else {
        check_server(&source.server_message(&mut Vec::new()))
    };
    let at = at % frame.len();
    frame[at] = value;
    check_bytes(&frame);
});
