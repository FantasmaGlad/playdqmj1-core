pub const GAME_PRNG_ADDEND: u32 = 0x795B_3D1F;
pub const ANSI_LCG_MULT: u32 = 0x41C6_4E6D;
pub const ANSI_LCG_ADD: u32 = 0x0000_3039;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PrngState {
    pub counter: u32,
    pub value: u32,
}

impl PrngState {
    pub const fn new(counter: u32, value: u32) -> Self {
        Self { counter, value }
    }

    pub fn next_u32(&mut self) -> u32 {
        let delta = self
            .counter
            .wrapping_add(self.value >> 1)
            .wrapping_add(GAME_PRNG_ADDEND);
        let next = self.value.wrapping_add(delta);
        self.counter = self.counter.wrapping_add(1);
        self.value = next;
        next
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BattlePrng {
    pub solo: PrngState,
    pub synced: PrngState,
    pub draws: u32,
}

impl BattlePrng {
    pub const fn new(solo: PrngState, synced: PrngState) -> Self {
        Self {
            solo,
            synced,
            draws: 0,
        }
    }

    pub fn next_u32(&mut self, use_synced: bool) -> u32 {
        self.draws = self.draws.wrapping_add(1);
        if use_synced {
            self.synced.next_u32()
        } else {
            self.solo.next_u32()
        }
    }

    pub fn next_rem(&mut self, use_synced: bool, divisor: u32) -> u32 {
        let raw = self.next_u32(use_synced);
        if divisor == 0 { 0 } else { raw % divisor }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AnsiLcg {
    pub state: u32,
}

impl AnsiLcg {
    pub const fn new(state: u32) -> Self {
        Self { state }
    }

    pub fn next_u16(&mut self) -> u16 {
        self.state = self
            .state
            .wrapping_mul(ANSI_LCG_MULT)
            .wrapping_add(ANSI_LCG_ADD);
        u16::try_from((self.state >> 16) & 0x7FFF).unwrap_or(0)
    }
}
