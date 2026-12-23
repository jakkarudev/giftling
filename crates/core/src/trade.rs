//! The Global Trade Station. In the game, a player offers a Pokémon there, and what someone gave for it waits at the
//! counter. Here, the app is the only other customer: whatever the game offers is saved, and the app answers with a
//! Pokémon from the player's own box, or, to make Pokémon evolve, with a stand-in and later the Pokémon itself.
//!
//! Nothing may ever get lost. So everything is written to disk before the game is told "done", a Pokémon that went to
//! a game leaves a copy behind, and once a game was shown what waits for it, that no longer changes until the game
//! says it has it.
use crate::game::{Game, Generation};
use crate::mon::{name_bytes, u16_at, u32_at, Evolution, Mon, MonView, TRADED};
use crate::pokebox::{write_safely, Boxed, PokemonBox};
use crate::wfc::{random_text, Response, Step, StepKind};
use base64::engine::{general_purpose::URL_SAFE, DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use base64::{alphabet, Engine};
use chrono::{Datelike, Timelike};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

/// What the app does with the Pokémon it is offered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Plan {
    /// Keep it and give this one from the box. Without one, the game's Pokémon waits at the counter.
    Swap { send: Option<String> },
    /// Give a stand-in for it, and for the stand-in give it back: then the game makes it evolve.
    Evolve,
}

