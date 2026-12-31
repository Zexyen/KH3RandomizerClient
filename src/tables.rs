//! Reads and changes the game's data tables. They're normal UE4 packages, a .uasset with names and offsets and a .uexp with the values.

use crate::assets;
use anyhow::{Context, Result, anyhow, bail};
use std::{collections::HashMap, sync::LazyLock};

/// The hash the engine keeps next to every name.
static NAME_HASHES: LazyLock<HashMap<String, u32>> = LazyLock::new(|| assets::json("uAssetIds"));

pub fn i32_at(b: &[u8], at: usize) -> Result<i32> {
    let v = b.get(at..at + 4).context("table ends too early")?;
    Ok(i32::from_le_bytes(v.try_into().unwrap()))
}

pub fn put(b: &mut [u8], at: usize, v: &[u8]) {
    b[at..at + v.len()].copy_from_slice(v);
}

pub fn add_i32(b: &mut [u8], at: usize, by: i32) -> Result<()> {
    let v = i32_at(b, at)? + by;
    put(b, at, &v.to_le_bytes());
    Ok(())
}

pub fn add_i64(b: &mut [u8], at: usize, by: i64) {
    let v = i64::from_le_bytes(b[at..at + 8].try_into().unwrap()) + by;
    put(b, at, &v.to_le_bytes());
}

/// Offsets of the header fields that matter, from the start of the file.
pub struct Header {
    pub name_count: usize,
    pub export_count: usize,
    pub export_offset: usize,
    import_offset: usize,
    depends_offset: usize,
    generation_names: usize,
    registry_offset: usize,
    /// Size of both files together, without the 4 byte tag at the end.
    pub total_size: usize,
    preload_offset: usize,
}

pub const EXPORT_SIZE: usize = 104;
pub const SERIAL_SIZE: usize = 28;
pub const SERIAL_OFFSET: usize = 36;

impl Header {
    pub fn new(b: &[u8]) -> Result<Self> {
        // the folder name is the only part with a variable length
        let base = 32 + i32_at(b, 28)? as usize;
        Ok(Self {
            name_count: base + 4,
            export_count: base + 20,
            export_offset: base + 24,
            import_offset: base + 32,
            depends_offset: base + 36,
            generation_names: base + 80,
            registry_offset: base + 128,
            total_size: base + 132,
            preload_offset: base + 152,
        })
    }
}

struct Prop {
    name: String,
    /// Offset of the value.
    at: usize,
    size: usize,
}

pub struct Table {
    asset: Vec<u8>,
    exp: Vec<u8>,
    header: Header,
    names: Vec<String>,
    names_end: usize,
    rows: HashMap<String, Vec<Prop>>,
}

impl Table {
    pub fn load(path: &str) -> Result<Self> {
        Self::parse(path).with_context(|| format!("couldn't read {path}"))
    }

    fn parse(path: &str) -> Result<Self> {
        let asset = assets::read(&format!("{path}.uasset"))?.to_vec();
        let exp = assets::read(&format!("{path}.uexp"))?.to_vec();
        let header = Header::new(&asset)?;
        let mut at = i32_at(&asset, header.name_count + 4)? as usize;
        let mut names = Vec::new();
        for _ in 0..i32_at(&asset, header.name_count)? {
            let len = i32_at(&asset, at)? as usize;
            let name = asset.get(at + 4..at + 4 + len).context("bad name")?;
            names.push(String::from_utf8(name.to_vec())?);
            at += len + 8;
        }
        let mut t = Self { asset, exp, header, names, names_end: at, rows: HashMap::new() };

        let (props, end) = t.props(0)?;
        if let Some(sora) = props.iter().find(|p| p.name == "m_PlayerSora") {
            t.rows.insert("m_PlayerSora".into(), t.props(sora.at)?.0);
        } else if end + 8 >= t.exp.len() {
            t.rows.insert(path.rsplit('/').next().unwrap().into(), props);
        } else {
            let mut at = end + 8;
            for _ in 0..i32_at(&t.exp, end + 4)? {
                let mut name = t.name(at)?;
                if let n @ 1.. = i32_at(&t.exp, at + 4)? {
                    name += &format!("_{}", n - 1);
                }
                let (props, end) = t.props(at + 8)?;
                t.rows.entry(name).or_insert(props);
                at = end;
            }
        }
        Ok(t)
    }

