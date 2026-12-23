//! One Pokémon, as the games store and trade it. Its data is never changed: only read, packed and unpacked.
use crate::contents::{readable, readable_wide};
use crate::game::Generation;
use serde::Serialize;
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::sync::OnceLock;

/// What a Pokémon in a PC box takes up; one in the party has its level and stats after that.
const BOXED: usize = 136;
/// What a trade carries, in both generations. Gen 5 leaves the last 16 bytes unused.
pub const TRADED: usize = 236;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mon {
    pub generation: Generation,
    /// Unscrambled, blocks in order, party data included.
    data: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Gender {
    Male,
    Female,
    None,
}

/// What the app shows about a Pokémon.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MonView {
    pub generation: Generation,
    pub species: u16,
    pub form: u8,
    pub nickname: Option<String>,
    pub level: u8,
    pub gender: Gender,
    pub shiny: bool,
    pub egg: bool,
    pub item: Option<u16>,
    pub moves: Vec<u16>,
    pub nature: u8,
    pub ability: u8,
    pub trainer: Option<String>,
    pub trainer_id: u16,
    pub evolution: Evolution,
}

/// What happens to it in a trade.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Evolution {
    No,
    Ready { into: u16 },
    /// It would, if it held this.
    Needs { into: u16, item: u16 },
    /// An Everstone stops it.
    Blocked { into: u16 },
}

pub(crate) fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

pub(crate) fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from(u16_at(b, i)) | u32::from(u16_at(b, i + 2)) << 16
}

/// The game's scrambling: each pair of bytes is mixed with the next number in a fixed sequence. Doing it twice undoes it.
pub(crate) fn scramble(bytes: &[u8], seed: u32) -> Vec<u8> {
    let mut x = seed;
    bytes
        .chunks_exact(2)
        .flat_map(|pair| {
            x = x.wrapping_mul(0x41C6_4E6D).wrapping_add(0x6073);
            (u16_at(pair, 0) ^ (x >> 16) as u16).to_le_bytes()
        })
        .collect()
}

/// Where each of the four 32-byte blocks went, for each of the 24 ways to shuffle them.
pub(crate) fn block_order(personality: u32) -> [usize; 4] {
    let mut left = vec![0, 1, 2, 3];
    let n = (personality >> 13 & 31) as usize % 24;
    // The orders are listed alphabetically: ABCD, ABDC, ACBD...
    let stored = [left.remove(n / 6), left.remove(n % 6 / 2), left.remove(n % 2), left.remove(0)];
    std::array::from_fn(|block| stored.iter().position(|&b| b == block).unwrap())
}

fn checksum(boxed: &[u8]) -> u16 {
    boxed[8..BOXED].chunks_exact(2).fold(0, |sum, c| sum.wrapping_add(u16_at(c, 0)))
}

/// Puts scrambled data in order. `None` when it is damaged.
pub(crate) fn unpack(data: &[u8]) -> Option<Vec<u8>> {
    let personality = u32_at(data, 0);
    let mixed = scramble(&data[8..BOXED], u16_at(data, 6).into());
    let mut out = data[..8].to_vec();
    for at in block_order(personality) {
        out.extend(&mixed[at * 32..(at + 1) * 32]);
    }
    if checksum(&out) != u16_at(data, 6) {
        return None;
    }
    out.extend(scramble(&data[BOXED..], personality));
    Some(out)
}

pub(crate) fn pack(plain: &[u8]) -> Vec<u8> {
    let personality = u32_at(plain, 0);
    let mut mixed = [0; 128];
    for (block, at) in block_order(personality).into_iter().enumerate() {
        mixed[at * 32..(at + 1) * 32].copy_from_slice(&plain[8 + block * 32..8 + (block + 1) * 32]);
    }
    let mut out = plain[..8].to_vec();
    out.extend(scramble(&mixed, u16_at(plain, 6).into()));
    out.extend(scramble(&plain[BOXED..], personality));
    out
}

struct Species {
    growth: usize,
    stats: [u32; 6],
}

