//! The objects a level is built with (`Items/_merged.lsf`): each item's story name and GUID.
//!
//! The file is Larian's LSF: a table of names, then nodes (each with a name and a parent), attributes (each with a
//! name, a type, a length and the node it belongs to) and the attributes' values, one after another. Every object is a
//! `GameObjects` node; its `Name` is what the story calls it (`S_TUT_Start_Door_001`, `TOOL_Ladder_...`) and its
//! `MapKey` its GUID. Where an object is, and whether a door is open, is asked of the running game: the file knows
//! only how the level starts out.

use super::pak::{u16_at, u32_at, unlz4};

/// The header's size: the magic, the version, the engine's version, ten sizes, the packing and the layout.
const HEADER: usize = 64;
/// The layout in which nodes and attributes carry links to their siblings (16 bytes each instead of 12).
const LINKED: u32 = 1;

/// An object of a level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Object {
    /// its story name
    pub name: String,
    /// its GUID
    pub guid: String,
}

impl Object {
    /// The name the story's built-ins take: the story name and the GUID.
    pub fn id(&self) -> String {
        format!("{}_{}", self.name, self.guid)
    }
}

/// A section of the file: `size` bytes unpacked, stored as they are or as an LZ4 block of `packed` bytes.
fn section(bytes: &[u8], at: &mut usize, size: usize, packed: usize) -> Result<Vec<u8>, String> {
    let stored = if packed == 0 { size } else { packed };
    let raw = bytes.get(*at..*at + stored).ok_or("the file ends inside a section")?;
    *at += stored;
    if packed == 0 {
        Ok(raw.to_vec())
    } else {
        unlz4(raw, size)
    }
}

/// The names of the file's table: a list of chains of strings; a name is found by its chain and its place in it.
fn names(table: &[u8]) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    let mut at = 4;
    for _ in 0..u32_at(table, 0) {
        let mut chain = Vec::new();
        let count = u16_at(table, at);
        at += 2;
        for _ in 0..count {
            let len = usize::from(u16_at(table, at));
            at += 2;
            chain.push(String::from_utf8_lossy(table.get(at..at + len).unwrap_or_default()).into_owned());
            at += len;
        }
        out.push(chain);
    }
    out
}

/// A string value: its bytes up to the NUL that ends it.
fn text(value: &[u8]) -> String {
    let end = value.iter().position(|&b| b == 0).unwrap_or(value.len());
    String::from_utf8_lossy(&value[..end]).into_owned()
}

/// A node of an LSF file: its kind, the node it lies in, and those of its attributes that were asked for.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Raw {
    /// what the node is (`GameObjects`, `Transform`, `Points`)
    pub kind: String,
    /// the node it lies in (its place among the file's nodes; negative for a root)
    pub parent: i32,
    /// its attributes, each a name and the value's bytes
    pub values: Vec<(String, Vec<u8>)>,
}

impl Raw {
    /// The bytes of the attribute `key`, when the node has it.
    pub fn value(&self, key: &str) -> Option<&[u8]> {
        self.values.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_slice())
    }

    /// The attribute `key` as text.
    pub fn text(&self, key: &str) -> Option<String> {
        self.value(key).map(text)
    }

    /// The attribute `key` as numbers (each four bytes: a height, a position's three, a point's two).
    pub fn numbers(&self, key: &str) -> Vec<f32> {
        self.value(key).map(|v| v.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect()).unwrap_or_default()
    }
}

