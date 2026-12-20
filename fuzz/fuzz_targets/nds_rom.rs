#![no_main]

use libfuzzer_sys::fuzz_target;
use playdqmj1_core::nds::{Banner, FpkArchive, Header, Rom, SubPack};

fuzz_target!(|data: &[u8]| {
    let _ = Header::parse(data);
    let _ = Banner::parse(data, 0);
    let _ = FpkArchive::parse(data);
    let _ = SubPack::parse(data);
    if let Ok(rom) = Rom::parse(data) {
        let _ = rom.arm9();
        let _ = rom.arm7();
        let _ = rom.banner();
        for entry in rom.nitrofs().entries().iter().take(16) {
            let _ = rom.nitrofs().file_by_id(usize::from(entry.file_id));
        }
    }
});
