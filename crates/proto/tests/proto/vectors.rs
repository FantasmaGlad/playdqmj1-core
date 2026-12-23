use std::fmt::Debug;

use playdqmj1_proto::{Incoming, decode_client_frame, decode_server_frame};

use crate::fixture::{
    TestResult, client_frame, client_messages, server_frame, server_messages, unhex,
};

const VECTORS: &str = include_str!("../../../../docs/protocol-vectors.txt");

fn vectors(direction: &str) -> TestResult<Vec<(&'static str, Vec<u8>)>> {
    let mut frames = Vec::new();
    for line in VECTORS.lines() {
        let mut fields = line.split(' ');
        let (Some(sender), Some(name), Some(hex), None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return Err(format!("unreadable vector {line:?}").into());
        };
        if sender == direction {
            frames.push((name, unhex(hex)?));
        }
    }
    Ok(frames)
}

fn assert_named_after(name: &str, message: &impl Debug) {
    let shown = format!("{message:?}");
    let variant = shown.split(['(', ' ']).next();
    assert_eq!(name.split(':').next(), variant);
}

#[test]
fn every_vector_has_a_sender() -> TestResult {
    let count = vectors("client")?.len() + vectors("server")?.len();
    assert_eq!(count, VECTORS.lines().count());
    Ok(())
}

#[test]
fn client_frames_match_the_frozen_bytes() -> TestResult {
    let messages = client_messages()?;
    let frozen = vectors("client")?;
    assert_eq!(messages.len(), frozen.len());
    for ((name, bytes), message) in frozen.into_iter().zip(messages) {
        assert_named_after(name, &message);
        assert_eq!(client_frame(&message)?, bytes, "{name}");
        assert_eq!(decode_client_frame(&bytes)?, Incoming::Message(message));
    }
    Ok(())
}

#[test]
fn server_frames_match_the_frozen_bytes() -> TestResult {
    let messages = server_messages()?;
    let frozen = vectors("server")?;
    assert_eq!(messages.len(), frozen.len());
    for ((name, bytes), message) in frozen.into_iter().zip(messages) {
        assert_named_after(name, &message);
        assert_eq!(server_frame(&message)?, bytes, "{name}");
        assert_eq!(decode_server_frame(&bytes)?, Incoming::Message(message));
    }
    Ok(())
}
