//! The four-letter code a cartridge sends: three letters for the game, one for its language.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(into = "u8", try_from = "u8")]
pub enum Generation {
    Four,
    Five,
}

impl From<Generation> for u8 {
    fn from(g: Generation) -> u8 {
        match g {
            Generation::Four => 4,
            Generation::Five => 5,
        }
    }
}

impl TryFrom<u8> for Generation {
    type Error = String;
    fn try_from(n: u8) -> Result<Self, String> {
        match n {
            4 => Ok(Generation::Four),
            5 => Ok(Generation::Five),
            _ => Err(format!("there is no generation {n} here")),
        }
    }
}

impl Generation {
    pub fn last_species(self) -> u16 {
        match self {
            Generation::Four => 493,
            Generation::Five => 649,
        }
    }

    /// How many bytes a Pokémon in the party takes up.
    pub fn party_size(self) -> usize {
        match self {
            Generation::Four => 236,
            Generation::Five => 220,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Game {
    Diamond,
    Pearl,
    Platinum,
    HeartGold,
    SoulSilver,
    Black,
    White,
    Black2,
    White2,
}

impl Game {
    pub const ALL: [Game; 9] = [
        Game::Diamond,
        Game::Pearl,
        Game::Platinum,
        Game::HeartGold,
        Game::SoulSilver,
        Game::Black,
        Game::White,
        Game::Black2,
        Game::White2,
    ];

    /// Letters in the cartridge code, name, the bit a gift card sets for this game, and the game's own version number.
    fn facts(self) -> (&'static str, &'static str, u32, u8) {
        match self {
            Game::Diamond => ("ADA", "Diamond", 1 << 10, 10),
            Game::Pearl => ("APA", "Pearl", 1 << 11, 11),
            Game::Platinum => ("CPU", "Platinum", 1 << 12, 12),
            Game::HeartGold => ("IPK", "HeartGold", 1 << 7, 7),
            Game::SoulSilver => ("IPG", "SoulSilver", 1 << 8, 8),
            Game::Black => ("IRB", "Black", 0x20_0000, 21),
            Game::White => ("IRA", "White", 0x10_0000, 20),
            Game::Black2 => ("IRE", "Black 2", 0x80_0000, 23),
            Game::White2 => ("IRD", "White 2", 0x40_0000, 22),
        }
    }

    pub fn prefix(self) -> &'static str {
        self.facts().0
    }

    pub fn name(self) -> &'static str {
        self.facts().1
    }

    pub fn card_bit(self) -> u32 {
        self.facts().2
    }

    pub fn from_version(version: u8) -> Option<Game> {
        Game::ALL.into_iter().find(|g| g.facts().3 == version)
    }

    pub fn generation(self) -> Generation {
        match self {
            Game::Black | Game::White | Game::Black2 | Game::White2 => Generation::Five,
            _ => Generation::Four,
        }
    }
}

const LANGUAGES: &[(char, &str)] = &[
    ('E', "English (US)"),
    ('P', "English (Europe)"),
    ('O', "English"),
    ('J', "Japanese"),
    ('F', "French"),
    ('D', "German"),
    ('I', "Italian"),
    ('S', "Spanish"),
    ('K', "Korean"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GameCode {
    pub game: Game,
    language: char,
}

impl GameCode {
    pub fn parse(code: &str) -> Option<GameCode> {
        let code = code.trim().to_ascii_uppercase();
        let game = Game::ALL.into_iter().find(|g| code.starts_with(g.prefix()))?;
        let mut rest = code[3..].chars();
        let language = rest.next()?;
        // From Gen 5 on, America and Europe share one English version.
        let used = match game.generation() {
            Generation::Four => language != 'O',
            Generation::Five => !matches!(language, 'E' | 'P'),
        };
        (rest.next().is_none() && used && LANGUAGES.iter().any(|l| l.0 == language)).then_some(GameCode { game, language })
    }

    pub fn all() -> impl Iterator<Item = GameCode> {
        Game::ALL.into_iter().flat_map(|g| LANGUAGES.iter().filter_map(move |l| GameCode::parse(&format!("{}{}", g.prefix(), l.0))))
    }

    /// English gifts are the same files for American and European cartridges.
    pub fn gift_language(self) -> char {
        if matches!(self.language, 'P' | 'O') { 'E' } else { self.language }
    }

    /// The games' own number for the language.
    pub fn language_number(self) -> u8 {
        match self.gift_language() {
            'J' => 1,
            'F' => 3,
            'I' => 4,
            'D' => 5,
            'S' => 7,
            'K' => 8,
            _ => 2,
        }
    }

    pub fn language(self) -> &'static str {
        LANGUAGES.iter().find(|l| l.0 == self.language).map(|l| l.1).unwrap_or("Unknown")
    }
}

impl std::fmt::Display for GameCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", self.game.prefix(), self.language)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_codes() {
        let code = GameCode::parse("cpue").unwrap();
        assert_eq!((code.game, code.language(), code.to_string().as_str()), (Game::Platinum, "English (US)", "CPUE"));
        for bad in ["", "CPU", "CPUX", "CPUEE", "CPUO", "IRBE", "ééé"] {
            assert!(GameCode::parse(bad).is_none(), "{bad}");
        }
        assert_eq!(GameCode::parse("IRDO").unwrap().game, Game::White2);
        assert_eq!(GameCode::all().count(), 5 * 8 + 4 * 7);
    }
}
