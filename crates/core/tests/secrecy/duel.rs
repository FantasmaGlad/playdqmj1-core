use core::num::NonZeroU64;

use playdqmj1_core::proto::{
    Board, DIGEST_KEY_LEN, DigestKey, Events, KeyId, League, MAX_SERVER_FRAME, MatchStarted,
    Nickname, PlayerCard, SEED_LEN, ServerMessage, ShownEvent, TurnResolved, encode_server_frame,
    seed_commitment, seed_turn, turn_digest,
};
use playdqmj1_core::sim::{
    ActionKind, AnsiLcg, BattleLog, BattleMode, BattleOrder, BattlePrng, BattleRules, BattleState,
    ChangeSource, Effect, FighterSpec, Inventory, ItemStack, LogEvent, Outline, SkillList,
    TeamSpec, Traits, item_slot, resolve_turn, validate_order,
};

use crate::Fault;
use crate::fork::Vitals;
use crate::tables::{CASTABLE, QUIET, USABLE};

const MATCH_ID: u64 = 77;
const KEY: DigestKey = DigestKey([0x3C; DIGEST_KEY_LEN]);
const SLOTS: [u8; 6] = [0, 1, 2, 4, 5, 6];

pub struct Line {
    pub raw: usize,
    text: String,
}

pub struct Shown {
    pub vitals: [Vitals; 8],
    pub draws: u32,
    pub orders: Vec<BattleOrder>,
    pub log: Vec<LogEvent>,
    pub screen: Vec<Line>,
    pub outlines: Vec<String>,
    pub frame: Vec<u8>,
}

impl Shown {
    pub fn line(&self, at: usize) -> Option<&str> {
        self.screen.get(at).map(|line| line.text.as_str())
    }
}

pub struct Duel<'r> {
    rules: &'r BattleRules<'r>,
    viewer: u8,
    veiled: [bool; 2],
    seed: [u8; SEED_LEN],
    choices: AnsiLcg,
    states: [BattleState; 2],
}

fn fighter(member: u8, veiled: bool) -> Result<FighterSpec, Fault> {
    let mut known = CASTABLE.to_vec();
    let mut traits = [Traits::HP_RECOVERY, Traits::RIPOSTE, 0][usize::from(member)];
    if veiled {
        known.push(u8::MAX);
        traits |= [0, Traits::HEALING_ADEPT, Traits::MP_RECOVERY][usize::from(member)];
        traits |= Traits::MP_SAVER;
    }
    Ok(FighterSpec {
        species_id: u16::from(member) + 1,
        level: 20,
        max_hp: if veiled { 415 } else { 408 },
        max_mp: if veiled { 243 } else { 105 },
        attack: 260,
        defense: 90,
        agility: 100 + 20 * u16::from(member),
        wisdom: [15, 500, 900][usize::from(member)],
        traits: Traits::from_bits(traits).ok_or("known traits")?,
        skills: SkillList::new(&known)?,
        ..FighterSpec::default()
    })
}

fn stock(veiled: bool) -> Result<Inventory, Fault> {
    let count = if veiled { 90 } else { 1 };
    let mut stacks = USABLE.map(|item_id| ItemStack { item_id, count }).to_vec();
    if veiled {
        stacks.push(ItemStack {
            item_id: 30,
            count: 1,
        });
    }
    Ok(Inventory::new(&stacks)?)
}

fn start(veiled: [bool; 2]) -> Result<BattleState, Fault> {
    let mut fighters = [[FighterSpec::default(); 3]; 2];
    for (team, veiled) in fighters.iter_mut().zip(veiled) {
        for (member, spec) in (0..).zip(team) {
            *spec = fighter(member, veiled)?;
        }
    }
    let [first, second] = &fighters;
    let teams = [
        TeamSpec {
            fighters: first,
            items: stock(veiled[0])?,
        },
        TeamSpec {
            fighters: second,
            items: stock(veiled[1])?,
        },
    ];
    let prng = BattlePrng::default();
    Ok(BattleState::start(BattleMode::WifiSynced, prng, teams)?)
}

