//! The "who is online" login that games do before trading, and Gen 5 games before anything at all.
//!
//! What matters in it is the profile number. A cartridge remembers the one it was given the first time it went online
//! and hangs up when it is told another. So numbers are always worked out the same way, and for a cartridge that was
//! online before this app existed, the player can give its Friend Code, which contains the number.
use crate::game::GameCode;
use crate::wfc::{random_text, Step, StepKind};
use md5::{Digest, Md5};
use rand::RngExt;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

/// The login names handed out by the web server, needed to check the next step.
#[derive(Clone, Default)]
pub struct Logins(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    recent: VecDeque<(String, Login)>,
    /// Profile numbers the player gave through a Friend Code, by cartridge code.
    known: HashMap<String, u32>,
}

#[derive(Clone, Debug)]
struct Login {
    challenge: String,
    user: String,
    /// Made up by the game once and kept in the save.
    name: String,
    cartridge: String,
}

fn md5_hex(text: &str) -> String {
    Md5::digest(text).iter().map(|b| format!("{b:02x}")).collect()
}

/// Proof of knowing the challenge from the web login; each side sends it with the two others swapped.
fn proof(web_challenge: &str, token: &str, first: &str, second: &str) -> String {
    let secret = md5_hex(web_challenge);
    md5_hex(&format!("{secret}{:48}{token}{first}{second}{secret}", ""))
}

/// Friend Codes start with a checksum that includes the game.
fn friend_code_of(profile: u32, game: &str) -> u64 {
    let mut data = profile.to_le_bytes().to_vec();
    data.extend(game.bytes().rev());
    u64::from(Md5::digest(data)[0] >> 1) << 32 | u64::from(profile)
}

/// The profile number in a Friend Code from this kind of cartridge.
pub fn read_friend_code(text: &str, code: GameCode) -> Result<u32, String> {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    if digits.len() != 12 || text.chars().any(|c| !c.is_ascii_digit() && !" -–".contains(c)) {
        return Err("A Friend Code has 12 digits, like 1234-5678-9012.".into());
    }
    let (number, profile) = (digits.parse::<u64>().unwrap(), digits.parse::<u64>().unwrap() as u32);
    // Every game of a generation counts as the same one here.
    let game = if code.game.generation() == crate::Generation::Five { "IRAJ" } else { "ADAJ" };
    if profile == 0 || profile > i32::MAX as u32 || friend_code_of(profile, game) != number {
        return Err(format!("That isn't a Friend Code from {}. Please check the digits.", code.game.name()));
    }
    Ok(profile)
}

impl Logins {
    /// Replaces what is known from Friend Codes.
    pub fn set_known(&self, known: impl IntoIterator<Item = (GameCode, u32)>) {
        self.0.lock().unwrap().known = known.into_iter().map(|(c, p)| (c.to_string(), p)).collect();
    }

    pub(crate) fn remember(&self, token: &str, challenge: &str, field: impl Fn(&str) -> String) {
        let login =
            Login { challenge: challenge.into(), user: field("userid"), name: field("gsbrcd"), cartridge: field("gamecd") };
        let mut state = self.0.lock().unwrap();
        state.recent.push_back((token.into(), login));
        if state.recent.len() > 200 {
            state.recent.pop_front();
        }
    }

    fn find(&self, token: &str) -> Option<(Login, u32)> {
        let state = self.0.lock().unwrap();
        let login = state.recent.iter().rev().find(|(t, _)| t == token)?.1.clone();
        let profile = state.known.get(&login.cartridge).copied().unwrap_or_else(|| {
            let hash = Md5::digest(format!("{}/{}", login.user, login.name));
            u32::from_le_bytes([hash[0], hash[1], hash[2], hash[3]]) % 900_000_000 + 1000
        });
        Some((login, profile))
    }
}

/// "Is this game's service still running?" Always yes.
pub fn available(question: &[u8]) -> Option<[u8; 7]> {
    (question.len() > 5 && question[0] == 9).then_some([0xFE, 0xFD, 9, 0, 0, 0, 0])
}

fn message(fields: &[(&str, &str)]) -> Vec<u8> {
    let mut out: String = fields.iter().map(|(k, v)| format!("\\{k}\\{v}")).collect();
    out.push_str("\\final\\");
    out.into_bytes()
}

/// What to do after one message from a DS.
#[derive(Default)]
pub struct Turn {
    pub reply: Vec<u8>,
    pub step: Option<Step>,
    pub hang_up: bool,
}

