use crate::error::SimError;
use crate::state::RESISTANCE_COUNT;

pub const MAX_KNOWN_SKILLS: usize = 30;
pub const MAX_ITEM_STACKS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Traits(u32);

impl Traits {
    pub const EVASIVE: u32 = 1;
    pub const METAL_BODY: u32 = 1 << 1;
    pub const TENSES_ALONE: u32 = 1 << 2;
    pub const DOUBLE_ACTION: u32 = 1 << 3;
    pub const CRITICAL_MASTER: u32 = 1 << 4;
    pub const METAL_HUNTER: u32 = 1 << 5;
    pub const SURE_HIT: u32 = 1 << 6;
    pub const ACTS_LAST: u32 = 1 << 7;
    pub const ACTS_FIRST: u32 = 1 << 8;
    pub const RIPOSTE: u32 = 1 << 9;
    pub const POISON_ATTACK: u32 = 1 << 10;
    pub const PARALYSIS_ATTACK: u32 = 1 << 11;
    pub const HP_RECOVERY: u32 = 1 << 13;
    pub const MP_RECOVERY: u32 = 1 << 14;
    pub const HEALING_ADEPT: u32 = 1 << 15;
    pub const ELEMENT_ADEPT_SHIFT: u32 = 16;
    pub const LAST_STAND: u32 = 1 << 22;
    pub const MP_SAVER: u32 = 1 << 24;
    pub const MP_MISER: u32 = 1 << 25;
    pub const WEAPON_MASTER: u32 = 1 << 26;
    pub const COUNT: u8 = 27;
    pub const KNOWN: u32 = (1 << Self::COUNT) - 1;

    pub const fn bit(number: u8) -> u32 {
        if number == 0 || number > Self::COUNT {
            0
        } else {
            1 << (number - 1)
        }
    }

    pub const fn from_bits(bits: u32) -> Option<Self> {
        if bits & !Self::KNOWN == 0 {
            Some(Self(bits))
        } else {
            None
        }
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn has(self, mask: u32) -> bool {
        self.0 & mask != 0
    }

    pub const fn is_healing_adept(self, tokugi_id: u8) -> bool {
        matches!(tokugi_id, 32..=36) && self.has(Self::HEALING_ADEPT)
    }

    pub const fn is_element_adept(self, element: u8) -> bool {
        matches!(element, 1..=6) && self.has(1 << (Self::ELEMENT_ADEPT_SHIFT + element as u32 - 1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillList {
    ids: [u8; MAX_KNOWN_SKILLS],
    len: u8,
}

impl Default for SkillList {
    fn default() -> Self {
        Self {
            ids: [0; MAX_KNOWN_SKILLS],
            len: 0,
        }
    }
}

impl SkillList {
    pub fn new(ids: &[u8]) -> Result<Self, SimError> {
        let mut list = Self::default();
        let slots = list
            .ids
            .get_mut(..ids.len())
            .ok_or(SimError::InvalidSkills)?;
        slots.copy_from_slice(ids);
        list.len = u8::try_from(ids.len()).map_err(|_| SimError::InvalidSkills)?;
        if ids.windows(2).all(|pair| pair[0] < pair[1]) {
            Ok(list)
        } else {
            Err(SimError::InvalidSkills)
        }
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.ids[..usize::from(self.len)]
    }

    pub fn contains(&self, tokugi_id: u8) -> bool {
        self.as_slice().binary_search(&tokugi_id).is_ok()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ItemStack {
    pub item_id: u8,
    pub count: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Inventory {
    stacks: [ItemStack; MAX_ITEM_STACKS],
    len: u8,
}

impl Inventory {
    pub fn new(stacks: &[ItemStack]) -> Result<Self, SimError> {
        let mut inventory = Self::default();
        let slots = inventory
            .stacks
            .get_mut(..stacks.len())
            .ok_or(SimError::InvalidInventory)?;
        slots.copy_from_slice(stacks);
        inventory.len = u8::try_from(stacks.len()).map_err(|_| SimError::InvalidInventory)?;
        let ordered = stacks
            .windows(2)
            .all(|pair| pair[0].item_id < pair[1].item_id);
        if ordered && stacks.iter().all(|stack| stack.count > 0) {
            Ok(inventory)
        } else {
            Err(SimError::InvalidInventory)
        }
    }

    pub fn as_slice(&self) -> &[ItemStack] {
        &self.stacks[..usize::from(self.len)]
    }

    pub fn count(&self, item_id: u8) -> u8 {
        self.as_slice()
            .iter()
            .find(|stack| stack.item_id == item_id)
            .map_or(0, |stack| stack.count)
    }

    pub(crate) fn take_one(&mut self, item_id: u8) {
        let len = usize::from(self.len);
        let Some(index) = self.as_slice().iter().position(|s| s.item_id == item_id) else {
            return;
        };
        self.stacks[index].count -= 1;
        if self.stacks[index].count == 0 {
            self.stacks[index..len].rotate_left(1);
            self.len -= 1;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FighterSpec {
    pub species_id: u16,
    pub family: u8,
    pub level: u8,
    pub max_hp: u16,
    pub max_mp: u16,
    pub attack: u16,
    pub defense: u16,
    pub agility: u16,
    pub wisdom: u16,
    pub resistances: [u8; RESISTANCE_COUNT],
    pub traits: Traits,
    pub weapon: u8,
    pub skills: SkillList,
}

impl Default for FighterSpec {
    fn default() -> Self {
        Self {
            species_id: 1,
            family: 0,
            level: 1,
            max_hp: 1,
            max_mp: 0,
            attack: 0,
            defense: 1,
            agility: 0,
            wisdom: 0,
            resistances: [1; RESISTANCE_COUNT],
            traits: Traits::default(),
            weapon: 0,
            skills: SkillList::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TeamSpec<'a> {
    pub fighters: &'a [FighterSpec],
    pub items: Inventory,
}
