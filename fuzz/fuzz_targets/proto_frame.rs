#![no_main]

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::proto::{
    MAX_FRAME_LEN, SignatureAlgorithm, SignatureVerifier, decode_client_frame, decode_server_frame,
    encode_client_frame, encode_server_frame, verify_client_auth,
};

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

fuzz_target!(|data: &[u8]| {
    let mut out = [0u8; MAX_FRAME_LEN];
    if let Ok(msg) = decode_client_frame(data) {
        let encoded = encode_client_frame(&msg, &mut out);
        assert!(encoded.is_ok());
        if let Ok(len) = encoded {
            assert_eq!(&out[..len], data);
            assert_eq!(decode_client_frame(&out[..len]), Ok(msg.clone()));
        }
        if let playdqmj1_core::proto::ClientMessage::Auth(auth) = msg {
            let _ = verify_client_auth(&[0x5Au8; 32], 1_700_000_000, 4, &auth, &AcceptAllVerifier);
        }
    }
    if let Ok(msg) = decode_server_frame(data) {
        let encoded = encode_server_frame(&msg, &mut out);
        assert!(encoded.is_ok());
        if let Ok(len) = encoded {
            assert_eq!(&out[..len], data);
            assert_eq!(decode_server_frame(&out[..len]), Ok(msg));
        }
    }
});
