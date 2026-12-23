use super::tables::{ItemRow, SkillRow};

pub struct Flag;

impl Flag {
    pub const PHYSICAL: u32 = 1;
    pub const SPELL: u32 = 1 << 1;
    pub const DANCE: u32 = 1 << 2;
    pub const BREATH: u32 = 1 << 3;
    pub const PRIORITY: u32 = 1 << 4;
    pub const CRITICAL: u32 = 1 << 5;
    pub const GUARDED: u32 = 1 << 6;
    pub const BARRED: u32 = 1 << 7;
    pub const NEEDS_SIGHT: u32 = 1 << 8;
    pub const DODGED: u32 = 1 << 9;
    pub const ATTACK_STAGE: u32 = 1 << 10;
    pub const SHROUDED: u32 = 1 << 11;
    pub const MIRRORED: u32 = 1 << 12;
    pub const WAKES: u32 = 1 << 13;
    pub const BULWARKED: u32 = 1 << 14;
    pub const EXPOSED: u32 = 1 << 16;
    pub const SIDE_SEALED: u32 = 1 << 18;
    pub const WARDED: u32 = 1 << 21;
    pub const MEMORABLE: u32 = 1 << 22;
    pub const COUNTERED: u32 = 1 << 23;
    pub const RIPOSTED: u32 = 1 << 24;
    pub const BRACED: u32 = 1 << 25;
}

const TECHNIQUE: u32 = Flag::PHYSICAL
    | Flag::GUARDED
    | Flag::NEEDS_SIGHT
    | Flag::DODGED
    | Flag::ATTACK_STAGE
    | Flag::SHROUDED
    | Flag::WAKES
    | Flag::BULWARKED
    | Flag::EXPOSED
    | Flag::WARDED
    | Flag::COUNTERED
    | Flag::RIPOSTED
    | Flag::BRACED;
const SWING: u32 = TECHNIQUE | Flag::CRITICAL;
const SPELL: u32 = Flag::SPELL
    | Flag::SHROUDED
    | Flag::MIRRORED
    | Flag::BULWARKED
    | Flag::SIDE_SEALED
    | Flag::WARDED
    | Flag::MEMORABLE
    | Flag::BRACED;
const CHARM: u32 =
    Flag::SPELL | Flag::SHROUDED | Flag::MIRRORED | Flag::SIDE_SEALED | Flag::MEMORABLE;
const BREATH: u32 = Flag::BREATH
    | Flag::BARRED
    | Flag::SHROUDED
    | Flag::BULWARKED
    | Flag::SIDE_SEALED
    | Flag::MEMORABLE;
const STANCE: u32 = Flag::PRIORITY | Flag::SHROUDED;

pub const RELUCTANT: u8 = 62;
pub const TARDY: u8 = 36;
pub const SET_APART: [u8; 2] = [RELUCTANT, TARDY];
const FIRE: u8 = 1;
const ICE: u8 = 2;
const DEATH: u8 = 13;
const AILMENT: u8 = 14;
const RESISTIBLE: [u8; 2] = [5, 5];
const CERTAIN: [u8; 2] = [1, 1];

const fn skill(id: u8, formula: u8) -> SkillRow {
    SkillRow {
        id,
        formula,
        reach: 0,
        side: 2,
        spread: false,
        cost: 3,
        kind: 0,
        enemy: [0, 0],
        player: [0, 0],
        wisdom: [0, 0],
        variance: 0,
        element: 0,
        categories: [0, 0],
        flags: 0,
        cap: u16::MAX,
        tension: 0,
        weapon: 0,
    }
}

const fn blow(id: u8, formula: u8) -> SkillRow {
    SkillRow {
        flags: TECHNIQUE,
        cap: 9_999,
        tension: 3,
        weapon: 0x11C,
        ..skill(id, formula)
    }
}

const fn swing(id: u8, cost: i16) -> SkillRow {
    SkillRow {
        cost,
        flags: SWING,
        ..blow(id, 0)
    }
}

const fn ridden(id: u8, formula: u8) -> SkillRow {
    SkillRow {
        element: AILMENT,
        categories: CERTAIN,
        ..blow(id, formula)
    }
}

