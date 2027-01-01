use super::model::*;
use game_network::HOST_ID;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    version: u8,
    pack: Bag,
    chest: Bag,
    logs: u8,
}

pub fn load(path: &Path, defs: &Catalog) -> Result<Camp, String> {
    let raw = match fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Camp::default()),
        Err(e) => return Err(e.to_string()),
    };
    let save: Save = ron::from_str(&raw).map_err(|e| e.to_string())?;
    let camp = Camp {
        logs: save.logs,
        chest: save.chest,
        members: BTreeMap::from([(
            HOST_ID,
            Member {
                pack: save.pack,
                ..Default::default()
            },
        )]),
    };
    if save.version != 1 || !camp.valid(defs) {
        return Err("Unsupported or invalid gear save".into());
    }
    Ok(camp)
}

pub fn save(path: &Path, camp: &Camp) -> Result<(), String> {
    let data = Save {
        version: 1,
        pack: camp.members[&HOST_ID].pack.clone(),
        chest: camp.chest.clone(),
        logs: camp.logs,
    };
    let text = ron::to_string(&data).map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let temp = path.with_extension("ron.tmp");
    fs::write(&temp, text)
        .and_then(|_| fs::rename(&temp, path))
        .map_err(|e| e.to_string())
}

// 12 stacks per bag, eight members. At maximum occupancy the state fits in 548 bytes.
pub fn encode(c: &Camp) -> Vec<u8> {
    fn bag(out: &mut Vec<u8>, b: &Bag) {
        out.push(b.0.len() as u8);
        for (id, n) in &b.0 {
            out.extend(id.to_le_bytes());
            out.extend(n.to_le_bytes());
        }
    }
    let mut out = vec![1, c.logs, c.members.len() as u8];
    bag(&mut out, &c.chest);
    for (id, m) in &c.members {
        out.extend(id.to_le_bytes());
        out.extend(m.ack.to_le_bytes());
        out.push(u8::from(m.success));
        bag(&mut out, &m.pack);
    }
    out
}
pub fn decode(mut bytes: &[u8], defs: &Catalog) -> Option<Camp> {
    fn take<const N: usize>(r: &mut &[u8]) -> Option<[u8; N]> {
        let (prefix, tail) = r.split_at_checked(N)?;
        *r = tail;
        prefix.try_into().ok()
    }
    fn bag(r: &mut &[u8]) -> Option<Bag> {
        let mut b = Bag::default();
        for _ in 0..take::<1>(r)?[0] {
            let id = u16::from_le_bytes(take(r)?);
            if b.0.insert(id, u16::from_le_bytes(take(r)?)).is_some() {
                return None;
            }
        }
        Some(b)
    }
    let [1, logs, count] = take(&mut bytes)? else {
        return None;
    };
    let chest = bag(&mut bytes)?;
    let mut members = BTreeMap::new();
    for _ in 0..count {
        let id = u64::from_le_bytes(take(&mut bytes)?);
        let ack = u32::from_le_bytes(take(&mut bytes)?);
        let success = match take::<1>(&mut bytes)?[0] {
            1 => true,
            0 => false,
            _ => return None,
        };
        let pack = bag(&mut bytes)?;
        if id == 0 || members.insert(id, Member { ack, success, pack }).is_some() {
            return None;
        }
    }
    let c = Camp {
        logs,
        chest,
        members,
    };
    (bytes.is_empty() && c.valid(defs)).then_some(c)
}
