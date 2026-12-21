use playdqmj1_sim::{ActionOutcome, BattleEvent, EventBuffer, SimError};

fn hit(amount: u16) -> BattleEvent {
    BattleEvent {
        outcome: ActionOutcome::HitDamage { amount },
        ..BattleEvent::default()
    }
}

#[test]
fn a_reused_buffer_equals_a_new_one_with_the_same_events() -> Result<(), SimError> {
    let mut reused = EventBuffer::new();
    reused.push(hit(7))?;
    reused.push(hit(8))?;
    reused.clear();
    assert_eq!(reused, EventBuffer::new());

    let mut fresh = EventBuffer::new();
    reused.push(hit(9))?;
    assert_ne!(reused, fresh);
    fresh.push(hit(9))?;
    assert_eq!(reused, fresh);
    fresh.push(BattleEvent::default())?;
    assert_ne!(reused, fresh);
    Ok(())
}
