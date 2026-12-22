use super::container::{Damage, Seeds, container, dictionary_len, offset_dictionary, sized_block};
use playdqmj1_core::formats::g3d::nsbca::{BCA0_MAGIC, JNT0_MAGIC, Nsbca};
use playdqmj1_core::formats::g3d::nsbma::{BMA0_MAGIC, MAT0_MAGIC, Nsbma};
use playdqmj1_core::formats::g3d::nsbta::{BTA0_MAGIC, Nsbta, SRT0_MAGIC};

struct Animations {
    names: Vec<Vec<u8>>,
    items: Vec<Vec<u8>>,
}

impl Animations {
    fn build(seeds: &mut Seeds<'_>) -> Self {
        let count = seeds.count(3);
        Self {
            names: (0..count).map(|_| seeds.name()).collect(),
            items: (0..count).map(|_| seeds.take(16)).collect(),
        }
    }

    fn encode(&self, file_magic: &[u8; 4], block_magic: &[u8; 4]) -> Vec<u8> {
        let first = 8 + dictionary_len(self.items.len(), 4);
        let mut body = offset_dictionary(&self.names, first, &self.items);
        body.extend(self.items.concat());
        container(file_magic, &[sized_block(block_magic, &body)])
    }

    fn check(&self, index: usize, name: &[u8], frame_count: u16, raw: &[u8]) {
        assert_eq!(name, self.names[index]);
        assert_eq!(frame_count.to_le_bytes(), self.items[index][4..6]);
        assert!(raw.starts_with(&self.items[index]));
    }
}

pub fn fuzz(damage: Damage<'_>, mut seeds: Seeds<'_>) {
    let built = Animations::build(&mut seeds);

    let joints = built.encode(&BCA0_MAGIC, &JNT0_MAGIC);
    let parsed = Nsbca::parse(&joints);
    let entries = parsed.as_ref().map_or(&[][..], Nsbca::animations);
    assert_eq!(entries.len(), built.items.len());
    for (index, entry) in entries.iter().enumerate() {
        built.check(index, entry.name.as_bytes(), entry.frame_count, entry.raw);
        assert_eq!(entry.node_count.to_le_bytes(), built.items[index][6..8]);
    }
    let _ = Nsbca::parse(&damage.apply(joints));

    let matrices = built.encode(&BTA0_MAGIC, &SRT0_MAGIC);
    let parsed = Nsbta::parse(&matrices);
    let entries = parsed.as_ref().map_or(&[][..], Nsbta::animations);
    assert_eq!(entries.len(), built.items.len());
    for (index, entry) in entries.iter().enumerate() {
        built.check(index, entry.name.as_bytes(), entry.frame_count, entry.raw);
    }
    let _ = Nsbta::parse(&damage.apply(matrices));

    let materials = built.encode(&BMA0_MAGIC, &MAT0_MAGIC);
    let parsed = Nsbma::parse(&materials);
    let entries = parsed.as_ref().map_or(&[][..], Nsbma::animations);
    assert_eq!(entries.len(), built.items.len());
    for (index, entry) in entries.iter().enumerate() {
        built.check(index, entry.name.as_bytes(), entry.frame_count, entry.raw);
    }
    let _ = Nsbma::parse(&damage.apply(materials));
}
