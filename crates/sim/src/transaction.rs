use crate::error::SimError;
use crate::events::EventBuffer;
use crate::state::BattleState;

pub(crate) fn commit_on_success<T>(
    state: &mut BattleState,
    events: &mut EventBuffer,
    run: impl FnOnce(&mut BattleState, &mut EventBuffer) -> Result<T, SimError>,
) -> Result<T, SimError> {
    let mut next_state = *state;
    let mut next_events = *events;
    let value = run(&mut next_state, &mut next_events)?;
    *state = next_state;
    *events = next_events;
    Ok(value)
}
