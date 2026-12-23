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
pub struct Arm9Table {
    pub ram_address: u32,
    pub len: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayTable {
    pub overlay: u32,
    pub ram_address: u32,
    pub len: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextTables {
    pub battle_sections: Arm9Table,
    pub name_sections: Arm9Table,
    pub filled_font: Arm9Table,
    pub outlined_font: Arm9Table,
    pub tall_font: Arm9Table,
    pub small_widths: Arm9Table,
    pub tall_widths: Arm9Table,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleTables {
    pub sceneries: OverlayTable,
    pub drawn_sceneries: OverlayTable,
    pub master_item_rules: OverlayTable,
    pub ailment_turns: OverlayTable,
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
    pub skill_bonuses: Option<Arm9Table>,
    pub texts: Option<TextTables>,
    pub battle: Option<BattleTables>,
}

const EUR_LANGUAGES: &[Language] = &[
    Language::English,
    Language::French,
    Language::German,
    Language::Italian,
    Language::Spanish,
];

const fn arm9(ram_address: u32, len: u32) -> Arm9Table {
    Arm9Table { ram_address, len }
}

const fn battle(ram_address: u32, len: u32) -> OverlayTable {
    OverlayTable {
        overlay: 1,
        ram_address,
        len,
    }
}

const EUR_TEXTS: TextTables = TextTables {
    battle_sections: arm9(0x0207_5C68, 24),
    name_sections: arm9(0x0207_5BC4, 54),
    filled_font: arm9(0x0206_E234, 6_656),
    outlined_font: arm9(0x0206_FC34, 6_656),
    tall_font: arm9(0x0207_1634, 13_312),
    small_widths: arm9(0x0207_5D80, 208),
    tall_widths: arm9(0x0207_5E50, 208),
};

const EUR_BATTLE: BattleTables = BattleTables {
    sceneries: battle(0x0221_9DEC, 440),
    drawn_sceneries: battle(0x0221_9FA4, 288),
    master_item_rules: battle(0x0221_B5D8, 28),
    ailment_turns: battle(0x0221_9698, 32),
};

const JPN_BATTLE: BattleTables = BattleTables {
    sceneries: battle(0x0223_A9F4, 440),
    drawn_sceneries: battle(0x0223_A8D4, 288),
    master_item_rules: battle(0x0223_BEEC, 28),
    ailment_turns: battle(0x0223_9328, 32),
};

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
        skill_bonuses: Some(arm9(0x0207_5CC0, 24)),
        texts: Some(EUR_TEXTS),
        battle: Some(EUR_BATTLE),
    },
    RegionProfile {
        region: Region::Usa,
        game_code: *b"AJRE",
        maker_code: *b"GD",
        languages: USA_LANGUAGES,
        sdat_path: "sound_data.sdat",
        sadl_path: "sound_data.sadl",
        dwc_utility_path: "dwc/utility.bin",
        skill_bonuses: None,
        texts: None,
        battle: None,
    },
    RegionProfile {
        region: Region::Jpn,
        game_code: *b"AJRJ",
        maker_code: *b"GD",
        languages: JPN_LANGUAGES,
        sdat_path: "sound_data.sdat",
        sadl_path: "sound_data.sadl",
        dwc_utility_path: "dwc/utility.bin",
        skill_bonuses: None,
        texts: None,
        battle: Some(JPN_BATTLE),
    },
];

impl Region {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Eur => "EUR",
            Self::Usa => "USA",
            Self::Jpn => "JPN",
        }
    }
}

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