/// The nodes of an `_merged.lsf` file, in the file's order, each with those of its attributes named in `wanted`.
pub(super) fn nodes(bytes: &[u8], wanted: &[&str]) -> Result<Vec<Raw>, String> {
    if bytes.get(..4) != Some(b"LSOF") || u32_at(bytes, 4) < 6 {
        return Err("not an LSF file of version 6 or later".into());
    }
    let size = |i: usize| u32_at(bytes, 16 + 4 * i) as usize;
    let layout = u32_at(bytes, 60);
    let mut at = HEADER;
    let table = names(&section(bytes, &mut at, size(0), size(1))?);
    section(bytes, &mut at, size(2), size(3))?;
    let nodes = section(bytes, &mut at, size(4), size(5))?;
    let attributes = section(bytes, &mut at, size(6), size(7))?;
    let values = section(bytes, &mut at, size(8), size(9))?;
    let name = |index: u32| table.get((index >> 16) as usize).and_then(|chain| chain.get((index & 0xffff) as usize)).map_or("", String::as_str);
    // Each attribute: its name, its node and where its value lies. (A node names its parent after its own name in
    // the linked layout, after its first attribute in the other.)
    let (node_size, attribute_size, parent_at) = if layout == LINKED { (16, 16, 4) } else { (12, 12, 8) };
    let mut found: Vec<Raw> = nodes.chunks_exact(node_size).map(|n| Raw { kind: name(u32_at(n, 0)).to_string(), parent: u32_at(n, parent_at) as i32, values: Vec::new() }).collect();
    let note = |found: &mut Vec<Raw>, node: usize, key: &str, value: &[u8]| {
        if let Some(slot) = found.get_mut(node) {
            if wanted.contains(&key) {
                slot.values.push((key.to_string(), value.to_vec()));
            }
        }
    };
    if layout == LINKED {
        // A node names its first attribute; each attribute names the next and where its value starts.
        for (n, node) in nodes.chunks_exact(node_size).enumerate() {
            let mut next = u32_at(node, 12) as i32;
            let mut guard = 0;
            while next >= 0 && guard < 4096 {
                let Some(a) = attributes.get(next as usize * attribute_size..(next as usize + 1) * attribute_size) else { break };
                let (length, start) = ((u32_at(a, 4) >> 6) as usize, u32_at(a, 12) as usize);
                note(&mut found, n, name(u32_at(a, 0)), values.get(start..start + length).unwrap_or_default());
                next = u32_at(a, 8) as i32;
                guard += 1;
            }
        }
    } else {
        // Each attribute names its node; the values follow one another in the attributes' order.
        let mut start = 0;
        for a in attributes.chunks_exact(attribute_size) {
            let length = (u32_at(a, 4) >> 6) as usize;
            let node = u32_at(a, 8) as i32;
            if node >= 0 {
                note(&mut found, node as usize, name(u32_at(a, 0)), values.get(start..start + length).unwrap_or_default());
            }
            start += length;
        }
    }
    Ok(found)
}

/// The objects of an `_merged.lsf` file.
pub fn parse(bytes: &[u8]) -> Result<Vec<Object>, String> {
    Ok(nodes(bytes, &["Name", "MapKey"])?
        .iter()
        .filter(|n| n.kind == "GameObjects")
        .filter_map(|n| Some(Object { name: n.text("Name")?, guid: n.text("MapKey").filter(|g| g.len() == 36)? }))
        .collect())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// An LSF file (the layout without sibling links) with one `GameObjects` node for each (name, GUID), under a root.
    pub(crate) fn file(objects: &[(&str, &str)]) -> Vec<u8> {
        // The names' table: one chain holding every name used.
        let words = ["Templates", "GameObjects", "Name", "MapKey", "Flag"];
        let mut table = 1u32.to_le_bytes().to_vec();
        table.extend((words.len() as u16).to_le_bytes());
        for w in words {
            table.extend((w.len() as u16).to_le_bytes());
            table.extend(w.as_bytes());
        }
        let (mut nodes, mut attributes, mut values) = (Vec::new(), Vec::new(), Vec::new());
        let mut node = |name: u32, parent: i32| {
            nodes.extend(name.to_le_bytes());
            nodes.extend((-1i32).to_le_bytes());
            nodes.extend(parent.to_le_bytes());
        };
        node(0, -1);
        for (i, (name, guid)) in objects.iter().enumerate() {
            node(1, 0);
            for (key, kind, value) in [(4u32, 19u32, vec![1u8]), (2, 23, [name.as_bytes(), &[0]].concat()), (3, 22, [guid.as_bytes(), &[0]].concat())] {
                attributes.extend(key.to_le_bytes());
                attributes.extend((kind | (value.len() as u32) << 6).to_le_bytes());
                attributes.extend((i as i32 + 1).to_le_bytes());
                values.extend(value);
            }
        }
        let mut out = b"LSOF".to_vec();
        out.extend(7u32.to_le_bytes());
        out.extend(0u64.to_le_bytes());
        for section in [&table, &Vec::new(), &nodes, &attributes, &values] {
            out.extend((section.len() as u32).to_le_bytes());
            out.extend(0u32.to_le_bytes());
        }
        out.extend(0u32.to_le_bytes());
        out.extend(2u32.to_le_bytes());
        for section in [&table, &nodes, &attributes, &values] {
            out.extend(section.iter());
        }
        out
    }

    #[test]
    fn a_level_s_objects_are_read_with_their_names_and_guids() {
        let door = ("S_TUT_Start_Door_001", "691bc533-4696-4df1-aaca-55fe647b8678");
        let ladder = ("TOOL_Ladder_MF_Membrane_3H_A_002", "a8e40469-0efa-4077-b125-47058511202e");
        let objects = parse(&file(&[door, ladder])).unwrap();
        assert_eq!(objects.len(), 2);
        assert_eq!(objects[0], Object { name: door.0.into(), guid: door.1.into() });
        assert_eq!(objects[1].id(), "TOOL_Ladder_MF_Membrane_3H_A_002_a8e40469-0efa-4077-b125-47058511202e");
        assert!(parse(b"LSOFxxxx").is_err());
        assert!(parse(&[]).is_err());
    }
}
