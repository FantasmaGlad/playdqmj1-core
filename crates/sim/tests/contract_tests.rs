use playdqmj1_sim::{
    ActiveEffect, BattleLog, BattleMode, EFFECT_COUNT, Effect, EffectSet, Inventory, ItemStack,
    LogEvent, MAX_ITEM_STACKS, MAX_KNOWN_SKILLS, MAX_LOG_EVENTS, SimError, SkillList, Stage,
    StageSet, StatKind, Traits,
};

#[test]
fn effects_keep_their_level_and_counter() {
    let mut set = EffectSet::default();
    set.set(Effect::Blindness, 9, 3);
    set.set(Effect::Poison, 2, 0);
    set.set(Effect::Guard, 1, 40);
    let active: Vec<ActiveEffect> = set.iter().collect();
    let expected = [
        (Effect::Poison, 2, 0),
        (Effect::Blindness, 3, 3),
        (Effect::Guard, 1, 15),
    ]
    .map(|(effect, level, turns)| ActiveEffect {
        effect,
        level,
        turns,
    });
    assert_eq!(active, expected);
    assert!(set.clear(Effect::Poison));
    assert!(!set.clear(Effect::Poison));
    assert!(!set.has(Effect::Poison));
}

#[test]
fn effect_bytes_accept_only_reachable_values() {
    assert_eq!(Effect::ALL.len(), EFFECT_COUNT);
    for (index, effect) in Effect::ALL.iter().enumerate() {
        for packed in 0..=u8::MAX {
            let mut bytes = [0; EFFECT_COUNT];
            bytes[index] = packed;
            let level = packed >> 4;
            let reachable = packed == 0 || (1..=effect.max_level()).contains(&level);
            let parsed = EffectSet::from_bytes(bytes);
            assert_eq!(parsed.is_ok(), reachable, "{effect:?} {packed:#04x}");
            if let Ok(set) = parsed {
                assert_eq!(set.as_bytes(), &bytes);
                assert_eq!(set.level(*effect), level);
            }
        }
    }
}

#[test]
fn stages_stay_within_two_steps_and_drop_the_counter_at_zero() {
    let mut stages = StageSet::default();
    stages.set(StatKind::Agility, -7, 20);
    assert_eq!(
        stages.get(StatKind::Agility),
        Stage {
            level: -2,
            turns: 15,
        }
    );
    stages.set(StatKind::Agility, 0, 4);
    assert_eq!(stages, StageSet::default());
    let refused = [
        Stage { level: 3, turns: 0 },
        Stage { level: 0, turns: 1 },
        Stage {
            level: 1,
            turns: 16,
        },
    ];
    for stage in refused {
        let mut values = [Stage::default(); 4];
        values[1] = stage;
        assert_eq!(StageSet::from_stages(values), Err(SimError::InvalidStages));
    }
}

#[test]
fn the_log_refuses_an_event_beyond_its_capacity() -> Result<(), SimError> {
    assert!(size_of::<LogEvent>() <= 8);
    let mut log = BattleLog::new();
    for _ in 0..MAX_LOG_EVENTS {
        log.push(LogEvent::Fainted { target: 3 })?;
    }
    assert_eq!(
        log.push(LogEvent::Fainted { target: 3 }),
        Err(SimError::EventBufferFull {
            capacity: MAX_LOG_EVENTS,
        })
    );
    log.clear();
    assert_eq!(log, BattleLog::new());
    Ok(())
}

#[test]
fn skill_lists_are_bounded_sorted_and_unique() -> Result<(), SimError> {
    let full: Vec<u8> = (0..=u8::MAX).take(MAX_KNOWN_SKILLS).collect();
    let list = SkillList::new(&full)?;
    assert_eq!(list.as_slice(), full);
    assert!(list.contains(29));
    assert!(!list.contains(30));
    let too_long: Vec<u8> = (0..=u8::MAX).take(MAX_KNOWN_SKILLS + 1).collect();
    for refused in [too_long.as_slice(), &[4, 4], &[5, 4]] {
        assert_eq!(SkillList::new(refused), Err(SimError::InvalidSkills));
    }
    Ok(())
}

#[test]
fn inventories_are_bounded_sorted_and_hold_no_empty_stack() -> Result<(), SimError> {
    let stack = |item_id, count| ItemStack { item_id, count };
    let inventory = Inventory::new(&[stack(1, 3), stack(9, 1)])?;
    assert_eq!(inventory.count(9), 1);
    assert_eq!(inventory.count(2), 0);
    let too_many = [stack(1, 1); MAX_ITEM_STACKS + 1];
    for refused in [
        too_many.as_slice(),
        &[stack(1, 0)],
        &[stack(2, 1), stack(2, 1)],
        &[stack(3, 1), stack(2, 1)],
    ] {
        assert_eq!(Inventory::new(refused), Err(SimError::InvalidInventory));
    }
    Ok(())
}

#[test]
fn traits_refuse_undocumented_bits() {
    let traits = Traits::from_bits(Traits::RIPOSTE | (0b10_0001 << Traits::ELEMENT_ADEPT_SHIFT));
    assert!(traits.is_some_and(|t| t.has(Traits::RIPOSTE)));
    assert!(traits.is_some_and(|t| t.is_element_adept(1) && t.is_element_adept(6)));
    assert!(traits.is_some_and(|t| !t.is_element_adept(0) && !t.is_element_adept(2)));
    let last = Traits::bit(Traits::COUNT);
    assert_eq!(last, Traits::WEAPON_MASTER);
    assert!(Traits::from_bits(last).is_some_and(|t| t.bits() == last));
    assert_eq!([0, 28, u8::MAX].map(Traits::bit), [0; 3]);
    assert_eq!(Traits::from_bits(1 << 27), None);
    assert_eq!(Traits::from_bits(1 << 31), None);
}

#[test]
fn the_healing_trait_covers_the_five_healing_spells() {
    let adept = Traits::from_bits(Traits::HEALING_ADEPT).unwrap_or_default();
    let covered: Vec<u8> = (0..=u8::MAX)
        .filter(|&id| adept.is_healing_adept(id))
        .collect();
    assert_eq!(covered, [32, 33, 34, 35, 36]);
    assert!((0..=u8::MAX).all(|id| !Traits::default().is_healing_adept(id)));
}

#[test]
fn only_the_five_modes_of_the_game_are_named() {
    let named: Vec<(u8, BattleMode)> = (0..=u8::MAX)
        .filter_map(|raw| Some((raw, BattleMode::from_raw(raw)?)))
        .collect();
    let expected = [
        (0x00, BattleMode::Solo),
        (0x02, BattleMode::Arena),
        (0x40, BattleMode::WifiA),
        (0x41, BattleMode::WifiB),
        (0x80, BattleMode::WifiSynced),
    ];
    assert_eq!(named, expected);
    assert!(named.iter().all(|&(raw, mode)| mode as u8 == raw));
}
