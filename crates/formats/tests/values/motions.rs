use playdqmj1_formats::g3d::nsbca::Nsbca;

use crate::Fault;
use crate::blocks::{dictionary, dictionary_len, nitro_file, word};

#[test]
fn joint_animations_read_their_frames_nodes_and_flags() -> Result<(), Fault> {
    let first = 8 + dictionary_len(2);
    let mut block = b"JNT0".to_vec();
    block.extend(word(first + 32)?);
    block.extend(dictionary(&[("wait", first), ("walk", first + 16)])?);
    for (frames, nodes, flags) in [(31u16, 5u16, 3u32), (12, 9, 0)] {
        block.extend(b"J\0AC");
        block.extend(frames.to_le_bytes());
        block.extend(nodes.to_le_bytes());
        block.extend(flags.to_le_bytes());
        block.extend([0; 4]);
    }
    let file = nitro_file(*b"BCA0", &block)?;
    let animations = Nsbca::parse(&file)?;
    let read: Vec<_> = animations
        .animations()
        .iter()
        .map(|found| {
            (
                found.name.to_string(),
                found.frame_count,
                found.node_count,
                found.flags,
            )
        })
        .collect();
    assert_eq!(
        read,
        [("wait".to_owned(), 31, 5, 3), ("walk".to_owned(), 12, 9, 0)]
    );
    Ok(())
}
