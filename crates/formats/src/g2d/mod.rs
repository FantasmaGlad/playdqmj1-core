pub mod ncgr;
pub mod nclr;
pub mod nscr;

pub fn bgr555_to_rgba(raw: u16, opaque: bool) -> [u8; 4] {
    let r5 = (raw & 0x1F) as u8;
    let g5 = ((raw >> 5) & 0x1F) as u8;
    let b5 = ((raw >> 10) & 0x1F) as u8;
    let r = (r5 << 3) | (r5 >> 2);
    let g = (g5 << 3) | (g5 >> 2);
    let b = (b5 << 3) | (b5 >> 2);
    let a = if opaque { 255 } else { 0 };
    [r, g, b, a]
}