    fn name(&self, at: usize) -> Result<String> {
        let i = i32_at(&self.exp, at)? as usize;
        Ok(self.names.get(i).context("bad name index")?.trim_end_matches('\0').to_string())
    }

    /// Reads properties until the "None" that ends them, and returns where that was.
    fn props(&self, mut at: usize) -> Result<(Vec<Prop>, usize)> {
        let mut out = Vec::new();
        loop {
            let name = self.name(at)?;
            if name == "None" {
                return Ok((out, at + 8));
            }
            let size = i32_at(&self.exp, at + 16)? as usize;
            // name, type, size and index, then whatever this type adds, then a flag
            let (extra, is_bool) = match self.name(at + 8)?.as_str() {
                "StructProperty" => (24, false),
                "EnumProperty" | "ByteProperty" | "ArrayProperty" => (8, false),
                "BoolProperty" => (1, true),
                _ => (0, false),
            };
            let value = at + 24 + extra + 1;
            out.push(Prop { name, at: if is_bool { at + 24 } else { value }, size });
            at = value + size;
        }
    }

    /// Index of a name, adding it if the table doesn't have it yet.
    pub fn name_index(&mut self, name: &str) -> Result<i32> {
        if let Some(i) = self.names.iter().position(|n| n == name) {
            return Ok(i as i32);
        }
        let hash = NAME_HASHES.get(name).ok_or_else(|| anyhow!("unknown game id {name:?}"))?;
        let len = name.len() as i32;
        let entry = [&len.to_le_bytes(), name.as_bytes(), &hash.to_le_bytes()].concat();
        let by = entry.len() as i32;
        let export = i32_at(&self.asset, self.header.export_offset)? as usize;
        add_i64(&mut self.asset, export + SERIAL_OFFSET, by as i64);
        let h = &self.header;
        for field in [24, h.export_offset, h.import_offset, h.depends_offset, h.registry_offset, h.total_size, h.preload_offset] {
            add_i32(&mut self.asset, field, by)?;
        }
        add_i32(&mut self.asset, h.name_count, 1)?;
        let count = i32_at(&self.asset, h.name_count)?;
        put(&mut self.asset, h.generation_names, &count.to_le_bytes());
        self.asset.splice(self.names_end..self.names_end, entry);
        self.names_end += by as usize;
        self.names.push(name.into());
        Ok(count - 1)
    }

    fn prop(&self, row: &str, prop: &str) -> Result<&Prop> {
        let props = self.rows.get(row).with_context(|| format!("no row {row}"))?;
        // blueprint tables add an id to their property names
        let matches = |p: &&Prop| p.name.strip_prefix(prop).is_some_and(|rest| rest.is_empty() || rest.starts_with('_'));
        props.iter().find(matches).with_context(|| format!("no {prop} in {row}"))
    }

    pub fn has_row(&self, row: &str) -> bool {
        self.rows.contains_key(row)
    }

    pub fn rows(&self) -> Vec<String> {
        self.rows.keys().cloned().collect()
    }

    pub fn set_name(&mut self, row: &str, prop: &str, value: &str) -> Result<()> {
        let index = self.name_index(value)? as i64;
        let at = self.prop(row, prop)?.at;
        put(&mut self.exp, at, &index.to_le_bytes());
        Ok(())
    }

