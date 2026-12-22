use crate::deed::{Deed, HitKind};
use crate::engine::{Engine, Step};
use crate::family::Flow;
use crate::fighter::MAX_TENSION;
use crate::report::LogEvent;

impl Engine<'_, '_> {
    pub fn focus(&self, deed: &mut Deed, levels: u8) -> Flow {
        let actor = deed.actor;
        let gained = levels.min(MAX_TENSION - self.fighter(actor).tension.min(MAX_TENSION));
        let hit = deed.hit(actor);
        hit.kind = HitKind::Change;
        hit.amount = i16::from(gained);
        hit.landed = gained != 0;
        Flow::Resolve
    }

    pub fn apply_focus(&mut self, deed: &Deed) -> Step {
        let actor = deed.actor;
        let hit = deed.seen(actor);
        if hit.turned || !hit.landed {
            return Ok(());
        }
        let gained = u8::try_from(hit.amount.clamp(0, i16::from(MAX_TENSION))).unwrap_or(0);
        let fighter = self.fighter_mut(actor);
        fighter.tension = (fighter.tension + gained).min(MAX_TENSION);
        let stage = fighter.tension;
        self.log.push(LogEvent::TensionChanged {
            target: actor,
            stage,
        })
    }
}
