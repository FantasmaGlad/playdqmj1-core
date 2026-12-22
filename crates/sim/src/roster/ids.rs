#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct IdSet([u32; 8]);

impl IdSet {
    pub fn insert(&mut self, id: u8) {
        self.0[usize::from(id >> 5)] |= 1 << (id & 31);
    }

    pub fn contains(&self, id: u8) -> bool {
        self.0[usize::from(id >> 5)] & (1 << (id & 31)) != 0
    }

    pub fn iter(&self) -> impl Iterator<Item = u8> {
        (0..=u8::MAX).filter(|&id| self.contains(id))
    }
}