/// One DS's connection.
pub struct Conversation {
    logins: Logins,
    challenge: String,
    login: Option<(Login, u32)>,
    heard_since_login: bool,
    received: Vec<u8>,
}

impl Conversation {
    pub fn new(logins: Logins) -> Self {
        let mut rng = rand::rng();
        let challenge = (0..10).map(|_| rng.random_range(b'A'..=b'Z') as char).collect();
        Conversation { logins, challenge, login: None, heard_since_login: false, received: Vec::new() }
    }

    /// The server speaks first.
    pub fn greeting(&self) -> Vec<u8> {
        message(&[("lc", "1"), ("challenge", &self.challenge), ("id", "1")])
    }

    pub fn hear(&mut self, data: &[u8]) -> Turn {
        const END: &[u8] = b"\\final\\";
        self.received.extend(data);
        let mut all = Turn::default();
        while let Some(at) = self.received.windows(END.len()).position(|w| w == END) {
            let text: String = self.received.drain(..at + END.len()).take(at).map(char::from).collect();
            let parts: Vec<&str> = text.trim_start_matches('\\').split('\\').collect();
            let fields: Vec<(&str, &str)> = parts.chunks(2).map(|p| (p[0], p.get(1).copied().unwrap_or_default())).collect();
            let turn = self.answer(&fields);
            all.reply.extend(turn.reply);
            all.step = turn.step.or(all.step);
            all.hang_up |= turn.hang_up;
        }
        all.hang_up |= self.received.len() > 16 * 1024;
        all
    }

    fn answer(&mut self, fields: &[(&str, &str)]) -> Turn {
        let get = |name: &str| fields.iter().find(|f| f.0 == name).map(|f| f.1).unwrap_or_default();
        let id = Some(get("id")).filter(|i| !i.is_empty()).unwrap_or("1");
        let command = fields.first().map(|f| f.0).unwrap_or_default();
        self.heard_since_login = self.login.is_some();
        match command {
            "login" => {
                let token = get("authtoken");
                let found = self.logins.find(token).filter(|(login, _)| {
                    get("response") == proof(&login.challenge, token, get("challenge"), &self.challenge)
                });
                let Some((login, profile)) = found else {
                    let why = "There was an error validating the pre-authentication.";
                    return Turn {
                        reply: message(&[("error", ""), ("err", "266"), ("fatal", ""), ("errmsg", why), ("id", id)]),
                        step: Some(step(false, "the DS used a login this app didn't give it; connect again", None)),
                        hang_up: true,
                    };
                };
                let number = profile.to_string();
                let session = rand::rng().random_range(100_000_000..1_000_000_000).to_string();
                let reply = message(&[
                    ("lc", "2"),
                    ("sesskey", &session),
                    ("proof", &proof(&login.challenge, token, &self.challenge, get("challenge"))),
                    ("userid", &login.user),
                    ("profileid", &number),
                    ("uniquenick", &format!("{}{number}", login.name)),
                    ("lt", &format!("{}__", random_text(22))),
                    ("id", id),
                ]);
                self.login = Some((login, profile));
                Turn { reply, ..Turn::default() }
            }
            "getprofile" => {
                let own = self.login.as_ref().map(|l| l.1.to_string()).unwrap_or_default();
                let number = get("profileid").parse::<u32>().map_or(own, |n| n.to_string());
                let signature = format!("{:032x}", rand::random::<u128>());
                let reply = message(&[
                    ("pi", ""),
                    ("profileid", &number),
                    ("nick", &number),
                    ("userid", "0"),
                    ("email", &format!("{number}@nds")),
                    ("sig", &signature),
                    ("uniquenick", &number),
                    ("pid", "11"),
                    ("lon", "0.000000"),
                    ("lat", "0.000000"),
                    ("loc", ""),
                    ("id", id),
                ]);
                // It only asks when it accepted its own number.
                Turn { reply, step: self.accepted(), hang_up: false }
            }
            "ka" => Turn { reply: message(&[("ka", "")]), ..Turn::default() },
            "logout" => Turn { hang_up: true, ..Turn::default() },
            // Friends, status and messages: there is nobody else here.
            _ => Turn { step: self.accepted(), ..Turn::default() },
        }
    }

    fn accepted(&self) -> Option<Step> {
        self.login.as_ref().map(|(login, _)| step(true, "", Some(&login.cartridge)))
    }