struct Table {
    species: HashMap<(u16, u8), Species>,
    /// Points needed for each level, by growth rate.
    experience: Vec<Vec<u32>>,
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = Table { species: HashMap::new(), experience: vec![vec![]] };
        for line in include_str!("species.txt").lines().filter(|l| !l.starts_with('#')) {
            let (name, rest) = line.split_once(' ').unwrap();
            let numbers: Vec<u32> = rest.split(' ').map(|n| n.parse().unwrap()).collect();
            match name.split_once(':') {
                Some((species, form)) => {
                    let stats = numbers[1..].try_into().unwrap();
                    let key = (species.parse().unwrap(), form.parse().unwrap());
                    table.species.insert(key, Species { growth: numbers[0] as usize, stats });
                }
                None => table.experience.push(numbers[1..].to_vec()),
            }
        }
        table
    })
}

/// Forms that look different but fight the same share the plain form's numbers.
fn species(species: u16, form: u8) -> &'static Species {
    let all = &table().species;
    all.get(&(species, form)).unwrap_or_else(|| &all[&(species, 0)])
}

const EVERSTONE: u16 = 229;

/// Species, what it becomes, the item it must hold. From Gen 5 on Karrablast and Shelmet need each other instead.
const BY_TRADE: &[(u16, u16, u16)] = &[
    (64, 65, 0),
    (67, 68, 0),
    (75, 76, 0),
    (93, 94, 0),
    (61, 186, 221),
    (79, 199, 221),
    (95, 208, 233),
    (123, 212, 233),
    (117, 230, 235),
    (137, 233, 252),
    (366, 367, 226),
    (366, 368, 227),
    (112, 464, 321),
    (125, 466, 322),
    (126, 467, 323),
    (233, 474, 324),
    (356, 477, 325),
    (349, 350, 537),
    (525, 526, 0),
    (533, 534, 0),
    (588, 589, 0),
    (616, 617, 0),
];

impl Mon {
    /// From a trade, exactly as the console sent it.
    pub fn from_wire(generation: Generation, data: &[u8]) -> Result<Mon, String> {
        let data = data.get(..TRADED).ok_or("The Pokémon's data is too short.")?;
        let damaged = "The Pokémon's data arrived damaged.";
        // The game itself notes there that a Pokémon is a Bad Egg, or that it isn't scrambled.
        if u16_at(data, 4) != 0 {
            return Err(damaged.into());
        }
        let mut plain = unpack(data).ok_or(damaged)?;
        if generation == Generation::Five {
            plain.truncate(220);
        }
        let mon = Mon { generation, data: plain };
        mon.check()?;
        Ok(mon)
    }

    /// From a `.pk4` or `.pk5` file, whether or not it is scrambled and includes the party data.
    pub fn from_file(generation: Generation, file: &[u8]) -> Result<Mon, String> {
        let party = generation.party_size();
        if ![BOXED, party, TRADED].contains(&file.len()) {
            return Err(format!("This isn't a Pokémon file: it has {} bytes.", file.len()));
        }
        let file = &file[..file.len().min(party)];
        let mut data = match checksum(file) == u16_at(file, 6) {
            true => file.to_vec(),
            false => unpack(file).ok_or("This Pokémon file is damaged.")?,
        };
        data[4..6].fill(0);
        let mut mon = Mon { generation, data };
        mon.check()?;
        let ready = mon.data.len() == party && mon.data[0x8C] == mon.level() && u16_at(&mon.data, 0x90) != 0;
        if !ready {
            mon.add_party_data();
        }
        Ok(mon)
    }

    fn check(&self) -> Result<(), String> {
        match self.species() {
            s if s == 0 || s > self.generation.last_species() => Err("This file doesn't hold a Pokémon these games know.".into()),
            _ => Ok(()),
        }
    }

    /// Level and stats, worked out as the game does when a Pokémon leaves the PC.
    fn add_party_data(&mut self) {
        self.data.truncate(BOXED);
        let level = u32::from(self.level());
        let base = species(self.species(), self.form()).stats;
        let genes = u32_at(&self.data, 0x38);
        let nature = self.nature();
        let (up, down) = (nature / 5, nature % 5);
        let stats: Vec<u16> = (0..6)
            .map(|i| {
                let effort = u32::from(self.data[0x18 + i]);
                let sum = (2 * base[i] + (genes >> (5 * i) & 31) + effort / 4) * level / 100;
                match i as u8 {
                    0 if self.species() == 292 => 1, // Shedinja
                    0 => sum + level + 10,
                    i if up != down && i - 1 == up => (sum + 5) * 110 / 100,
                    i if up != down && i - 1 == down => (sum + 5) * 90 / 100,
                    _ => sum + 5,
                }
            } as u16)
            .collect();
        let mut party = vec![0; self.generation.party_size() - BOXED];
        party[4] = level as u8;
        party[6..8].copy_from_slice(&stats[0].to_le_bytes());
        for (i, stat) in stats.iter().enumerate() {
            party[8 + 2 * i..10 + 2 * i].copy_from_slice(&stat.to_le_bytes());
        }
        self.data.extend(party);
    }