const fn power(id: u8, formula: u8, flags: u32) -> SkillRow {
    SkillRow {
        enemy: [20, 30],
        player: [40, 80],
        variance: 5,
        element: FIRE,
        categories: RESISTIBLE,
        flags,
        cap: 300,
        tension: 1,
        ..skill(id, formula)
    }
}

const fn spell(id: u8, formula: u8) -> SkillRow {
    SkillRow {
        wisdom: [100, 300],
        ..power(id, formula, SPELL)
    }
}

const fn ailment(id: u8, formula: u8, flags: u32) -> SkillRow {
    SkillRow {
        element: AILMENT,
        categories: CERTAIN,
        flags,
        ..skill(id, formula)
    }
}

const fn boon(id: u8, formula: u8, flags: u32) -> SkillRow {
    SkillRow {
        side: 1,
        flags,
        ..skill(id, formula)
    }
}

const fn stance(id: u8, formula: u8, flags: u32) -> SkillRow {
    SkillRow {
        side: 0,
        flags,
        ..skill(id, formula)
    }
}

const fn grouped(row: SkillRow) -> SkillRow {
    SkillRow {
        reach: 3,
        spread: true,
        ..row
    }
}

const fn walking(row: SkillRow) -> SkillRow {
    SkillRow {
        reach: 1,
        spread: true,
        ..row
    }
}

const fn costing(cost: i16, row: SkillRow) -> SkillRow {
    SkillRow { cost, ..row }
}

const fn healing(id: u8, formula: u8) -> SkillRow {
    SkillRow {
        side: 1,
        player: [60, 90],
        element: 0,
        categories: [0, 0],
        flags: CHARM,
        ..power(id, formula, CHARM)
    }
}