    /// The DS hung up. Right after the login, that means it has another profile number in its save (error 60000).
    pub fn over(&self) -> Option<Step> {
        let (login, _) = self.login.as_ref().filter(|_| !self.heard_since_login)?;
        Some(step(false, "this game was online before and expects its own Friend Code", Some(&login.cartridge)))
    }
}

fn step(ok: bool, detail: &str, game: Option<&str>) -> Step {
    Step { kind: StepKind::Profile, ok, detail: detail.into(), game: game.map(String::from) }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Worked out by PokeGiftPlus, which was tried with real consoles.
    #[test]
    fn agrees_with_another_implementation() {
        let proof = proof("01HAQF0U", "NDStoken123", "CLIENTCHALLENGE0123456789abcdef0", "SERVERCHAL");
        assert_eq!(proof, "00f6929c09e46a1a16eff1538d09040d");
        for (profile, game, code) in [(123456789, "IRAJ", 352310775061), (483934113, "IRAJ", 374146088865), (1, "ADAJ", 498216206337)] {
            assert_eq!(friend_code_of(profile, game), code);
        }
        let (black, diamond) = (GameCode::parse("IRBO").unwrap(), GameCode::parse("ADAE").unwrap());
        assert_eq!(read_friend_code("3523-1077-5061", black), Ok(123456789));
        assert_eq!(read_friend_code("498216206337", diamond), Ok(1));
        for wrong in ["3523-1077-5062", "3523-1077", "", "498216206337", "3523x10775061"] {
            assert!(read_friend_code(wrong, black).is_err(), "{wrong}");
        }
    }

    fn log_in(logins: &Logins, cartridge: &str, name: &str) -> (Conversation, String) {
        let fields = HashMap::from([("userid", "6295690606888"), ("gsbrcd", name), ("gamecd", cartridge)]);
        logins.remember("NDSx", "01HAQF0U", |k| fields[k].to_string());
        let mut talk = Conversation::new(logins.clone());
        let answer = proof("01HAQF0U", "NDSx", "mine", &talk.challenge);
        let question = format!("\\login\\\\challenge\\mine\\authtoken\\NDSx\\response\\{answer}\\id\\1\\final\\");
        // Arrives in two pieces.
        assert!(talk.hear(&question.as_bytes()[..20]).reply.is_empty());
        let turn = talk.hear(&question.as_bytes()[20..]);
        (talk, String::from_utf8(turn.reply).unwrap())
    }

    fn number(reply: &str) -> &str {
        reply.split("\\profileid\\").nth(1).unwrap().split('\\').next().unwrap()
    }

    #[test]
    fn a_cartridge_always_gets_the_same_number() {
        let logins = Logins::default();
        let (mut talk, first) = log_in(&logins, "IRBO", "IRAJabcdefg");
        assert!(first.starts_with("\\lc\\2\\sesskey\\") && first.ends_with("\\id\\1\\final\\"), "{first}");
        assert!(talk.over().is_some_and(|s| !s.ok), "hanging up now is a refusal");
        let turn = talk.hear(format!("\\getprofile\\\\profileid\\{}\\id\\2\\final\\", number(&first)).as_bytes());
        assert!(turn.step.unwrap().ok && turn.reply.starts_with(b"\\pi\\\\profileid\\"));
        assert!(talk.over().is_none());

        assert_eq!(number(&log_in(&Logins::default(), "IRBO", "IRAJabcdefg").1), number(&first), "after a restart too");
        assert_ne!(number(&log_in(&logins, "IRBO", "IRAJhijklmn").1), number(&first), "another cartridge");
        logins.set_known([(GameCode::parse("IRBO").unwrap(), 123456789)]);
        assert_eq!(number(&log_in(&logins, "IRBO", "IRAJabcdefg").1), "123456789", "the Friend Code wins");
    }

    #[test]
    fn strangers_and_rubbish_are_turned_away() {
        let mut talk = Conversation::new(Logins::default());
        let turn = talk.hear(b"\\login\\\\challenge\\a\\authtoken\\no\\response\\b\\id\\1\\final\\");
        assert!(turn.hang_up && turn.reply.starts_with(b"\\error\\\\err\\266\\"));
        assert!(talk.hear(&[b'\\'; 20_000]).hang_up);
        assert!(!Conversation::new(Logins::default()).hear(b"\\final\\\\\\\\final\\\xFF").hang_up);
        assert_eq!(available(b"\x09\0\0\0\0syachi2ds\0").unwrap(), [0xFE, 0xFD, 9, 0, 0, 0, 0]);
        assert!(available(b"\x09").is_none() && available(b"hello, world").is_none());
    }
}
