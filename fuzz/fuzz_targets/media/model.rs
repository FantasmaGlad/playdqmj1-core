use super::container::{
    Damage, Seeds, container, dictionary, dictionary_len, len_u16, len_u32, offset_dictionary, put,
    sized_block,
};
use super::texture;
use playdqmj1_core::formats::g3d::model::{
    INVERSE_BIND_LEN, MATERIAL_MIN_LEN, MaterialBinding, ModelInfo, NODE_DICT_OFFSET,
};
use playdqmj1_core::formats::g3d::nsbmd::{BMD0_MAGIC, MDL0_MAGIC, Nsbmd};

struct Model {
    node_names: Vec<Vec<u8>>,
    nodes: Vec<Vec<u8>>,
    material_names: Vec<Vec<u8>>,
    bindings: [Vec<u8>; 2],
    polygon_names: Vec<Vec<u8>>,
    display_lists: Vec<Vec<u8>>,
    render_commands: Vec<u8>,
    inverse_binds: Vec<u8>,
    scale: [u8; 4],
}

fn node_record(seeds: &mut Seeds<'_>) -> Vec<u8> {
    let [low, high] = [seeds.byte(), seeds.byte()];
    let mut record = seeds.take(48);
    put(&mut record, 0, &[low & 0x0F | ((low >> 4) % 9) << 4, high]);
    record
}

fn display_list(seeds: &mut Seeds<'_>) -> Vec<u8> {
    let vertex = [0x23, 0x24, 0x25, 0x28][usize::from(seeds.byte() & 3)];
    let params = if vertex == 0x23 { 16 } else { 12 };
    [&[0x40, 0x20, vertex, 0x41][..], &seeds.take(params)].concat()
}

impl Model {
    fn build(seeds: &mut Seeds<'_>) -> Self {
        let [nodes, materials, polygons] = [(); 3].map(|()| seeds.count(3));
        let mut render_commands = vec![0x02, 0, 1, 0x09, 0, 1];
        render_commands.extend(seeds.take(3));
        for index in 0..polygons.to_le_bytes()[0] {
            let material = index % materials.to_le_bytes()[0];
            render_commands.extend([0x04, material, 0x05, index]);
        }
        render_commands.push(0x01);
        let bound = seeds.byte();
        let every_material = (0..materials.to_le_bytes()[0]).collect();
        Self {
            node_names: (0..nodes).map(|_| seeds.name()).collect(),
            nodes: (0..nodes).map(|_| node_record(seeds)).collect(),
            material_names: (0..materials).map(|_| seeds.name()).collect(),
            bindings: [every_material, vec![bound % materials.to_le_bytes()[0]]],
            polygon_names: (0..polygons).map(|_| seeds.name()).collect(),
            display_lists: (0..polygons).map(|_| display_list(seeds)).collect(),
            render_commands,
            inverse_binds: seeds.take(usize::from(bound >> 7) * nodes * INVERSE_BIND_LEN),
            scale: [seeds.byte(), seeds.byte(), seeds.byte(), seeds.byte()],
        }
    }

    fn material_section(&self) -> Vec<u8> {
        let count = self.material_names.len();
        let texture_dict = 4 + dictionary_len(count, 4);
        let palette_dict = texture_dict + dictionary_len(1, 4);
        let lists = palette_dict + dictionary_len(1, 4);
        let records_start = lists + self.bindings.iter().map(Vec::len).sum::<usize>();
        let records = vec![material_record(); count];
        let mut out = [len_u16(texture_dict), len_u16(palette_dict)].concat();
        out.extend(offset_dictionary(
            &self.material_names,
            records_start,
            &records,
        ));
        let mut list_start = lists;
        for (name, list) in self.material_names.iter().cycle().zip(&self.bindings) {
            let [low, high] = len_u16(list_start);
            let record = vec![low, high, list.len().to_le_bytes()[0], 0];
            out.extend(dictionary(core::slice::from_ref(name), &[record]));
            list_start += list.len();
        }
        out.extend(self.bindings.concat());
        out.extend(records.concat());
        out
    }

    fn polygon_section(&self) -> Vec<u8> {
        let count = self.display_lists.len();
        let headers_start = dictionary_len(count, 4);
        let mut list_start = headers_start + count * 16;
        let mut headers = Vec::new();
        for (index, list) in self.display_lists.iter().enumerate() {
            let mut header = vec![0; 16];
            put(
                &mut header,
                8,
                &len_u32(list_start - headers_start - index * 16),
            );
            put(&mut header, 12, &len_u32(list.len()));
            headers.push(header);
            list_start += list.len();
        }
        let mut out = offset_dictionary(&self.polygon_names, headers_start, &headers);
        out.extend(headers.concat());
        out.extend(self.display_lists.concat());
        out
    }