pub const SKILLS: &[SkillRow] = &[
    swing(0, 0),
    spell(1, 2),
    grouped(spell(9, 10)),
    ailment(29, 26, CHARM),
    walking(SkillRow {
        element: DEATH,
        categories: [10, 9],
        ..ailment(30, 27, CHARM)
    }),
    walking(ailment(31, 28, CHARM)),
    healing(32, 29),
    healing(34, 31),
    grouped(healing(35, 32)),
    costing(-2, boon(37, 34, Flag::SHROUDED)),
    costing(-1, boon(38, 35, Flag::SHROUDED)),
    boon(39, 36, CHARM),
    boon(40, 37, CHARM),
    costing(-1, walking(boon(41, 38, CHARM))),
    boon(42, 39, CHARM),
    walking(boon(43, 40, CHARM)),
    boon(44, 41, CHARM),
    walking(boon(45, 42, CHARM)),
    ailment(46, 43, CHARM),
    boon(48, 45, CHARM),
    ailment(50, 47, CHARM),
    boon(52, 49, CHARM),
    ailment(54, 51, CHARM),
    boon(56, 53, CHARM),
    ailment(58, 55, CHARM),
    walking(ailment(60, 57, CHARM)),
    ailment(61, 58, CHARM),
    walking(ailment(RELUCTANT, 59, CHARM)),
    SkillRow {
        kind: 3,
        ..grouped(healing(TARDY, 33))
    },
    ailment(63, 60, CHARM),
    ailment(64, 61, CHARM),
    stance(66, 63, CHARM & !Flag::MIRRORED),
    ailment(67, 64, CHARM),
    stance(69, 66, STANCE | Flag::SPELL),
    boon(71, 68, CHARM),
    grouped(power(72, 69, BREATH)),
    grouped(SkillRow {
        element: ICE,
        ..power(76, 73, BREATH)
    }),
    costing(
        -1,
        SkillRow {
            element: FIRE,
            categories: RESISTIBLE,
            flags: SPELL,
            ..skill(81, 77)
        },
    ),
    walking(boon(82, 78, CHARM)),
    grouped(ailment(83, 79, CHARM)),
    SkillRow {
        element: FIRE,
        categories: RESISTIBLE,
        ..blow(84, 80)
    },
    SkillRow {
        element: FIRE,
        categories: RESISTIBLE,
        ..blow(85, 81)
    },
    blow(98, 94),
    blow(99, 95),
    blow(100, 96),
    grouped(blow(101, 97)),
    blow(102, 98),
    ridden(104, 100),
    blow(105, 101),
    ridden(106, 102),
    blow(107, 103),
    ridden(109, 104),
    ridden(110, 105),
    ridden(111, 106),
    ridden(112, 107),
    ridden(113, 108),
    ridden(114, 109),
    ridden(115, 110),
    ridden(116, 111),
    ridden(117, 112),
    ridden(118, 113),
    ridden(119, 114),
    ridden(120, 115),
    ridden(121, 116),
    ridden(122, 117),
    power(123, 118, TECHNIQUE & !Flag::PHYSICAL),
    grouped(power(124, 119, TECHNIQUE & !Flag::PHYSICAL)),
    power(126, 121, TECHNIQUE & !Flag::PHYSICAL),
    SkillRow {
        flags: Flag::BULWARKED | Flag::BRACED,
        ..power(135, 130, 0)
    },
    grouped(power(136, 131, Flag::BULWARKED)),
    grouped(power(137, 132, Flag::BULWARKED)),
    stance(147, 142, STANCE),
    stance(148, 1, STANCE),
    stance(149, 143, STANCE),
    blow(150, 144),
    ridden(151, 145),
    blow(152, 146),
    walking(ailment(153, 147, Flag::DANCE)),
    walking(ailment(154, 148, 0)),
    walking(ailment(155, 149, Flag::BREATH)),
    walking(ailment(156, 150, Flag::BREATH)),
    ailment(158, 152, Flag::DANCE),
    costing(0, ailment(159, 60, Flag::DANCE | Flag::SIDE_SEALED)),
    ailment(162, 153, 0),
    stance(165, 154, Flag::DANCE | Flag::SHROUDED),
    grouped(ailment(168, 157, 0)),
    grouped(boon(169, 158, 0)),
    ailment(170, 159, 0),
    grouped(ailment(171, 160, 0)),
    grouped(SkillRow {
        side: 3,
        ..skill(172, 161)
    }),
    costing(0, stance(173, 162, Flag::BREATH | Flag::SHROUDED)),
    ailment(174, 163, 0),
    walking(ailment(175, 164, 0)),
    walking(ailment(176, 165, 0)),
    ailment(177, 166, 0),
    grouped(boon(178, 167, 0)),
    stance(179, 168, Flag::SHROUDED),
    stance(180, 169, STANCE | Flag::BREATH),
    SkillRow {
        spread: true,
        ..boon(182, 170, 0)
    },
    SkillRow {
        spread: true,
        ..boon(183, 171, 0)
    },
    ailment(187, 172, Flag::SHROUDED),
    boon(188, 173, CHARM),
    blow(193, 174),
    stance(197, 175, 0),
    costing(0, stance(218, 1, STANCE)),
    costing(0, stance(219, 176, 0)),
    costing(0, stance(220, 177, Flag::SHROUDED)),
    stance(222, 179, Flag::SHROUDED),
    SkillRow {
        side: 1,
        ..swing(233, 0)
    },
    swing(234, 0),
    costing(0, stance(235, 180, 0)),
    costing(0, walking(boon(244, 189, 0))),
    costing(0, grouped(healing(245, 190))),
];

const fn item(id: u8, formula: u8, reach: u8, span: [u8; 2], use_up: u8) -> ItemRow {
    ItemRow {
        id,
        formula,
        reach,
        span,
        use_up,
    }
}

pub const ITEMS: &[ItemRow] = &[
    item(0, 191, 0, [0, 0], 0),
    item(1, 192, 0, [30, 40], 100),
    item(4, 195, 3, [20, 60], 100),
    item(6, 197, 0, [10, 25], 100),
    item(8, 199, 0, [0, 0], 30),
    item(9, 200, 0, [0, 0], 100),
    item(10, 39, 0, [0, 0], 100),
    item(11, 201, 0, [0, 0], 100),
    item(12, 202, 0, [0, 0], 100),
    item(13, 203, 0, [0, 0], 100),
    item(14, 41, 0, [0, 0], 100),
    item(15, 204, 0, [0, 0], 100),
    item(16, 78, 1, [0, 0], 100),
    item(17, 205, 0, [0, 0], 100),
    item(18, 67, 1, [0, 0], 100),
];
