use crate::error::NdsError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Region {
    Eur,
    Usa,
    Jpn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    English,
    French,
    German,
    Italian,
    Spanish,
    Japanese,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionProfile {
    pub region: Region,
    pub game_code: [u8; 4],
    pub maker_code: [u8; 2],
    pub languages: &'static [Language],
    pub sdat_path: &'static str,
    pub sadl_path: &'static str,
    pub dwc_utility_path: &'static str,
}

const EUR_LANGUAGES: &[Language] = &[
    Language::English,
    Language::French,
    Language::German,
    Language::Italian,
    Language::Spanish,
];

const USA_LANGUAGES: &[Language] = &[Language::English];
const JPN_LANGUAGES: &[Language] = &[Language::Japanese];

pub const REGION_PROFILES: &[RegionProfile] = &[
    RegionProfile {
        region: Region::Eur,
        game_code: *b"AJRP",
        maker_code: *b"GD",
        languages: EUR_LANGUAGES,
        sdat_path: "sound_data.sdat",
        sadl_path: "sound_data.sadl",
        dwc_utility_path: "dwc/utility.bin",
    },
    RegionProfile {
        region: Region::Usa,
        game_code: *b"AJRE",
        maker_code: *b"GD",
        languages: USA_LANGUAGES,
        sdat_path: "sound_data.sdat",
        sadl_path: "sound_data.sadl",
        dwc_utility_path: "dwc/utility.bin",
    },
    RegionProfile {
        region: Region::Jpn,
        game_code: *b"AJRJ",
        maker_code: *b"GD",
        languages: JPN_LANGUAGES,
        sdat_path: "sound_data.sdat",
        sadl_path: "sound_data.sadl",
        dwc_utility_path: "dwc/utility.bin",
    },
];

impl RegionProfile {
    pub fn from_game_code(game_code: [u8; 4]) -> Result<&'static Self, NdsError> {
        REGION_PROFILES
            .iter()
            .find(|profile| profile.game_code == game_code)
            .ok_or(NdsError::UnsupportedRegion(game_code))
    }

    pub fn message_suffix(language: Language) -> &'static str {
        match language {
            Language::English => "binE",
            Language::French => "binF",
            Language::German => "binD",
            Language::Italian => "binI",
            Language::Spanish => "binS",
            Language::Japanese => "bin",
        }
    }

    pub fn event_suffix(language: Language) -> &'static str {
        match language {
            Language::English | Language::Japanese => "evt",
            Language::French => "evF",
            Language::German => "evD",
            Language::Italian => "evI",
            Language::Spanish => "evS",
        }
    }
}
