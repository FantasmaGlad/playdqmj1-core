#![no_main]

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::formats::audio::sseq::{Script, Sseq};

fuzz_target!(|data: &[u8]| {
    let Ok(script) = Script::read(data) else {
        return;
    };
    let Ok(written) = script.to_bytecode() else {
        panic!("a script that was read is not written: {script:?}");
    };
    assert_eq!(&written[..data.len()], data);
    assert!(written[data.len()..].iter().all(|&byte| byte == 0));
    assert_eq!(Script::read(&written).as_ref(), Ok(&script));
    let Ok(file) = Sseq::new(0x0100, &written).to_bytes() else {
        panic!("a sequence that was read is not written");
    };
    let read = Sseq::parse(&file).map(|sequence| sequence.bytecode().to_vec());
    assert_eq!(read, Ok(written));
});
