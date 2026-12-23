//! What Nintendo's servers used to answer: the connection test, the login and the gift download. Trading is in `trade`.
//! Pure request-in, response-out; sockets live in `server`.
use crate::form;
use crate::game::{GameCode, Generation};
use crate::gift::Gift;
use crate::presence::Logins;
use crate::trade::{look_over, Counter};
use chrono::Utc;
use rand::{distr::Alphanumeric, RngExt};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

const DOWNLOAD_HOST: &str = "dls1.nintendowifi.net";

/// Everything the server works with. Clones share the same things.
#[derive(Clone, Default)]
pub struct PostOffice {
    pub shelf: GiftShelf,
    pub logins: Logins,
    pub counter: Counter,
}

/// Which gift each cartridge is offered. Can change while the server runs.
#[derive(Clone, Default)]
pub struct GiftShelf(Arc<RwLock<HashMap<GameCode, Gift>>>);

impl GiftShelf {
    pub fn offer(&self, code: GameCode, gift: Gift) -> Result<(), String> {
        if !gift.fits(code) {
            let games: Vec<_> = gift.games.iter().map(|g| g.name()).collect();
            return Err(format!("This gift is for {}, not {}.", games.join(", "), code.game.name()));
        }
        self.0.write().unwrap().insert(code, gift);
        Ok(())
    }
    pub fn withdraw(&self, code: GameCode) {
        self.0.write().unwrap().remove(&code);
    }
    pub fn get(&self, code: GameCode) -> Option<Gift> {
        self.0.read().unwrap().get(&code).cloned()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StepKind {
    Dns,
    ConnectionTest,
    Login,
    FindServer,
    GiftCount,
    GiftList,
    Download,
    /// The "who is online" login, with its profile number.
    Profile,
    /// One message of that login. Only for the diary.
    Online,
    TradeOpen,
    TradeSearch,
    /// A game's Pokémon arrived.
    TradeOffer,
    /// It waits: there is nothing to give for it.
    TradeWait,
    /// The game was shown what it gets.
    TradeAnswer,
    /// It has it, and saved.
    TradeDone,
    /// The game took its own back.
    TradeBack,
    /// Something about a trade went wrong.
    Trade,
    Unknown,
}

/// One thing a DS did, for the live view.
#[derive(Clone, Debug, Serialize)]
pub struct Step {
    pub kind: StepKind,
    pub ok: bool,
    pub detail: String,
    pub game: Option<String>,
}

pub struct Request {
    pub method: String,
    pub path: String,
    pub body: Vec<u8>,
}

pub struct Response {
    status: &'static str,
    content_type: &'static str,
    extra: &'static str,
    pub body: Vec<u8>,
}

impl Response {
    pub(crate) fn ok(content_type: &'static str, body: impl Into<Vec<u8>>) -> Self {
        Response { status: "200 OK", content_type, extra: "", body: body.into() }
    }
    pub(crate) fn failed(status: &'static str) -> Self {
        Response { status, ..Response::ok("text/plain", "") }
    }
    /// DS games want HTTP/1.0 answers.
    pub fn to_bytes(&self) -> Vec<u8> {
        let head = format!(
            "HTTP/1.0 {}\r\nDate: {}\r\nContent-Type: {}\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n",
            self.status,
            Utc::now().format("%a, %d %b %Y %H:%M:%S GMT"),
            self.content_type,
            self.extra,
            self.body.len()
        );
        [head.as_bytes(), &self.body].concat()
    }
}

pub(crate) fn random_text(len: usize) -> String {
    rand::rng().sample_iter(Alphanumeric).take(len).map(char::from).collect()
}

/// The answer, and what to show for it (nothing, for the small questions in between).
pub fn respond(request: &Request, office: &PostOffice) -> (Response, Option<Step>) {
    if let Some(answer) = office.counter.respond(&request.path) {
        return answer;
    }
    if request.path == "/pokemon/validate" {
        return (Response::ok("text/plain", look_over(&request.body)), None);
    }
    let (response, step) = respond_basics(request, office);
    (response, Some(step))
}

fn respond_basics(request: &Request, office: &PostOffice) -> (Response, Step) {
    let path = request.path.split('?').next().unwrap_or_default();
    if request.method == "GET" {
        let mut response = Response::ok("text/html", "ok");
        response.extra = "X-Organization: Nintendo\r\n";
        return (response, Step { kind: StepKind::ConnectionTest, ok: true, detail: String::new(), game: None });
    }
    let fields = form::decode(&request.body);
    let field = |name: &str| fields.get(name).map(String::as_str).unwrap_or_default();
    // When downloading, Pearl says it is Diamond and HeartGold says it is SoulSilver; `rhgamecd` is the real cartridge.
    let cartridge = Some(field("rhgamecd")).filter(|c| !c.is_empty()).unwrap_or(field("gamecd"));
    let code = GameCode::parse(cartridge);
    let game = Some(cartridge.to_string()).filter(|g| !g.is_empty());
    let step = |kind, ok, detail: &str| Step { kind, ok, detail: detail.to_string(), game: game.clone() };

    match (path, field("action").to_ascii_lowercase().as_str()) {
        ("/ac", action) => {
            let now = Utc::now().format("%Y%m%d%H%M%S").to_string();
            let token = format!("NDS{}", random_text(80));
            let challenge = random_text(8);
            // A console without a number yet gets one; it keeps it forever.
            let new_user = format!("{:013}", rand::rng().random_range(1_000_000_000u64..4_000_000_000_000));
            let user = Some(field("userid")).filter(|u| !u.is_empty()).unwrap_or(&new_user);
            let (pairs, step) = match action {
                "acctcreate" => (vec![("returncd", "002"), ("userid", user)], step(StepKind::Login, true, "new Wi-Fi account")),
                "login" => {
                    office.logins.remember(&token, &challenge, |name| field(name).to_string());
                    (
                        vec![("returncd", "001"), ("locator", DOWNLOAD_HOST), ("challenge", &challenge), ("token", &token)],
                        step(StepKind::Login, true, ""),
                    )
                }
                "svcloc" if !matches!(field("svc"), "" | "9000" | "9001") => (
                    vec![("returncd", "007"), ("statusdata", "Y"), ("svchost", "n/a"), ("servicetoken", &token)],
                    step(StepKind::FindServer, true, ""),
                ),
                "svcloc" => (
                    vec![("returncd", "007"), ("statusdata", "Y"), ("svchost", DOWNLOAD_HOST), ("token", &token)],
                    step(StepKind::FindServer, true, ""),
                ),
                other => (vec![("returncd", "109")], step(StepKind::Unknown, false, &format!("unknown login action {other:?}"))),
            };
            let mut all = vec![("retry", if step.ok { "0" } else { "1" })];
            all.extend(pairs);
            all.push(("datetime", &now));
            (Response::ok("text/plain;charset=ISO-8859-1", form::encode(&all)), step)
        }
        // Is this nickname a rude word? Never.
        ("/pr", _) => {
            let fine = "0".repeat(field("words").split('\t').count());
            let answer = form::encode(&[("prwords", &fine), ("returncd", "000")]);
            (Response::ok("text/plain;charset=ISO-8859-1", answer), step(StepKind::Login, true, ""))
        }
        ("/download", action) => {
            let gen_5 = code.is_some_and(|c| c.game.generation() == Generation::Five);
            // Gen 5 also downloads music, Pokédex skins and tournaments this way: those aren't here.
            let wanted = field("attr1");
            let gift = code.filter(|_| !gen_5 || action != "list" || wanted.starts_with("MYSTERY")).and_then(|c| office.shelf.get(c));
            let nothing = match code {
                Some(c) => format!("no gift chosen for {} ({})", c.game.name(), c.language()),
                None => "this app doesn't know this game".to_string(),
            };
            let (title, name) = gift.as_ref().map(|g| (g.title.clone(), g.file_name())).unwrap_or((nothing, String::new()));
            let found = gift.is_some();
            match (action, &gift) {
                ("count", _) => {
                    (Response::ok("text/plain", if found { "1" } else { "0" }), step(StepKind::GiftCount, found, &title))
                }
                ("list", _) => {
                    // name, (unused), three attributes, size. An empty list is still one line break.
                    let line = gift.as_ref().zip(code).map(|(g, c)| {
                        // Gen 5 checks the attributes: "Mystery Gift, in this language", and the games it's for.
                        let bit = format!("{:X}", c.game.card_bit());
                        let (what, games) = if gen_5 { (wanted, bit.as_str()) } else { ("", "") };
                        format!("{name}\t\t{what}\t{games}\t\t{}\r\n", g.download(c).len())
                    });
                    // It asks for ten at a time; there is only ever one.
                    let line = line.filter(|_| matches!(field("offset"), "" | "0"));
                    (Response::ok("text/plain", line.unwrap_or("\r\n".into())), step(StepKind::GiftList, found, &title))
                }
                ("contents", Some(g)) if field("contents") == name => {
                    let file = code.map(|c| g.download(c)).unwrap_or_default();
                    (Response::ok("application/x-dsdl", file), step(StepKind::Download, true, &title))
                }
                ("contents", _) => {
                    (Response::failed("404 Not Found"), step(StepKind::Download, false, "asked for a gift that isn't on offer"))
                }
                _ => (Response::ok("text/plain", ""), step(StepKind::Unknown, false, "unknown download request")),
            }
        }
        _ => (Response::ok("text/plain", ""), step(StepKind::Unknown, false, &format!("unexpected request to {path}"))),
    }
}
