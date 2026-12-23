//! Wonder Card files.
//!
//! Gen 4: a `.pcd` is the card itself; a `.myg` is what the DS downloads: the card's 80-byte header, then the card.
//!
//! Gen 5: a `.pgf` is the card itself; a `.wc5full` or `.bin` is what the DS downloads: the card, which games it is
//! for, a text, the language and a checksum.
use crate::contents::{readable, readable_wide, Contents};
use crate::game::{Game, GameCode, Generation};
use crate::mon::{u16_at, u32_at};
use serde::Serialize;

const CARD: usize = 856;
const HEADER: usize = 80;
const HEADER_AT: usize = 0x104;
const TITLE: usize = 0x48;
const CARD_5: usize = 204;
const FULL_5: usize = 720;
const TEXT_5: std::ops::Range<usize> = 0xD0..0x2CA;
const ALL_5: u32 = 0xF0_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GiftKind {
    Pokemon,
    Egg,
    Item,
    /// Things that unlock something: Member Card, Oak's Letter, Azure Flute, Pokétch apps, Pass Powers...
    Special,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gift {
    pub title: String,
    pub card_id: u16,
    pub games: Vec<Game>,
    pub kind: GiftKind,
    pub contents: Contents,
    pub generation: Generation,
    /// What is kept on disk: for Gen 5, the full version in the language it was made for.
    file: Vec<u8>,
}

impl Gift {
    pub fn parse(file: &[u8]) -> Result<Gift, String> {
        let card = match file.len() {
            CARD_5 | FULL_5 => return Gift::parse_5(file),
            CARD => file,
            n if n == CARD + HEADER => {
                let (header, card) = file.split_at(HEADER);
                if header != &card[HEADER_AT..HEADER_AT + HEADER] {
                    return Err("This gift file is damaged: its two headers don't match.".into());
                }
                card
            }
            n => return Err(format!("This isn't a gift file (.myg, .pcd, .pgf or .wc5full): it has {n} bytes.")),
        };
        let header = &card[HEADER_AT..HEADER_AT + HEADER];
        let games = games(Generation::Four, u16_at(header, TITLE).into());
        if games.is_empty() {
            return Err("This gift file isn't meant for any Gen 4 game.".into());
        }
        let card_id = u16_at(header, 0x4C);
        Ok(Gift {
            title: readable(&header[..TITLE]).unwrap_or_else(|| format!("Gift No. {card_id}")),
            card_id,
            games,
            kind: match u16::from_le_bytes([card[0], card[1]]) {
                1 => GiftKind::Pokemon,
                2 | 7 => GiftKind::Egg,
                3 => GiftKind::Item,
                _ => GiftKind::Special,
            },
            contents: Contents::of(card),
            generation: Generation::Four,
            file: [header, card].concat(),
        })
    }

    fn parse_5(file: &[u8]) -> Result<Gift, String> {
        let mut full = file.to_vec();
        if file.len() == CARD_5 {
            full.extend(ALL_5.to_le_bytes());
            full.extend("No description available.".encode_utf16().flat_map(u16::to_le_bytes));
            full.resize(TEXT_5.end, 0xFF);
            full.extend([0, 2, 0, 0, 0, 0]);
            seal(&mut full);
        } else if check(&full) != u16_at(&full, FULL_5 - 2) {
            return Err("This gift file is damaged.".into());
        }
        // The day it was received, and that it was: a card saved from someone's game must arrive as new.
        full[0xAC..0xB0].fill(0);
        full[0xB4] &= !2;
        seal(&mut full);
        let kind = match full[0xB3] {
            1 if full[0x5C] != 0 => GiftKind::Egg,
            1 => GiftKind::Pokemon,
            2 => GiftKind::Item,
            3 => GiftKind::Special,
            _ => return Err("This gift file holds something these games don't know.".into()),
        };
        let mut games = games(Generation::Five, u32_at(&full, 0xCC));
        // Some Pokémon can only be received in one version.
        if let Some(only) = Game::from_version(full[4]).filter(|_| full[0xB3] == 1) {
            games.retain(|g| *g == only);
        }
        if games.is_empty() {
            return Err("This gift file isn't meant for any of these games.".into());
        }
        let card_id = u16_at(&full, 0xB0);
        Ok(Gift {
            title: readable_wide(&full[0x60..0xAA]).filter(|t| !t.is_empty()).unwrap_or_else(|| format!("Gift No. {card_id}")),
            card_id,
            games,
            kind,
            contents: Contents::of_5(&full),
            generation: Generation::Five,
            file: full,
        })
    }

    /// A bare Gen 5 card doesn't say which games it is for; its file name may.
    pub fn only_for(&mut self, games: &[Game]) {
        let mask = games.iter().filter(|g| self.games.contains(g)).fold(0, |all, g| all | g.card_bit());
        if self.generation == Generation::Five && mask != 0 {
            self.file[0xCC..0xD0].copy_from_slice(&mask.to_le_bytes());
            seal(&mut self.file);
            self.games.retain(|g| mask & g.card_bit() != 0);
        }
    }

    pub fn fits(&self, code: GameCode) -> bool {
        self.games.contains(&code.game)
    }

    /// The exact bytes this cartridge receives.
    pub fn download(&self, code: GameCode) -> Vec<u8> {
        let mut file = self.file.clone();
        if self.generation == Generation::Five && file[0x2CB] != code.language_number() {
            // Many collected files say "English" whatever they are in.
            file[0x2CB] = code.language_number();
            seal(&mut file);
        }
        file
    }

    pub fn file(&self) -> &[u8] {
        &self.file
    }

    /// What makes it this gift: for Gen 5 the card alone, since the same card is found with and without the rest.
    pub fn essence(&self) -> &[u8] {
        match self.generation {
            Generation::Four => &self.file,
            Generation::Five => &self.file[..CARD_5],
        }
    }

    pub fn file_name(&self) -> String {
        format!("gift{:04}.{}", self.card_id, self.extension())
    }

    pub fn extension(&self) -> &'static str {
        match self.generation {
            Generation::Four => "myg",
            Generation::Five => "wc5full",
        }
    }
}