    /// The bytes a trade carries.
    pub fn to_wire(&self) -> Vec<u8> {
        let mut out = pack(&self.data);
        out.resize(TRADED, 0);
        out
    }

    /// The bytes of an ordinary `.pk4` or `.pk5` file, which other Pokémon programs open too.
    pub fn to_file(&self) -> &[u8] {
        &self.data
    }

    pub fn extension(&self) -> &'static str {
        match self.generation {
            Generation::Four => "pk4",
            Generation::Five => "pk5",
        }
    }

    pub fn id(&self) -> String {
        Sha1::digest(&self.data)[..10].iter().map(|b| format!("{b:02x}")).collect()
    }

    /// The same for one Pokémon all its life, whatever it learns or turns into.
    pub fn individual(&self) -> (u32, u32) {
        (u32_at(&self.data, 0), u32_at(&self.data, 0x0C))
    }

    pub fn species(&self) -> u16 {
        u16_at(&self.data, 8)
    }

    pub fn form(&self) -> u8 {
        self.data[0x40] >> 3
    }

    pub fn item(&self) -> u16 {
        u16_at(&self.data, 0x0A)
    }

    pub fn is_egg(&self) -> bool {
        u32_at(&self.data, 0x38) & 1 << 30 != 0
    }

    pub fn experience(&self) -> u32 {
        u32_at(&self.data, 0x10)
    }

    pub fn level(&self) -> u8 {
        let needed = &table().experience[species(self.species(), 0).growth];
        needed.iter().filter(|n| **n <= self.experience()).count().max(1) as u8
    }

    pub fn gender(&self) -> Gender {
        match self.data[0x40] >> 1 & 3 {
            0 => Gender::Male,
            1 => Gender::Female,
            _ => Gender::None,
        }
    }

    pub fn trainer_name(&self) -> &[u8] {
        &self.data[0x68..0x78]
    }

    pub fn trainer_is_female(&self) -> bool {
        self.data[0x84] & 0x80 != 0
    }

    fn nature(&self) -> u8 {
        match self.generation {
            Generation::Four => (u32_at(&self.data, 0) % 25) as u8,
            Generation::Five => self.data[0x41].min(24),
        }
    }

    pub fn evolution(&self) -> Evolution {
        let all: Vec<_> = BY_TRADE
            .iter()
            .filter(|(from, into, item)| {
                *from == self.species() && *into <= self.generation.last_species() && (*item != 537 || self.generation == Generation::Five)
            })
            .collect();
        let Some(first) = all.first() else { return Evolution::No };
        if self.is_egg() {
            return Evolution::No;
        }
        let ready = all.iter().find(|(_, _, item)| *item == 0 || *item == self.item());
        match ready {
            // The games let Kadabra evolve even then.
            _ if self.item() == EVERSTONE && self.species() != 64 => Evolution::Blocked { into: first.1 },
            Some((_, into, _)) => Evolution::Ready { into: *into },
            None => Evolution::Needs { into: first.1, item: first.2 },
        }
    }

    pub fn view(&self) -> MonView {
        let d = &self.data;
        let read = |bytes: &[u8]| match self.generation {
            Generation::Four => readable(bytes),
            Generation::Five => readable_wide(bytes),
        };
        let personality = u32_at(d, 0);
        let mixed = u16_at(d, 0x0C) ^ u16_at(d, 0x0E) ^ (personality >> 16) as u16 ^ personality as u16;
        let some = |n: u16| (n != 0).then_some(n);
        MonView {
            generation: self.generation,
            species: self.species(),
            form: self.form(),
            nickname: read(&d[0x48..0x5E]).filter(|n| !n.is_empty()),
            level: self.level(),
            gender: self.gender(),
            shiny: mixed < 8,
            egg: self.is_egg(),
            item: some(self.item()),
            moves: (0..4).filter_map(|i| some(u16_at(d, 0x28 + 2 * i))).collect(),
            nature: self.nature(),
            ability: d[0x15],
            trainer: read(self.trainer_name()).filter(|n| !n.is_empty()),
            trainer_id: u16_at(d, 0x0C),
            evolution: self.evolution(),
        }
    }

    /// A small Pokémon the app gives in exchange while it holds the player's own. It carries no value on purpose.
    pub fn stand_in(generation: Generation, species_: u16, language: u8, game: u8) -> Mon {
        let (ability, moves): (u8, &[(u16, u8)]) = match species_ {
            399 => (86, &[(33, 35)]),            // Bidoof
            588 => (68, &[(64, 35), (43, 30)]),  // Karrablast
            616 => (93, &[(141, 15), (51, 30)]), // Shelmet
            _ => (50, &[(33, 35)]),              // Rattata, Patrat
        };
        let mut d = vec![0; BOXED];
        let mut put = |at: usize, bytes: &[u8]| d[at..at + bytes.len()].copy_from_slice(bytes);
        // A male, not shiny, of a neutral nature.
        put(0, &0x5E7A_12F6u32.to_le_bytes());
        put(8, &species_.to_le_bytes());
        if matches!(species_, 588 | 616) {
            put(0x0A, &EVERSTONE.to_le_bytes()); // or it would evolve on arrival
        }
        put(0x0C, &STAND_IN_TRAINER.to_le_bytes());
        put(0x10, &table().experience[species(species_, 0).growth][4].to_le_bytes());
        put(0x14, &[70, ability, 0, language]);
        for (i, (number, points)) in moves.iter().enumerate() {
            put(0x28 + 2 * i, &number.to_le_bytes());
            put(0x30 + i, &[*points]);
        }
        put(0x38, &(1u32 << 31 | 0x14A5_294A).to_le_bytes()); // has a nickname; every gene is 10
        put(0x48, &name_bytes(generation, "STAND-IN", 11));
        put(0x5F, &[game]);
        put(0x68, &name_bytes(generation, "POST", 8));
        put(0x7B, &[26, 1, 1]);
        put(0x83, &[4, 5]); // Poké Ball, met at level 5
        let sum = checksum(&d);
        d[6..8].copy_from_slice(&sum.to_le_bytes());
        let mut mon = Mon { generation, data: d };
        mon.add_party_data();
        mon
    }

    /// Whether this is one of the app's own, coming back as it left.
    pub fn is_stand_in(&self) -> bool {
        u32_at(&self.data, 0x0C) == STAND_IN_TRAINER && self.level() == 5
    }
}

