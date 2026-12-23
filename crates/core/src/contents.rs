//! What is inside a Gen 4 card: the Pokémon, item or unlock, and the message printed on it.
use crate::gift::decode_text;
use crate::mon::{u16_at, u32_at, unpack};
use serde::Serialize;

const POKEMON_AT: usize = 8;
const POKEMON: usize = 236;
const MESSAGE_AT: usize = 0x154;
const MESSAGE: usize = 500;
const PICTURES_AT: usize = 0x34A;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Contents {
    pub pokemon: Option<Pokemon>,
    /// The game's own number for the item in the parcel, key items included.
    pub item: Option<u16>,
    /// Gifts that are neither, by name.
    pub other: Option<&'static str>,
    pub message: Option<String>,
    /// Species drawn on the card.
    pub pictures: Vec<u16>,
    pub once: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Pokemon {
    pub species: u16,
    pub form: u8,
    pub level: u8,
    pub item: Option<u16>,
    pub moves: Vec<u16>,
    pub shiny: Shiny,
    /// Nature and ability are drawn by lot on delivery unless the card fixes them.
    pub nature: Option<u8>,
    pub ability: Option<u8>,
    /// Gen 5's rare third ability.
    pub hidden_ability: bool,
    /// Who it says it is from. `None` means the player becomes its trainer.
    pub trainer: Option<Trainer>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Trainer {
    /// `None` when it is written in letters this app can't read.
    pub name: Option<String>,
    pub id: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Shiny {
    Always,
    Never,
    Chance,
}

impl Contents {
    /// `card` is a whole 856-byte card.
    pub fn of(card: &[u8]) -> Contents {
        let number = u32_at(card, 4);
        let (mut pokemon, mut item, mut other) = (None, None, None);
        match u16_at(card, 0) {
            1 | 2 => pokemon = Pokemon::read(&card[POKEMON_AT..POKEMON_AT + POKEMON], number != 0),
            3 => item = u16::try_from(number).ok(),
            5 if number == 118 => other = Some("Lucario Doll"),
            7 => other = Some("Manaphy Egg"),
            8 => item = Some(454),
            9 => item = Some(452),
            10 => item = Some(455),
            11 => {
                other = match number {
                    22 => Some("Matchup Checker (Pokétch app)"),
                    23 => Some("Stopwatch (Pokétch app)"),
                    24 => Some("Alarm Clock (Pokétch app)"),
                    _ => Some("Pokétch app"),
                }
            }
            12 => item = Some(467),
            14 => {
                other = match number {
                    22 => Some("Yellow Forest (Pokéwalker route)"),
                    23 => Some("Rally (Pokéwalker route)"),
                    24 => Some("Sightseeing (Pokéwalker route)"),
                    25 => Some("Winner's Path (Pokéwalker route)"),
                    26 => Some("Amity Meadow (Pokéwalker route)"),
                    _ => Some("Pokéwalker route"),
                }
            }
            _ => {}
        }
        Contents {
            pokemon,
            item,
            other,
            message: readable(&card[MESSAGE_AT..MESSAGE_AT + MESSAGE]),
            pictures: (0..3).map(|i| u16_at(card, PICTURES_AT + 2 * i)).filter(|s| (1..=493).contains(s)).collect(),
            once: card[0x104 + 0x4E] & 1 != 0,
        }
    }
}

impl Contents {
    /// `full` is a whole 720-byte Gen 5 file. Its Pokémon isn't a finished one but a list of instructions.
    pub fn of_5(full: &[u8]) -> Contents {
        let some = |at: usize| Some(u16_at(full, at)).filter(|n| *n != 0);
        let trainer = readable_wide(&full[0x4A..0x5A]);
        let pokemon = (full[0xB3] == 1 && (1..=649).contains(&u16_at(full, 0x1A))).then(|| Pokemon {
            species: u16_at(full, 0x1A),
            form: full[0x1C],
            level: full[0x5B],
            item: some(0x10),
            moves: (0..4).filter_map(|i| some(0x12 + 2 * i)).collect(),
            shiny: match full[0x37] {
                0 => Shiny::Never,
                1 => Shiny::Chance,
                _ => Shiny::Always,
            },
            nature: Some(full[0x34]).filter(|n| *n < 25),
            ability: None,
            hidden_ability: full[0x36] == 2,
            trainer: (trainer.as_deref() != Some("")).then(|| Trainer { name: trainer, id: u16_at(full, 0) }),
        });
        Contents {
            pictures: pokemon.iter().map(|p| p.species).collect(),
            pokemon,
            item: some(0).filter(|_| full[0xB3] == 2),
            other: (full[0xB3] == 3).then_some("Pass Power"),
            message: readable_wide(&full[0xD0..0x2CA]).filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case("No description available.")),
            once: full[0xB4] & 1 != 0,
        }
    }
}

/// Gen 5 text: ordinary UTF-16, ended by 0xFFFF, with 0xFFFE for a new line.
pub(crate) fn readable_wide(bytes: &[u8]) -> Option<String> {
    let codes: Vec<u16> =
        bytes.chunks_exact(2).map(|c| u16_at(c, 0)).take_while(|&c| c != 0xFFFF && c != 0).map(|c| if c == 0xFFFE { 32 } else { c }).collect();
    let text = String::from_utf16_lossy(&codes).split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.contains('\u{FFFD}')).then_some(text)
}

/// Text, unless most of it is in letters we can't show.
pub(crate) fn readable(bytes: &[u8]) -> Option<String> {
    let text = decode_text(bytes);
    let unknown = text.chars().filter(|&c| c == '·').count();
    (unknown * 2 < text.chars().count()).then_some(text)
}

impl Pokemon {
    fn read(data: &[u8], own_trainer: bool) -> Option<Pokemon> {
        let plain = unpack(data)?;
        let personality = u32_at(data, 0);
        let (a, b, d, party) = (&plain[8..], &plain[40..], &plain[104..], &plain[136..]);
        let some = |n: u16| (n != 0).then_some(n);
        let (id, secret) = (u16_at(a, 4), u16_at(a, 6));
        // 0 and 1 aren't real values: they tell the game to draw one, and 1 rules out shiny ones.
        let fixed = personality > 1;
        let shiny = match personality {
            0 => Shiny::Chance,
            1 => Shiny::Never,
            p if (id ^ secret ^ (p >> 16) as u16 ^ p as u16) < 8 => Shiny::Always,
            _ => Shiny::Never,
        };
        Some(Pokemon {
            species: some(u16_at(a, 0)).filter(|s| *s <= 493)?,
            form: b[24] >> 3,
            level: party[4],
            item: some(u16_at(a, 2)),
            moves: (0..4).filter_map(|i| some(u16_at(b, 2 * i))).collect(),
            shiny,
            nature: fixed.then_some((personality % 25) as u8),
            ability: Some(a[13]).filter(|a| fixed && *a != 0),
            hidden_ability: false,
            trainer: own_trainer.then(|| Trainer { name: readable(&d[..16]).filter(|n| !n.is_empty()), id }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mon::block_order;

    /// Packs a Pokémon the way the game stores it.
    fn pack(personality: u32, blocks: [[u8; 32]; 4], level: u8) -> Vec<u8> {
        let checksum = blocks.concat().chunks(2).fold(0u16, |sum, c| sum.wrapping_add(u16_at(c, 0)));
        let mut plain = personality.to_le_bytes().to_vec();
        plain.extend([0, 0]);
        plain.extend(checksum.to_le_bytes());
        plain.extend(blocks.concat());
        plain.extend([0; POKEMON - 136]);
        plain[140] = level;
        crate::mon::pack(&plain)
    }

    fn shaymin(personality: u32) -> Vec<u8> {
        let mut blocks = [[0; 32]; 4];
        blocks[0][..2].copy_from_slice(&492u16.to_le_bytes());
        blocks[0][4..6].copy_from_slice(&4019u16.to_le_bytes());
        blocks[0][13] = 30;
        blocks[1][..2].copy_from_slice(&465u16.to_le_bytes());
        blocks[1][24] = 1 << 3;
        blocks[3][..6].copy_from_slice(&[0x32, 1, 0x4D, 1, 0xFF, 0xFF]);
        pack(personality, blocks, 50)
    }

    #[test]
    fn reads_a_pokemon_in_every_shuffle() {
        for n in 0..24 {
            let p = Pokemon::read(&shaymin(n << 13 | 7), true).unwrap();
            assert_eq!((p.species, p.form, p.level, p.moves.as_slice(), p.ability), (492, 1, 50, &[465][..], Some(30)));
            assert_eq!(p.trainer, Some(Trainer { name: Some("Hi".into()), id: 4019 }));
        }
        assert_eq!(block_order(0), [0, 1, 2, 3]);
        assert_eq!(block_order(10 << 13), [2, 0, 3, 1], "stored as BDAC");
        assert_eq!(block_order(23 << 13), [3, 2, 1, 0], "stored as DCBA");
    }

    #[test]
    fn leaves_to_chance_what_the_game_does() {
        let read = |personality| Pokemon::read(&shaymin(personality), false).unwrap();
        assert_eq!((read(0).shiny, read(0).nature, read(0).trainer), (Shiny::Chance, None, None));
        assert_eq!((read(1).shiny, read(1).ability), (Shiny::Never, None));
        assert_eq!((read(4019).shiny, read(4019).nature), (Shiny::Always, Some(19)));
        assert_eq!(read(4019 + 8).shiny, Shiny::Never);
    }

    #[test]
    fn damaged_data_is_not_guessed_at() {
        let mut bad = shaymin(5);
        bad[20] ^= 1;
        assert_eq!(Pokemon::read(&bad, true), None);
    }
}
