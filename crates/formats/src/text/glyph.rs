pub const GLYPH_COUNT: usize = 0xD0;

const ICON: char = char::REPLACEMENT_CHARACTER;
const LINE_BREAK: u8 = 0xFE;
const VARIANTS: [u8; 4] = [0x95, 0xAA, 0xC9, 0xCE];

const GLYPHS: [char; GLYPH_COUNT] = [
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', ' ', 'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H',
    'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z', 'a',
    'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's', 't',
    'u', 'v', 'w', 'x', 'y', 'z', 'À', 'Á', 'Â', 'Ä', 'Ç', 'È', 'É', 'Ê', 'Ë', 'Ì', 'Í', 'Î', 'Ï',
    'Ñ', 'Ò', 'Ó', 'Ô', 'Ö', 'Œ', 'Ù', 'Ú', 'Û', 'Ü', 'à', 'á', 'â', 'ä', 'ç', 'è', 'é', 'ê', 'ë',
    'ì', 'í', 'î', 'ï', 'ñ', 'ò', 'ó', 'ô', 'ö', 'œ', 'ù', 'ú', 'û', 'ü', 'ß', '¿', '¡', '!', '?',
    '←', '↑', '→', '↓', ICON, ICON, '※', '△', '▲', '▽', '▼', '□', '■', '○', '●', ICON, ICON, '°',
    ICON, ICON, ICON, '+', '=', '/', '⇔', '⇒', 'Ⅰ', 'Ⅱ', 'Ⅲ', 'Ⅴ', 'Ⅹ', ICON, ';', '®', 'ª', ':',
    '—', '“', '”', '"', '‘', '’', '\'', '~', ICON, ICON, ICON, ICON, '·', ICON, ICON, ICON, ICON,
    '*', '(', ')', '“', '%', '.', '&', '©', '×', ':', '„', ICON, ICON, ICON, ICON, ICON, ICON,
    ICON, ICON, ICON, ICON, ICON, ICON, ICON, ICON, ICON, ICON, ICON, ICON, ICON, ICON, ICON, ICON,
    ICON, '!', '»', '«', '-', ',', '?', ICON,
];

pub fn decode_char(byte: u8) -> Option<char> {
    if byte == LINE_BREAK {
        return Some('\n');
    }
    let glyph = GLYPHS.get(usize::from(byte)).copied();
    glyph.filter(|&glyph| glyph != ICON)
}

pub fn encode_char(ch: char) -> Option<u8> {
    (0..=LINE_BREAK).find(|byte| decode_char(*byte) == Some(ch) && !VARIANTS.contains(byte))
}
