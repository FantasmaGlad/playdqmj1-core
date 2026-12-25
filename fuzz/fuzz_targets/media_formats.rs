#![no_main]

mod media;

use libfuzzer_sys::fuzz_target;
use media::container::Damage;
use media::{animation, archive, model, raw, song, sound, texture};

fuzz_target!(|data: &[u8]| {
    let Some((&format, body)) = data.split_first() else {
        return;
    };
    let Some((damage, seeds)) = Damage::split(body) else {
        return;
    };
    match format % 8 {
        0 => raw::fuzz(body),
        1 => model::fuzz(damage, seeds),
        2 => texture::fuzz(damage, seeds),
        3 => animation::fuzz(damage, seeds),
        4 => archive::fuzz(damage, seeds),
        5 => {
            sound::fuzz_sequence(damage, seeds);
            song::fuzz(damage, seeds);
        }
        6 => sound::fuzz_bank(damage, seeds),
        _ => sound::fuzz_waves(damage, seeds),
    }
});