    fn encode(&self) -> Vec<u8> {
        let first_node = dictionary_len(self.nodes.len(), 4);
        let mut out = vec![0; NODE_DICT_OFFSET];
        out.extend(offset_dictionary(&self.node_names, first_node, &self.nodes));
        out.extend(self.nodes.concat());
        for (pointer, section) in [
            (0x04, self.render_commands.clone()),
            (0x08, self.material_section()),
            (0x0C, self.polygon_section()),
            (0x10, self.inverse_binds.clone()),
        ] {
            let start = out.len();
            put(&mut out, pointer, &len_u32(start));
            out.extend(section);
        }
        let size = out.len();
        put(&mut out, 0, &len_u32(size));
        out[0x17] = self.nodes.len().to_le_bytes()[0];
        out[0x18] = self.material_names.len().to_le_bytes()[0];
        out[0x19] = self.display_lists.len().to_le_bytes()[0];
        put(&mut out, 0x1C, &self.scale);
        out
    }

    fn check(&self, info: &ModelInfo<'_>) {
        assert_eq!(usize::from(info.node_count), self.nodes.len());
        assert_eq!(info.pos_scale(), Ok(i32::from_le_bytes(self.scale)));
        let nodes = info.nodes().unwrap_or_default();
        let names: Vec<_> = nodes.iter().map(|node| node.name.as_bytes()).collect();
        assert_eq!(names, self.node_names);
        let set = info.materials().unwrap_or_else(|err| {
            panic!("complete materials were refused: {err}");
        });
        let names: Vec<_> = set.materials.iter().map(|m| m.name.as_bytes()).collect();
        assert_eq!(names, self.material_names);
        for (parsed, written) in [&set.textures, &set.palettes].iter().zip(&self.bindings) {
            let lists: Vec<_> = parsed
                .iter()
                .map(|b: &MaterialBinding<'_>| b.materials)
                .collect();
            assert_eq!(lists, [written]);
        }
        let polygons = info.polygons().unwrap_or_default();
        let lists: Vec<_> = polygons.iter().map(|p| p.display_list).collect();
        assert_eq!(lists, self.display_lists);
        for polygon in &polygons {
            assert_eq!(polygon.commands().filter(Result::is_ok).count(), 4);
        }
        let commands = info
            .render_commands()
            .map(|stream| stream.filter(Result::is_ok).count());
        assert_eq!(commands, Ok(3 + 2 * polygons.len()));
        let binds = info
            .inverse_binds()
            .map(|binds| binds.len() * INVERSE_BIND_LEN);
        assert_eq!(binds, Ok(self.inverse_binds.len()));
    }
}

fn material_record() -> Vec<u8> {
    let mut record = vec![0; MATERIAL_MIN_LEN];
    put(&mut record, 2, &len_u16(MATERIAL_MIN_LEN));
    record
}

fn exercise(model: &Nsbmd<'_>) {
    for info in model.models() {
        let _ = info.pos_scale();
        let _ = info.materials();
        let _ = info.nodes();
        let _ = info.inverse_binds();
        if let Ok(stream) = info.render_commands() {
            for command in stream.flatten() {
                command.blend_terms().for_each(drop);
            }
        }
        for polygon in info.polygons().into_iter().flatten() {
            polygon.commands().for_each(drop);
        }
    }
    if let Some(tex0) = model.textures() {
        texture::exercise(tex0);
    }
}

pub fn fuzz(damage: Damage<'_>, mut seeds: Seeds<'_>) {
    let built = Model::build(&mut seeds);
    let names = [seeds.name()];
    let mut body = offset_dictionary(&names, 8 + dictionary_len(1, 4), &[Vec::new()]);
    body.extend(built.encode());
    let blocks = [
        sized_block(&MDL0_MAGIC, &body),
        texture::build_tex0(&mut seeds),
    ];
    let bytes = container(&BMD0_MAGIC, &blocks);
    match Nsbmd::parse(&bytes) {
        Ok(parsed) => {
            let [info] = parsed.models() else {
                panic!("one model was written");
            };
            assert_eq!(info.name.as_bytes(), names[0]);
            built.check(info);
            assert!(parsed.textures().is_some());
        }
        Err(err) => panic!("a complete model file was refused: {err}"),
    }
    if let Ok(parsed) = Nsbmd::parse(&damage.apply(bytes)) {
        exercise(&parsed);
    }
}