fn screen(event: LogEvent, viewer: u8) -> Option<String> {
    let is_own = |slot: u8| slot / 4 == viewer;
    Some(match event {
        LogEvent::Healed { target, source, .. } if !is_own(target) => {
            format!("{target} recovers HP by {source:?}")
        }
        LogEvent::MpChanged {
            target,
            source: ChangeSource::Cost | ChangeSource::Trait,
            ..
        } if !is_own(target) => return None,
        LogEvent::MpChanged {
            target,
            delta: 1..,
            source,
        } if !is_own(target) => format!("{target} recovers MP by {source:?}"),
        LogEvent::ItemUsed { actor, item_id, .. } if !is_own(actor) => {
            format!("{actor} uses {item_id}")
        }
        other => format!("{other:?}"),
    })
}

fn vitals_of(state: &BattleState) -> [Vitals; 8] {
    [0, 1, 2, 3, 4, 5, 6, 7].map(|slot| {
        state
            .monster_view(slot)
            .map_or_else(Vitals::default, |view| Vitals {
                hp: view.hp,
                max_hp: view.max_hp,
                mp: view.mp,
                max_mp: view.max_mp,
            })
    })
}

fn outline(event: ShownEvent) -> Option<String> {
    match event {
        ShownEvent::Told(_) => None,
        ShownEvent::Outlined(Outline::Healed { source, .. }) => Some(format!("HP {source:?}")),
        ShownEvent::Outlined(Outline::MpRestored { source, .. }) => Some(format!("MP {source:?}")),
        ShownEvent::Outlined(Outline::ItemUsed { .. }) => Some("item".to_owned()),
    }
}

fn encode(message: &ServerMessage<'_>) -> Result<Vec<u8>, Fault> {
    let mut frame = vec![0; MAX_SERVER_FRAME];
    let len = encode_server_frame(message, &mut frame)?;
    frame.truncate(len);
    Ok(frame)
}

impl<'r> Duel<'r> {
    pub fn new(
        rules: &'r BattleRules<'r>,
        battle: u8,
        viewer: u8,
        veiled: [bool; 2],
    ) -> Result<Self, Fault> {
        Ok(Self {
            rules,
            viewer,
            veiled,
            seed: [battle; SEED_LEN],
            choices: AnsiLcg::new(u32::from(battle)),
            states: [start([false; 2])?, start(veiled)?],
        })
    }

    fn below(&mut self, bound: usize) -> usize {
        usize::from(self.choices.next_u16()) % bound
    }

    pub fn is_over(&self) -> bool {
        self.states[0].winner().is_some()
    }

    fn board(&self, state: &BattleState) -> Result<Board, Fault> {
        let (own, other): (Vec<u8>, Vec<u8>) =
            SLOTS.iter().partition(|&&slot| slot / 4 == self.viewer);
        let allies: Vec<_> = own
            .iter()
            .filter_map(|&slot| state.monster_view(slot))
            .collect();
        let foes: Vec<_> = other
            .iter()
            .filter_map(|&slot| state.foe_view(slot))
            .collect();
        let sides = [0, 1].map(|side| state.side_view(side).unwrap_or_default());
        Ok(Board::new(&allies, &foes, sides)?)
    }

    pub fn opening(&self) -> Result<[Vec<u8>; 2], Fault> {
        let card = PlayerCard {
            nickname: Nickname::from_str_checked("Joker")?,
            key_id: KeyId([1; 16]),
            rating: 1_500,
            ranked: true,
        };
        let opening = |state: &BattleState| {
            encode(&ServerMessage::MatchStarted(MatchStarted {
                match_id: MATCH_ID,
                league: League::Vanilla,
                ranked: true,
                your_side: self.viewer,
                resumed: false,
                turn: state.turn(),
                deadline_ms: 1,
                seed_commitment: seed_commitment(MATCH_ID, &self.seed),
                players: [card; 2],
                board: self.board(state)?,
            }))
        };
        let [plain, veiled] = &self.states;
        Ok([opening(plain)?, opening(veiled)?])
    }

