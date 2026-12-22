pub(crate) fn saturate_i16(value: i32) -> i16 {
    i16::try_from(value).unwrap_or(if value < 0 { i16::MIN } else { i16::MAX })
}

pub(crate) fn percent(value: i32, share: i32) -> i32 {
    value * share / 100
}

pub(crate) fn tenth_up(value: i32) -> i32 {
    value / 10 + i32::from(value % 10 != 0)
}

pub(crate) fn capped(value: i32, cap: u16) -> i32 {
    if cap == u16::MAX {
        value
    } else {
        value.min(i32::from(cap))
    }
}

pub(crate) fn staged(value: i32, level: i8) -> i32 {
    match level {
        -2 => value >> 2,
        -1 => value >> 1,
        1 => value + (value >> 1),
        2 => value << 1,
        _ => value,
    }
}