    pub fn set_name_in_list(&mut self, row: &str, prop: &str, i: usize, value: &str) -> Result<()> {
        let index = self.name_index(value)? as i64;
        let at = self.prop(row, prop)?.at;
        if i as i32 >= i32_at(&self.exp, at)? {
            bail!("{prop} in {row} has no slot {i}");
        }
        put(&mut self.exp, at + 4 + i * 8, &index.to_le_bytes());
        Ok(())
    }

    pub fn set_i32(&mut self, row: &str, prop: &str, value: i32) -> Result<()> {
        let at = self.prop(row, prop)?.at;
        put(&mut self.exp, at, &value.to_le_bytes());
        Ok(())
    }

    pub fn set_bool(&mut self, row: &str, prop: &str, value: bool) -> Result<()> {
        let at = self.prop(row, prop)?.at;
        self.exp[at] = value as u8;
        Ok(())
    }

    pub fn multiply(&mut self, row: &str, prop: &str, by: f32) -> Result<()> {
        let at = self.prop(row, prop)?.at;
        let v = f32::from_bits(i32_at(&self.exp, at)? as u32) * by;
        put(&mut self.exp, at, &v.to_le_bytes());
        Ok(())
    }

    /// Changes several texts at once, as each one moves everything after it.
    pub fn set_texts(&mut self, prop: &str, texts: &[(String, String)]) -> Result<()> {
        let mut edits = Vec::new();
        for (row, text) in texts {
            let p = self.prop(row, prop)?;
            // the game's text here is one byte per character
            let bytes: Vec<u8> = text.chars().map(|c| if c.is_ascii() { c as u8 } else { b'?' }).chain([0]).collect();
            edits.push((p.at, p.size, bytes));
        }
        edits.sort_by_key(|e| std::cmp::Reverse(e.0));
        for (at, size, bytes) in edits {
            let value = [&(bytes.len() as i32).to_le_bytes()[..], &bytes].concat();
            // The size before the text isn't updated. The mod has always shipped like this and it loads fine.
            self.exp.splice(at..at + size, value);
        }
        self.rows.clear();
        Ok(())
    }

    /// Replaces a list of structs, using the first one as the template for the rest.
    pub fn set_conditions(&mut self, row: &str, prop: &str, conditions: &indexmap::IndexMap<String, i32>) -> Result<()> {
        let (at, size) = self.prop(row, prop).map(|p| (p.at, p.size))?;
        let (item, _) = self.props(at + 4 + 49)?;
        let [name, amount] = &item[..] else { bail!("unexpected clear condition format") };
        let start = at + 4 + 49;
        let before = self.exp[start..name.at].to_vec();
        let between = self.exp[name.at + name.size..amount.at].to_vec();
        let none = self.exp[amount.at + 4..amount.at + 12].to_vec();
        let mut items = Vec::new();
        for (id, count) in conditions {
            items.extend(&before);
            items.extend((id.len() as i32).to_le_bytes());
            items.extend(id.as_bytes());
            items.extend(&between);
            items.extend(count.to_le_bytes());
            items.extend(&none);
        }
        let len = items.len() as i64;
        self.exp.splice(start..at + size, items);
        put(&mut self.exp, at, &(conditions.len() as i32).to_le_bytes());
        put(&mut self.exp, at + 20, &len.to_le_bytes());
        // 4 less than the real size, that's what the mod has always shipped with
        put(&mut self.exp, at - 17, &(len + 49).to_le_bytes());
        self.rows.clear();
        Ok(())
    }

    /// The finished .uasset and .uexp.
    pub fn finish(mut self) -> Result<(Vec<u8>, Vec<u8>)> {
        let export = i32_at(&self.asset, self.header.export_offset)? as usize;
        let size = self.exp.len() as i64 - 4;
        put(&mut self.asset, export + SERIAL_SIZE, &size.to_le_bytes());
        let total = size as i32 + i32_at(&self.asset, export + SERIAL_OFFSET)?;
        put(&mut self.asset, self.header.total_size, &total.to_le_bytes());
        Ok((self.asset, self.exp))
    }
}
