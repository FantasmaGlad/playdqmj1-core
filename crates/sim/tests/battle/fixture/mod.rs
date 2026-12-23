pub mod aims;
pub mod catalog;
pub mod events;
pub mod tables;

use playdqmj1_sim::{
    ActionKind, BattleLog, BattleMode, BattleOrder, BattlePrng, BattleState, FighterSpec,
    Inventory, ItemStack, PrngState, SimError, SkillList, TeamSpec, TurnSummary, resolve_turn,
};
use tables::Tables;

pub const IDLE: u8 = 235;

pub type Fault = Box<dyn std::error::Error>;

#[derive(Clone)]
pub struct Scene {
    pub name: &'static str,
    pub mode: BattleMode,
    pub seed: (u32, u32),
    pub teams: [Vec<FighterSpec>; 2],
    pub items: [Vec<ItemStack>; 2],
    pub turns: Vec<Vec<BattleOrder>>,
    pub instinct: u8,
}

pub struct Report {
    pub state: BattleState,
    pub turns: Vec<(TurnSummary, BattleLog)>,
}

pub fn fighter(skills: &[u8]) -> FighterSpec {
    let mut skills = skills.to_vec();
    skills.push(IDLE);
    skills.sort_unstable();
    FighterSpec {
        family: 5,
        level: 20,
        max_hp: 400,
        max_mp: 200,
        attack: 200,
        defense: 100,
        agility: 100,
        wisdom: 200,
        skills: SkillList::new(&skills).unwrap_or_default(),
        ..FighterSpec::default()
    }
}

pub const fn attack(actor: u8, target: u8) -> BattleOrder {
    order(actor, target, ActionKind::Attack)
}

pub const fn defend(actor: u8) -> BattleOrder {
    order(actor, actor, ActionKind::Defend)
}

pub const fn cast(actor: u8, tokugi_id: u8, target: u8) -> BattleOrder {
    order(actor, target, ActionKind::Skill(tokugi_id))
}

pub const fn give(actor: u8, item_id: u8, target: u8) -> BattleOrder {
    order(actor, target, ActionKind::Item(item_id))
}

pub const fn order(actor: u8, target: u8, kind: ActionKind) -> BattleOrder {
    BattleOrder {
        actor,
        target,
        kind,
    }
}

pub fn idlers(state: &BattleState, orders: &[BattleOrder]) -> Vec<BattleOrder> {
    (0..8)
        .filter(|&slot| state.foe_view(slot).is_some_and(|view| view.alive))
        .filter(|&slot| orders.iter().all(|order| order.actor != slot))
        .map(|slot| cast(slot, IDLE, slot))
        .collect()
}

impl Scene {
    pub fn new(name: &'static str, seed: (u32, u32), teams: [Vec<FighterSpec>; 2]) -> Self {
        Self {
            name,
            mode: BattleMode::Arena,
            seed,
            teams,
            items: [Vec::new(), Vec::new()],
            turns: Vec::new(),
            instinct: 0,
        }
    }

    pub fn in_solo(mut self) -> Self {
        self.mode = BattleMode::Solo;
        self
    }

    pub fn seeded(mut self, value: u32) -> Self {
        self.seed.1 = value;
        self
    }

    pub fn stock(mut self, side: usize, item_id: u8, count: u8) -> Self {
        self.items[side].push(ItemStack { item_id, count });
        self
    }

    pub fn turn(mut self, orders: &[BattleOrder]) -> Self {
        let mut orders = orders.to_vec();
        if let Ok(Report { state, .. }) = self.play() {
            orders.extend(idlers(&state, &orders));
        }
        self.turns.push(orders);
        self
    }

    pub fn up_to(&self, count: usize) -> Self {
        let mut scene = self.clone();
        scene.turns.truncate(count);
        scene
    }

    pub fn start(&self) -> Result<BattleState, SimError> {
        let seed = PrngState::new(self.seed.0, self.seed.1);
        let team = |side: usize| -> Result<TeamSpec<'_>, SimError> {
            Ok(TeamSpec {
                fighters: &self.teams[side],
                items: Inventory::new(&self.items[side])?,
            })
        };
        let prng = BattlePrng::new(seed, seed);
        let mut state = BattleState::start(self.mode, prng, [team(0)?, team(1)?])?;
        for (slot, _) in (4..).zip(&self.teams[1]) {
            state.set_instinct(slot, self.instinct)?;
        }
        Ok(state)
    }

    pub fn play(&self) -> Result<Report, Fault> {
        let tables = Tables::synthetic();
        let rules = tables.rules()?;
        let mut state = self.start()?;
        let mut turns = Vec::new();
        for orders in &self.turns {
            let mut log = BattleLog::new();
            let summary = resolve_turn(&mut state, orders, &rules, &mut log)
                .map_err(|error| format!("{}: {error}", self.name))?;
            turns.push((summary, log));
        }
        Ok(Report { state, turns })
    }
}
