use playdqmj1_proto::{ActionFault, ErrorDetail, ProtocolErrorCode, TeamFault};
use playdqmj1_sim::{MemberFault, SimError, TeamRefusal};

#[test]
fn error_details_are_typed_for_teams_and_actions() {
    for (index, &code) in (1u8..).zip(ProtocolErrorCode::ALL) {
        assert_eq!(code.as_u8(), index);
        assert_eq!(ProtocolErrorCode::from_raw(index), Ok(code));
    }
    for (raw, &fault) in (1u16..).zip(TeamFault::ALL) {
        let detail = ErrorDetail::from_raw(ProtocolErrorCode::InvalidTeam, raw);
        assert_eq!(detail, Ok(ErrorDetail::Team(fault)));
    }
    for (raw, &fault) in (1u16..).zip(ActionFault::ALL) {
        let detail = ErrorDetail::from_raw(ProtocolErrorCode::InvalidAction, raw);
        assert_eq!(detail, Ok(ErrorDetail::Action(fault)));
    }
    assert_eq!(
        ErrorDetail::from_raw(ProtocolErrorCode::InvalidTurn, 700),
        Ok(ErrorDetail::Other(700))
    );
}

#[test]
fn each_team_refusal_has_its_own_detail() {
    let member = |fault| TeamRefusal::Member { index: 2, fault };
    let refusals = [
        (TeamRefusal::Size { count: 4 }, TeamFault::Size),
        (TeamRefusal::Items, TeamFault::Items),
        (member(MemberFault::Species), TeamFault::Species),
        (member(MemberFault::Synthesis), TeamFault::Synthesis),
        (member(MemberFault::Level), TeamFault::Level),
        (member(MemberFault::Groups), TeamFault::SkillGroups),
        (member(MemberFault::Points), TeamFault::SkillPoints),
        (member(MemberFault::Origin), TeamFault::Origin),
        (member(MemberFault::Traits), TeamFault::Traits),
        (member(MemberFault::Weapon), TeamFault::Weapon),
        (member(MemberFault::Stats), TeamFault::Stats),
    ];
    for (refusal, fault) in refusals {
        assert_eq!(TeamFault::from(refusal), fault, "{refusal}");
    }
    let named = refusals.map(|(_, fault)| fault);
    assert_eq!(TeamFault::ALL, named);
}

#[test]
fn refused_orders_have_a_detail_unless_the_server_is_at_fault() {
    let slot = 1;
    let (tokugi_id, item_id, formula) = (7, 8, 250);
    let blamed = [
        (SimError::OtherSide { slot }, ActionFault::OtherSide),
        (SimError::InvalidSlot { slot }, ActionFault::EmptySlot),
        (SimError::InactiveSlot { slot }, ActionFault::EmptySlot),
        (SimError::FallenActor { slot }, ActionFault::FaintedActor),
        (
            SimError::InvalidTarget { slot },
            ActionFault::ImpossibleTarget,
        ),
        (
            SimError::InvalidTokugi { tokugi_id },
            ActionFault::UnknownSkill,
        ),
        (
            SimError::UnknownSkill { slot, tokugi_id },
            ActionFault::UnknownSkill,
        ),
        (
            SimError::NotAnItemSlot { slot },
            ActionFault::UnsupportedSkill,
        ),
        (
            SimError::UnsupportedFormula { tokugi_id, formula },
            ActionFault::UnsupportedSkill,
        ),
        (
            SimError::UnsupportedItem { item_id, formula },
            ActionFault::UnsupportedSkill,
        ),
        (
            SimError::UnsupportedInSolo { tokugi_id },
            ActionFault::UnsupportedSkill,
        ),
        (
            SimError::InsufficientMp {
                slot,
                required: 3,
                available: 2,
            },
            ActionFault::NotEnoughMp,
        ),
        (SimError::InvalidItem { item_id }, ActionFault::MissingItem),
        (
            SimError::ItemUnavailable { item_id },
            ActionFault::MissingItem,
        ),
        (
            SimError::DuplicateActor { slot },
            ActionFault::DuplicateOrder,
        ),
        (SimError::MissingOrder { slot }, ActionFault::MissingOrder),
    ];
    for (error, fault) in blamed {
        assert_eq!(ActionFault::from_order_error(error), Some(fault), "{error}");
    }
    let named = blamed.map(|(_, fault)| fault);
    assert!(ActionFault::ALL.iter().all(|fault| named.contains(fault)));
    for error in [
        SimError::BattleOver,
        SimError::InvalidSide { side: 2 },
        SimError::MissingCatalog { name: "ItemTbl" },
        SimError::IncompleteCatalog {
            name: "DamageTbl",
            rows: 0,
        },
        SimError::EventBufferFull { capacity: 0 },
        SimError::ScriptedFighter { slot },
        SimError::InvalidMind { slot },
        SimError::InvalidFighter { side: 0, member: 0 },
        SimError::InvalidTeamSize {
            side: 0,
            count: 0,
            max: 3,
        },
        SimError::TooManyActions { count: 9, max: 8 },
        SimError::InvalidEffects,
        SimError::InvalidStages,
        SimError::InvalidSkills,
        SimError::InvalidInventory,
    ] {
        assert_eq!(ActionFault::from_order_error(error), None, "{error}");
    }
}