/// Something at the counter.
#[derive(Clone, Serialize, Deserialize)]
struct Offer {
    /// As the game wrote it, in base64.
    record: String,
    /// In the box; a stand-in that came back isn't kept.
    pokemon: Option<String>,
    /// Fixed as soon as the game has seen it.
    answer: Option<Answer>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Answer {
    record: String,
    /// In the box, unless it's a stand-in.
    pokemon: Option<String>,
    /// What came in for it must go back later.
    evolving: bool,
}

/// One cartridge.
#[derive(Clone, Default, Serialize, Deserialize)]
struct Desk {
    game: Option<Game>,
    /// Announced, but the game hasn't saved yet.
    #[serde(skip)]
    announced: Option<Offer>,
    offer: Option<Offer>,
    /// Waiting to go back and evolve, oldest first.
    owed: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct Notes {
    plans: BTreeMap<u8, Plan>,
    /// By generation and profile number: "4-123456".
    desks: BTreeMap<String, Desk>,
}

struct State {
    folder: Option<PathBuf>,
    pokemon: PokemonBox,
    notes: Notes,
    sessions: VecDeque<(String, i32)>,
}

#[derive(Clone)]
pub struct Counter(Arc<Mutex<State>>);

/// What the app shows.
#[derive(Clone, Debug, Serialize)]
pub struct CounterView {
    pub plans: BTreeMap<u8, Plan>,
    pub desks: Vec<DeskView>,
    pub pokemon: Vec<Boxed>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeskView {
    pub generation: Generation,
    pub game: Option<String>,
    /// What the game left at the counter.
    pub offered: Option<MonView>,
    /// What it will take away; settled, as the game knows about it.
    pub waiting: Option<MonView>,
    /// Box ids of those that must go back to evolve.
    pub owed: Vec<String>,
}

impl Default for Counter {
    fn default() -> Self {
        Self::with(None, PokemonBox::default(), None)
    }
}

/// How each generation wraps what it says.
struct Dialect {
    generation: Generation,
    salt: &'static str,
    mask: u32,
    record: usize,
}

const GEN_4: Dialect = Dialect { generation: Generation::Four, salt: "sAdeqWo3voLeC5r16DYv", mask: 0x4A3B_2C1D, record: 292 };
const GEN_5: Dialect = Dialect { generation: Generation::Five, salt: "HZEdGCzcGGLvguqUEKQN", mask: 0x2DB8_42B2, record: 296 };

// Where things are in a record, after the Pokémon itself.
const SPECIES: usize = 0xEC;
const EXCHANGED_AT: usize = 0x100;
const PROFILE: usize = 0x108;

/// Games don't clear the unused bits in the last letter, which strict readers refuse.
const AS_GAMES_WRITE: GeneralPurpose = GeneralPurpose::new(
    &alphabet::URL_SAFE,
    GeneralPurposeConfig::new().with_decode_allow_trailing_bits(true).with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

impl Dialect {
    fn name_at(&self) -> usize {
        if self.generation == Generation::Four { 0x10C } else { 0x110 }
    }
    fn exchanged_at(&self) -> usize {
        self.name_at() + 0x15 - if self.generation == Generation::Four { 0 } else { 2 }
    }
    fn version_at(&self) -> usize {
        self.exchanged_at() + 1
    }

    /// The payload of a request, if it is intact and from this player.
    fn unwrap(&self, data: &str, profile: i32) -> Option<Vec<u8>> {
        let raw = AS_GAMES_WRITE.decode(data.trim_end_matches('=')).ok()?;
        let sum = u32::from_be_bytes(raw.get(..4)?.try_into().ok()?) ^ self.mask;
        let mut body = raw[4..].to_vec();
        if self.generation == Generation::Four {
            let mut x = sum & 0xFFFF | sum << 16;
            for b in &mut body {
                x = x.wrapping_mul(0x45).wrapping_add(0x1111) & 0x7FFF_FFFF;
                *b ^= (x >> 16) as u8;
            }
        }
        if body.iter().map(|b| u32::from(*b)).sum::<u32>() != sum || body.len() < 4 || u32_at(&body, 0) != profile as u32 {
            return None;
        }
        match self.generation {
            Generation::Four => Some(body[4..].to_vec()),
            Generation::Five => (body.len() >= 8 && u32_at(&body, 4) as usize == body.len() - 8).then(|| body[8..].to_vec()),
        }
    }

    fn wrap(&self, mut body: Vec<u8>) -> Vec<u8> {
        if self.generation == Generation::Five {
            let seal = Sha1::digest(format!("{0}{1}{0}", self.salt, URL_SAFE.encode(&body)));
            body.extend(seal.iter().flat_map(|b| format!("{b:02x}").into_bytes()));
        }
        body
    }
}

fn now() -> [u8; 8] {
    let t = chrono::Local::now();
    let mut out = [t.second(), t.minute(), t.hour(), 0, t.day(), t.month(), 0, 0].map(|n| n as u8);
    out[6..].copy_from_slice(&(t.year() as u16).to_le_bytes());
    out
}

/// What each answer code means to the games.
mod say {
    pub const DONE: u16 = 1;
    pub const GONE: u16 = 2;
    pub const STILL_THERE: u16 = 4;
    pub const NOTHING_THERE: u16 = 5;
    pub const REFUSED: u16 = 0x0C;
    pub const ALREADY_THERE: u16 = 0x0E;
}

/// Whether this game can hold this Pokémon at all. The real counter refused what older games don't know.
fn check_fit(mon: &Mon, game: Option<Game>) -> Result<(), String> {
    if mon.is_egg() {
        return Err("Eggs can't be traded at the counter.".into());
    }
    let Some(game) = game else { return Ok(()) };
    if game.generation() != mon.generation {
        return Err(format!("{} can't receive it: it belongs to other games.", game.name()));
    }
    let old = matches!(game, Game::Diamond | Game::Pearl);
    let bw = matches!(game, Game::Black | Game::White);
    let new_form = match mon.species() {
        479 | 487 | 492 => old && mon.form() > 0,
        641 | 642 | 645 | 646 => bw && mon.form() > 0,
        _ => false,
    };
    if new_form {
        return Err(format!("{} doesn't know this form.", game.name()));
    }
    let last_item = match game {
        Game::Diamond | Game::Pearl => 464,
        Game::Platinum => 467,
        Game::HeartGold | Game::SoulSilver => 536,
        Game::Black | Game::White => 626,
        Game::Black2 | Game::White2 => 638,
    };
    if mon.item() > last_item || old && mon.item() == 112 {
        return Err(format!("{} doesn't know the item it holds.", game.name()));
    }
    Ok(())
}

impl State {
    /// Must succeed before the game hears that something is done.
    fn save(&self) -> Result<(), String> {
        let Some(folder) = &self.folder else { return Ok(()) };
        write_safely(&folder.join("trades.json"), &serde_json::to_vec_pretty(&self.notes).unwrap())
    }

    fn desk(&mut self, key: &str) -> &mut Desk {
        self.notes.desks.entry(key.into()).or_default()
    }

    fn plan(&self, generation: Generation) -> Plan {
        self.notes.plans.get(&generation.into()).cloned().unwrap_or(Plan::Swap { send: None })
    }

    /// Decides what waits for a game that asks. `Err` explains why nothing does.
    fn decide(&self, key: &str, dialect: &Dialect) -> Result<(Mon, Answer), String> {
        let desk = &self.notes.desks[key];
        let offer = desk.offer.as_ref().ok_or("")?;
        let mut record = URL_SAFE.decode(&offer.record).map_err(|e| e.to_string())?;
        let offered = Mon::from_wire(dialect.generation, &record)?;
        let in_box = |id: &String| Some((self.pokemon.get(id)?.clone(), Some(id.clone())));
        let (mon, pokemon, evolving) = match self.plan(dialect.generation) {
            Plan::Swap { send } => {
                let (mon, id) = send.as_ref().and_then(in_box).ok_or("nobody chosen to send back yet")?;
                (mon, id, false)
            }
            Plan::Evolve => {
                // Two of the same can't be told apart by the game, and nothing would evolve.
                let owed = desk.owed.iter().find_map(|id| in_box(id).filter(|(m, _)| m.individual().0 != offered.individual().0));
                match owed {
                    Some((mon, id)) => (mon, id, true),
                    None if offered.is_stand_in() => return Err("no Pokémon is waiting to evolve".into()),
                    None => {
                        let species = match (offered.evolution(), offered.species(), dialect.generation) {
                            (Evolution::Ready { .. }, 588, _) => 616,
                            (Evolution::Ready { .. }, 616, _) => 588,
                            (Evolution::Ready { .. }, 399, Generation::Four) => 19,
                            (Evolution::Ready { .. }, _, Generation::Four) => 399,
                            (Evolution::Ready { .. }, ..) => 504,
                            (Evolution::No, ..) => return Err("this Pokémon doesn't evolve by trading".into()),
                            (Evolution::Needs { .. }, ..) => return Err("it must hold the right item to evolve".into()),
                            (Evolution::Blocked { .. }, ..) => return Err("its Everstone stops it from evolving".into()),
                        };
                        let at = dialect.version_at();
                        (Mon::stand_in(dialect.generation, species, record[at + 1].max(1), record[at]), None, true)
                    }
                }
            }
        };
        check_fit(&mon, desk.game)?;
        // As if another player had answered: their Pokémon and name on the player's own slip.
        record[..TRADED].copy_from_slice(&mon.to_wire());
        record[EXCHANGED_AT..EXCHANGED_AT + 8].copy_from_slice(&now());
        record[dialect.name_at()..dialect.name_at() + 16].copy_from_slice(&name_bytes(dialect.generation, "POST", 8));
        record[dialect.exchanged_at()] = 1;
        Ok((mon, Answer { record: URL_SAFE.encode(record), pokemon, evolving }))
    }
}

fn describe(mon: &Mon) -> String {
    format!("#{}", mon.species())
}

impl Counter {
    fn with(folder: Option<PathBuf>, pokemon: PokemonBox, notes: Option<Notes>) -> Self {
        let notes = notes.unwrap_or(Notes { plans: BTreeMap::new(), desks: BTreeMap::new() });
        Counter(Arc::new(Mutex::new(State { folder, pokemon, notes, sessions: VecDeque::new() })))
    }

    pub fn open(folder: impl Into<PathBuf>) -> Result<Counter, String> {
        let folder = folder.into();
        let pokemon = PokemonBox::open(folder.join("box"))?;
        let notes = match std::fs::read(folder.join("trades.json")) {
            Ok(data) => Some(serde_json::from_slice(&data).map_err(|e| format!("trades.json can't be read: {e}"))?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(format!("trades.json can't be read: {e}")),
        };
        Ok(Self::with(Some(folder), pokemon, notes))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    pub fn view(&self) -> CounterView {
        let state = self.state();
        let read = |generation, record: &str| Some(Mon::from_wire(generation, &URL_SAFE.decode(record).ok()?).ok()?.view());
        let desks = state.notes.desks.iter().map(|(key, desk)| {
            let generation = if key.starts_with('5') { Generation::Five } else { Generation::Four };
            let offer = desk.offer.as_ref();
            DeskView {
                generation,
                game: desk.game.map(|g| g.name().into()),
                offered: offer.and_then(|o| read(generation, &o.record)),
                waiting: offer.and_then(|o| read(generation, &o.answer.as_ref()?.record)),
                owed: desk.owed.clone(),
            }
        });
        CounterView {
            plans: [Generation::Four, Generation::Five].map(|g| (g.into(), state.plan(g))).into(),
            desks: desks.collect(),
            pokemon: state.pokemon.list(),
        }
    }

    pub fn set_plan(&self, generation: Generation, plan: Plan) -> Result<(), String> {
        let mut state = self.state();
        if let Plan::Swap { send: Some(id) } = &plan {
            let mon = state.pokemon.get(id).ok_or("That Pokémon isn't in the box any more.")?;
            if mon.generation != generation {
                return Err("That Pokémon belongs to other games.".into());
            }
            check_fit(mon, None)?;
        }
        state.notes.plans.insert(generation.into(), plan);
        state.save()
    }

    pub fn import(&self, paths: &[PathBuf]) -> Result<crate::library::ImportReport, String> {
        self.state().pokemon.import(paths)
    }

    /// One of the player's Pokémon as an ordinary file: its contents and extension.
    pub fn file(&self, id: &str) -> Option<(Vec<u8>, &'static str)> {
        self.state().pokemon.get(id).map(|m| (m.to_file().to_vec(), m.extension()))
    }

    pub fn remove(&self, id: &str) -> Result<(), String> {
        let mut state = self.state();
        let busy = state.notes.desks.values().any(|d| {
            let offer = d.offer.as_ref();
            d.owed.iter().any(|o| o == id)
                || offer.is_some_and(|o| o.pokemon.as_deref() == Some(id))
                || offer.and_then(|o| o.answer.as_ref()).is_some_and(|a| a.pokemon.as_deref() == Some(id))
        });
        if busy {
            return Err("This Pokémon is in the middle of a trade.".into());
        }
        state.pokemon.remove(id)?;
        for plan in state.notes.plans.values_mut() {
            if matches!(plan, Plan::Swap { send: Some(chosen) } if chosen == id) {
                *plan = Plan::Swap { send: None };
            }
        }
        state.save()
    }

    /// Answers a request to the trading server, or `None` if it is for something else.
    pub(crate) fn respond(&self, target: &str) -> Option<(Response, Option<Step>)> {
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let (dialect, page) = match (path.strip_prefix("/pokemondpds/"), path.strip_prefix("/syachi2ds/web/")) {
            (Some(page), _) => (&GEN_4, page),
            (_, Some(page)) => (&GEN_5, page),
            _ => return None,
        };
        let fields: HashMap<&str, &str> = query.split('&').filter_map(|f| f.split_once('=')).collect();
        let bad = || {
            let detail = "the game's question couldn't be read".to_string();
            Some((Response::failed("400 Bad Request"), Some(Step { kind: StepKind::Trade, ok: false, detail, game: None })))
        };
        let Some(profile) = fields.get("pid").and_then(|p| p.parse::<i32>().ok()) else { return bad() };
        let mut state = self.state();

        let (Some(hash), Some(data)) = (fields.get("hash"), fields.get("data")) else {
            // First it asks for a random text to prove itself with.
            let token = random_text(32);
            let expected: String = Sha1::digest(format!("{}{token}", dialect.salt)).iter().map(|b| format!("{b:02x}")).collect();
            state.sessions.push_back((expected, profile));
            if state.sessions.len() > 200 {
                state.sessions.pop_front();
            }
            return Some((Response::ok("text/plain", token), None));
        };
        let Some(at) = state.sessions.iter().position(|(h, p)| h == hash && *p == profile) else { return bad() };
        state.sessions.remove(at);
        let data = data.replace("%3D", "=").replace("%3d", "=").replace("%2D", "-").replace("%5F", "_");
        let Some(payload) = dialect.unwrap(&data, profile) else { return bad() };

        let (kind, ok, detail, body) = match state.serve(dialect, page, profile, &payload) {
            Ok(answer) => answer,
            // Better no answer than a wrong one: the game says there is a problem and keeps its Pokémon.
            Err(why) => return Some((Response::failed("500 Internal Server Error"), Some(state.step(dialect, profile, StepKind::Trade, false, why)))),
        };
        let step = kind.map(|kind| state.step(dialect, profile, kind, ok, detail));
        Some((Response::ok("text/plain", dialect.wrap(body)), step))
    }
}

type Served = (Option<StepKind>, bool, String, Vec<u8>);

impl State {
    fn step(&self, dialect: &Dialect, profile: i32, kind: StepKind, ok: bool, detail: String) -> Step {
        let game = self.notes.desks.get(&key(dialect, profile)).and_then(|d| d.game);
        Step { kind, ok, detail, game: game.map(|g| g.prefix().to_string()) }
    }

    fn serve(&mut self, dialect: &Dialect, page: &str, profile: i32, payload: &[u8]) -> Result<Served, String> {
        let key = key(dialect, profile);
        let code = |n: u16| n.to_le_bytes().to_vec();
        let quiet = |n: u16| Ok((None, true, String::new(), code(n)));
        let say = |kind, ok, detail: String, n: u16| Ok((Some(kind), ok, detail, code(n)));
        let raw = |record: &str| URL_SAFE.decode(record).map_err(|e| e.to_string());
        match page {
            "common/setProfile.asp" => Ok((None, true, String::new(), vec![0; 8])),
            "worldexchange/info.asp" => say(StepKind::TradeOpen, true, String::new(), say::DONE),

            "worldexchange/post.asp" => {
                let record = payload.get(..dialect.record).ok_or("the offer is too short")?;
                if self.desk(&key).offer.is_some() {
                    return say(StepKind::Trade, false, "something of this game is still at the counter".into(), say::ALREADY_THERE);
                }
                let mon = match Mon::from_wire(dialect.generation, record) {
                    Ok(mon) if mon.species() == u16_at(record, SPECIES) && !mon.is_egg() => mon,
                    _ => return say(StepKind::Trade, false, "the Pokémon arrived damaged".into(), say::REFUSED),
                };
                let mut record = record.to_vec();
                record[PROFILE..PROFILE + 4].copy_from_slice(&profile.to_le_bytes());
                record[dialect.exchanged_at()] = 0;
                let game = Game::from_version(record[dialect.version_at()]).filter(|g| g.generation() == dialect.generation);
                let from = game.map(|g| g.name().to_string()).unwrap_or_default();
                // Saved now already: from here on, the game may forget it at any moment.
                let pokemon = if mon.is_stand_in() { None } else { Some(self.pokemon.put(mon, &from)?) };
                if let Some(id) = &pokemon {
                    self.pokemon.set_here(id, false)?;
                }
                let desk = self.desk(&key);
                desk.game = game.or(desk.game);
                desk.announced = Some(Offer { record: URL_SAFE.encode(record), pokemon, answer: None });
                quiet(say::DONE)
            }
            "worldexchange/post_finish.asp" => {
                let Some(offer) = self.desk(&key).announced.take() else { return quiet(say::GONE) };
                let detail = describe(&Mon::from_wire(dialect.generation, &raw(&offer.record)?)?);
                if let Some(id) = &offer.pokemon {
                    self.pokemon.set_here(id, true)?;
                }
                self.desk(&key).offer = Some(offer);
                self.save()?;
                say(StepKind::TradeOffer, true, detail, say::DONE)
            }

            "worldexchange/result.asp" => {
                let Some(offer) = &self.desk(&key).offer else { return quiet(say::NOTHING_THERE) };
                if let Some(answer) = &offer.answer {
                    let record = raw(&answer.record)?;
                    let detail = describe(&Mon::from_wire(dialect.generation, &record)?);
                    return Ok((Some(StepKind::TradeAnswer), true, detail, record));
                }
                match self.decide(&key, dialect) {
                    Ok((mon, answer)) => {
                        let record = raw(&answer.record)?;
                        self.desk(&key).offer.as_mut().unwrap().answer = Some(answer);
                        self.save()?;
                        Ok((Some(StepKind::TradeAnswer), true, describe(&mon), record))
                    }
                    Err(why) => say(StepKind::TradeWait, true, why, say::STILL_THERE),
                }
            }
            "worldexchange/get.asp" => match &self.desk(&key).offer {
                None => quiet(say::NOTHING_THERE),
                Some(offer) => Ok((None, true, String::new(), raw(offer.answer.as_ref().map_or(&offer.record, |a| &a.record))?)),
            },

            "worldexchange/delete.asp" => {
                let Some(Offer { pokemon, answer: Some(answer), .. }) = self.desk(&key).offer.clone() else {
                    return quiet(if dialect.generation == Generation::Four { 3 } else { say::NOTHING_THERE });
                };
                let detail = describe(&Mon::from_wire(dialect.generation, &raw(&answer.record)?)?);
                let desk = self.desk(&key);
                desk.offer = None;
                if let Some(gone) = &answer.pokemon {
                    desk.owed.retain(|id| id != gone);
                }
                if answer.evolving {
                    desk.owed.extend(pokemon);
                }
                if let Some(gone) = &answer.pokemon {
                    for plan in self.notes.plans.values_mut() {
                        if matches!(plan, Plan::Swap { send: Some(id) } if id == gone) {
                            *plan = Plan::Swap { send: None };
                        }
                    }
                }
                self.save()?;
                if let Some(gone) = &answer.pokemon {
                    self.pokemon.set_here(gone, false)?;
                }
                say(StepKind::TradeDone, true, detail, say::DONE)
            }
            "worldexchange/return.asp" => {
                let Some(Offer { pokemon, answer: None, record }) = self.desk(&key).offer.clone() else {
                    return quiet(say::GONE);
                };
                self.desk(&key).offer = None;
                self.save()?;
                if let Some(id) = pokemon {
                    self.pokemon.set_here(&id, false)?;
                }
                say(StepKind::TradeBack, true, describe(&Mon::from_wire(dialect.generation, &raw(&record)?)?), say::DONE)
            }

            // There are no other players: everything goes through offering.
            "worldexchange/search.asp" => {
                let nobody = if dialect.generation == Generation::Four { vec![] } else { code(say::DONE) };
                Ok((Some(StepKind::TradeSearch), true, String::new(), nobody))
            }
            "worldexchange/exchange.asp" | "worldexchange/exchange_finish.asp" => quiet(say::GONE),
            other => Err(format!("this part of the game's online features isn't there: {other}")),
        }
    }
}

fn key(dialect: &Dialect, profile: i32) -> String {
    format!("{}-{profile}", u8::from(dialect.generation))
}

/// Gen 5 games have a Pokémon looked over before they offer it. They don't check the signature of the answer.
pub(crate) fn look_over(body: &[u8]) -> Vec<u8> {
    let after_token = body.iter().position(|b| *b == 0).map_or(body.len(), |at| at + 1);
    let kind = body.get(after_token..after_token + 2).map_or(u16::MAX, |b| u16_at(b, 0));
    let count = if matches!(kind, 0 | 0x100) { (body.len() - after_token - 2) / 220 } else { 6 };
    vec![0; 1 + 4 * count + 128]
}