fn games(generation: Generation, mask: u32) -> Vec<Game> {
    Game::ALL.into_iter().filter(|g| g.generation() == generation && mask & g.card_bit() != 0).collect()
}

/// The checksum of a full Gen 5 file.
fn check(full: &[u8]) -> u16 {
    crc_16(&full[..FULL_5 - 2])
}

/// CRC-16/CCITT-FALSE.
fn crc_16(data: &[u8]) -> u16 {
    data.iter().fold(0xFFFF, |crc, byte| {
        (0..8).fold(crc ^ u16::from(*byte) << 8, |c, _| if c & 0x8000 != 0 { c << 1 ^ 0x1021 } else { c << 1 })
    })
}

fn seal(full: &mut [u8]) {
    let sum = check(full);
    full[FULL_5 - 2..].copy_from_slice(&sum.to_le_bytes());
}

fn kana(c: u16) -> char {
    char::from_u32(c as u32).unwrap_or('·')
}

/// Gen 4's own character set: Latin and Japanese. Korean and rare symbols show as `·`.
pub(crate) fn decode_text(bytes: &[u8]) -> String {
    let text: String = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&c| c != 0xFFFF)
        .map(|c| match c {
            0x0001 => ' ',
            0x0002..=0x004E => kana(0x3041 + c - 0x0002),
            0x004F => 'わ',
            0x0050..=0x0051 => kana(0x3092 + c - 0x0050),
            0x0052..=0x009E => kana(0x30A1 + c - 0x0052),
            0x009F => 'ワ',
            0x00A0..=0x00A1 => kana(0x30F2 + c - 0x00A0),
            0x00A2..=0x00AB => (b'0' + (c - 0x00A2) as u8) as char,
            0x00AC..=0x00C5 => (b'A' + (c - 0x00AC) as u8) as char,
            0x00C6..=0x00DF => (b'a' + (c - 0x00C6) as u8) as char,
            0x00E1 => '！',
            0x00E2 => '？',
            0x00E3 => '、',
            0x00E4 => '。',
            0x00E5 => '…',
            0x00E6 => '・',
            0x00F1 => 'ー',
            0x0121..=0x012A => (b'0' + (c - 0x0121) as u8) as char,
            0x012B..=0x0144 => (b'A' + (c - 0x012B) as u8) as char,
            0x0145..=0x015E => (b'a' + (c - 0x0145) as u8) as char,
            0x0176 | 0x0196 => '·',
            0x015F..=0x019E => (0xC0 + (c - 0x015F) as u8) as char,
            0x019F => 'Œ',
            0x01A0 => 'œ',
            0x01A8 => '$',
            0x01A9 => '¡',
            0x01AA => '¿',
            0x01AB => '!',
            0x01AC => '?',
            0x01AD => ',',
            0x01AE => '.',
            0x01B1 => '/',
            0x01B2 | 0x01B3 => '\'',
            0x01B4..=0x01B6 => '"',
            0x01B7 => '«',
            0x01B8 => '»',
            0x01B9 => '(',
            0x01BA => ')',
            0x01BD => '+',
            0x01BE => '-',
            0x01C0 => '#',
            0x01C2 => '&',
            0x01C4 => ':',
            0x01C5 => ';',
            0x01DE | 0xE000 => ' ',
            _ => '·',
        })
        .collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn card(games: u16) -> Vec<u8> {
        let mut card: Vec<u8> = (0..CARD).map(|i| i as u8).collect();
        let header = &mut card[HEADER_AT..HEADER_AT + HEADER];
        header.fill(0xFF);
        for (i, c) in [0x0132u16, 0x014D, 0x01AB].iter().enumerate() {
            header[i * 2..i * 2 + 2].copy_from_slice(&c.to_le_bytes());
        }
        header[0x48..0x4A].copy_from_slice(&games.to_le_bytes());
        header[0x4C..0x4E].copy_from_slice(&154u16.to_le_bytes());
        card
    }

    #[test]
    fn a_card_becomes_the_file_the_ds_downloads() {
        let gift = Gift::parse(&card(0x1000)).unwrap();
        assert_eq!((gift.title.as_str(), gift.card_id, gift.games.as_slice()), ("Hi!", 154, &[Game::Platinum][..]));
        let platinum = GameCode::parse("CPUE").unwrap();
        assert_eq!(gift.download(platinum).len(), 936);
        assert_eq!(Gift::parse(&gift.download(platinum)).unwrap(), gift, "a .myg is served unchanged");
        assert!(gift.fits(GameCode::parse("CPUE").unwrap()));
        assert!(!gift.fits(GameCode::parse("ADAE").unwrap()));
    }

    #[test]
    fn reads_japanese_and_owns_up_to_the_rest() {
        assert_eq!(decode_text(&[0x03, 0, 0x4F, 0, 0x51, 0, 0x53, 0, 0x9F, 0, 0xF1, 0]), "あわんアワー");
        let mut japanese = card(0x1000);
        japanese[HEADER_AT..HEADER_AT + 6].fill(0x05);
        assert_eq!(Gift::parse(&japanese).unwrap().title, "Gift No. 154");
    }

    #[test]
    fn refuses_bad_files() {
        assert!(Gift::parse(b"hello").is_err());
        assert!(Gift::parse(&card(0)).is_err());
        let mut damaged = Gift::parse(&card(0x1000)).unwrap().file().to_vec();
        damaged[0] ^= 1;
        assert!(Gift::parse(&damaged).is_err());
    }

    fn victini() -> Vec<u8> {
        let mut card = vec![0; CARD_5];
        card[0x1A..0x1C].copy_from_slice(&494u16.to_le_bytes());
        card[0x4A..0x5A].fill(0xFF);
        card[0x5B] = 15;
        card[0x60..0xAA].fill(0xFF);
        for (i, c) in "Liberty".encode_utf16().enumerate() {
            card[0x60 + 2 * i..0x62 + 2 * i].copy_from_slice(&c.to_le_bytes());
        }
        card[0xAC] = 9; // received some day
        card[0xB0] = 32;
        card[0xB3] = 1;
        card[0xB4] = 3;
        card
    }

    #[test]
    fn a_gen_5_card_becomes_the_file_the_ds_downloads() {
        let (black, french) = (GameCode::parse("IRBO").unwrap(), GameCode::parse("IRDF").unwrap());
        let mut gift = Gift::parse(&victini()).unwrap();
        assert_eq!((gift.title.as_str(), gift.card_id, gift.kind, gift.games.len()), ("Liberty", 32, GiftKind::Pokemon, 4));
        assert!(gift.fits(black) && !gift.fits(GameCode::parse("ADAE").unwrap()));
        for (code, language) in [(black, 2), (french, 3)] {
            let file = gift.download(code);
            assert_eq!((file.len(), file[0xAC], file[0xB4], file[0x2CB]), (720, 0, 1, language));
            assert_eq!(Gift::parse(&file).unwrap().title, "Liberty");
        }
        gift.only_for(&[Game::Black, Game::White]);
        assert!(gift.fits(black) && !gift.fits(french));
        assert_eq!(Gift::parse(gift.file()).unwrap().games, [Game::Black, Game::White], "remembered in the file");

        let mut damaged = gift.file().to_vec();
        damaged[0x20] ^= 1;
        assert!(Gift::parse(&damaged).is_err());
        let mut only_white = victini();
        only_white[4] = 20;
        assert_eq!(Gift::parse(&only_white).unwrap().games, [Game::White]);
        assert_eq!(crc_16(b"123456789"), 0x29B1, "the published check value");
    }
}