/// Capital letters and hyphens in the games' own alphabets.
pub(crate) fn name_bytes(generation: Generation, text: &str, len: usize) -> Vec<u8> {
    let mut codes: Vec<u16> = text
        .bytes()
        .map(|c| match (generation, c) {
            (Generation::Five, c) => c.into(),
            (_, b'A'..=b'Z') => 0x012B + u16::from(c - b'A'),
            _ => 0x01BE, // -
        })
        .collect();
    codes.resize(len, 0xFFFF);
    codes.iter().flat_map(|c| c.to_le_bytes()).collect()
}

/// Trainer number 00357 and a secret number no player is likely to share.
const STAND_IN_TRAINER: u32 = 0xD05E << 16 | 357;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use Generation::{Five, Four};

    pub fn mon(generation: Generation, species: u16, personality: u32, item: u16) -> Mon {
        let mut d = vec![0; BOXED];
        d[..4].copy_from_slice(&personality.to_le_bytes());
        d[8..10].copy_from_slice(&species.to_le_bytes());
        d[10..12].copy_from_slice(&item.to_le_bytes());
        d[12..16].copy_from_slice(&[0xB3, 0x0F, 1, 0]);
        d[16..20].copy_from_slice(&64_000u32.to_le_bytes());
        d[0x48..0x5E].fill(0xFF);
        d[0x68..0x78].fill(0xFF);
        let sum = checksum(&d);
        d[6..8].copy_from_slice(&sum.to_le_bytes());
        Mon::from_file(generation, &d).unwrap()
    }

    #[test]
    fn a_trade_and_a_file_lose_nothing() {
        for generation in [Four, Five] {
            for n in 0..32 {
                let one = mon(generation, 93, n << 13 | 77, 5);
                let wire = one.to_wire();
                assert_eq!(wire.len(), 236);
                assert_eq!(Mon::from_wire(generation, &wire).unwrap(), one);
                assert_eq!(Mon::from_wire(generation, &wire).unwrap().to_wire(), wire);
                assert_eq!(Mon::from_file(generation, one.to_file()).unwrap(), one);
                assert_eq!(Mon::from_file(generation, &wire[..generation.party_size()]).unwrap(), one, "scrambled files work too");
            }
        }
    }

    #[test]
    fn damaged_pokemon_are_refused() {
        let wire = mon(Four, 93, 123_456, 0).to_wire();
        for at in [6, 8, 50, 135] {
            let mut bad = wire.clone();
            bad[at] ^= 1;
            assert!(Mon::from_wire(Four, &bad).is_err(), "{at}");
        }
        let mut bad_egg = wire.clone();
        bad_egg[4] = 4;
        assert!(Mon::from_wire(Four, &bad_egg).is_err());
        assert!(Mon::from_wire(Four, &wire[..200]).is_err());
        assert!(Mon::from_wire(Four, &[0; 236]).is_err());
        assert!(Mon::from_file(Four, &wire[..100]).is_err());
    }

    #[test]
    fn works_out_level_and_stats_like_the_game() {
        // The worked example on Bulbapedia's "Stat" page: a level 78 Adamant Garchomp.
        let mut d = vec![0; BOXED];
        d[..4].copy_from_slice(&3u32.to_le_bytes()); // Adamant
        d[8..10].copy_from_slice(&445u16.to_le_bytes());
        d[16..20].copy_from_slice(&593_190u32.to_le_bytes());
        d[0x18..0x1E].copy_from_slice(&[74, 190, 91, 23, 48, 84]);
        let genes = [24u32, 12, 30, 5, 16, 23].iter().enumerate().fold(0, |all, (i, g)| all | g << (5 * i));
        d[0x38..0x3C].copy_from_slice(&genes.to_le_bytes());
        let sum = checksum(&d);
        d[6..8].copy_from_slice(&sum.to_le_bytes());
        let mon = Mon::from_file(Four, &d).unwrap();
        assert_eq!(mon.level(), 78);
        let stats: Vec<u16> = (0..7).map(|i| u16_at(mon.to_file(), 0x8E + 2 * i)).collect();
        assert_eq!(stats, [289, 289, 278, 193, 171, 135, 171], "hp, max hp, attack, defense, speed, sp. attack, sp. defense");
    }

    #[test]
    fn knows_who_evolves() {
        let evolution = |generation, species, item| mon(generation, species, 9, item).evolution();
        assert_eq!(evolution(Four, 93, 0), Evolution::Ready { into: 94 });
        assert_eq!(evolution(Four, 93, EVERSTONE), Evolution::Blocked { into: 94 });
        assert_eq!(evolution(Four, 64, EVERSTONE), Evolution::Ready { into: 65 });
        assert_eq!(evolution(Four, 95, 0), Evolution::Needs { into: 208, item: 233 });
        assert_eq!(evolution(Four, 95, 233), Evolution::Ready { into: 208 });
        assert_eq!(evolution(Four, 366, 227), Evolution::Ready { into: 368 });
        assert_eq!((evolution(Four, 349, 0), evolution(Five, 349, 537)), (Evolution::No, Evolution::Ready { into: 350 }));
        assert_eq!(evolution(Four, 25, 0), Evolution::No);
    }

    #[test]
    fn the_stand_in_is_recognised() {
        for (generation, species) in [(Four, 399), (Four, 19), (Five, 504), (Five, 588), (Five, 616)] {
            let one = Mon::stand_in(generation, species, 2, 12);
            let view = one.view();
            assert_eq!((view.species, view.level, view.gender, view.shiny, view.egg), (species, 5, Gender::Male, false, false));
            assert_eq!((view.nickname.as_deref(), view.trainer.as_deref()), (Some("STAND-IN"), Some("POST")));
            assert!(u16_at(one.to_file(), 0x90) > 10, "it can stand on its own feet");
            assert!(Mon::from_wire(generation, &one.to_wire()).unwrap().is_stand_in());
        }
        assert!(!mon(Four, 399, 7, 0).is_stand_in());
    }
}