    fn is_valid(&self, order: BattleOrder) -> bool {
        self.states
            .iter()
            .all(|state| validate_order(state, &order, self.rules).is_ok())
    }

    fn pick(&mut self, actor: u8, skills: &[u8]) -> BattleOrder {
        for _ in 0..8 {
            let kind = match self.below(4) {
                0 | 1 => ActionKind::Attack,
                _ => ActionKind::Skill(skills[self.below(skills.len())]),
            };
            let target = SLOTS[self.below(SLOTS.len())];
            let order = BattleOrder {
                actor,
                target,
                kind,
            };
            if self.is_valid(order) {
                return order;
            }
        }
        self.strike_anyone(actor)
    }

    fn strike_anyone(&self, actor: u8) -> BattleOrder {
        let strike = |target| BattleOrder {
            actor,
            target,
            kind: ActionKind::Attack,
        };
        let struck = SLOTS
            .map(strike)
            .into_iter()
            .find(|&order| self.is_valid(order));
        struck.unwrap_or(strike(actor))
    }

    fn supply(&mut self, side: u8) -> Option<BattleOrder> {
        let order = BattleOrder {
            actor: item_slot(side),
            target: side * 4 + self.below(3).to_le_bytes()[0],
            kind: ActionKind::Item(USABLE[self.below(USABLE.len())]),
        };
        (self.below(2) == 0 && self.is_valid(order)).then_some(order)
    }

    fn orders(&mut self) -> [Vec<BattleOrder>; 2] {
        let mut plain = Vec::new();
        let mut veiled = Vec::new();
        for slot in SLOTS {
            let Some(view) = self.states[0].monster_view(slot).filter(|view| view.hp > 0) else {
                continue;
            };
            let helpless = [Effect::Sleep, Effect::Paralysis]
                .iter()
                .any(|&effect| view.effects.has(effect));
            let order = self.pick(slot, if helpless { &QUIET } else { &CASTABLE });
            plain.push(order);
            let is_veiled = self.veiled[usize::from(slot / 4)];
            veiled.push(if helpless && is_veiled {
                self.pick(slot, &QUIET)
            } else {
                order
            });
        }
        for side in [0, 1] {
            let given = self.supply(side);
            plain.extend(given);
            veiled.extend(given);
        }
        [plain, veiled]
    }

    pub fn play_turn(&mut self) -> Result<[Shown; 2], Fault> {
        let [plain, veiled] = self.orders();
        Ok([self.resolve(0, &plain)?, self.resolve(1, &veiled)?])
    }

    fn resolve(&mut self, index: usize, orders: &[BattleOrder]) -> Result<Shown, Fault> {
        let mut state = self.states[index];
        let vitals = vitals_of(&state);
        seed_turn(&mut state, MATCH_ID, &self.seed);
        let mut log = BattleLog::new();
        let summary = resolve_turn(&mut state, orders, self.rules, &mut log)?;
        self.states[index] = state;
        let log = log.as_slice();
        let events = Events::new(log, self.viewer)?;
        let frame = encode(&ServerMessage::TurnResolved(TurnResolved {
            match_id: MATCH_ID,
            turn: summary.turn,
            turn_digest: turn_digest(&KEY, MATCH_ID, summary.turn, summary.digest),
            next_deadline_ms: NonZeroU64::new(1),
            board: self.board(&state)?,
            events,
        }))?;
        Ok(Shown {
            vitals,
            draws: summary.draws,
            orders: orders.to_vec(),
            log: log.to_vec(),
            screen: (0..)
                .zip(log)
                .filter_map(|(raw, &event)| {
                    screen(event, self.viewer).map(|text| Line { raw, text })
                })
                .collect(),
            outlines: events.iter().filter_map(outline).collect(),
            frame,
        })
    }
}
