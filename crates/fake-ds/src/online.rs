//! The online login and the trading counter, from the console's side: written after the games' own order of steps.
use crate::{connect, field, text, FakeDs, Result};
use md5::{Digest, Md5};
use sha1::Sha1;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::time::Duration;

/// The parts of a save that matter online.
#[derive(Clone, Debug, Default)]
pub struct Save {
    /// Given at the first login; a different one later is an error.
    pub profile: Option<i32>,
    /// The Pokémon this game believes to be at the counter.
    pub deposited: Option<Vec<u8>>,
}

/// What a visit to the counter showed.
#[derive(Debug, PartialEq)]
pub enum Visit {
    /// Nothing there, and nothing expected.
    Empty,
    /// Its own is still there.
    StillThere,
    /// A Pokémon was received (unscrambled the way it came: 236 bytes).
    Received { pokemon: Vec<u8>, evolves_if_it_can: bool },
    /// The game thought something was there but it isn't: it uses its own copy.
    OwnCopyBack(Vec<u8>),
}

fn hex(bytes: impl AsRef<[u8]>) -> String {
    bytes.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

fn md5_text(parts: &[&str]) -> String {
    hex(Md5::digest(parts.concat()))
}

impl FakeDs {
    fn is_gen_5(&self) -> bool {
        self.game_code.starts_with("IR")
    }

    /// The first time, a game logs in, writes a name into its profile, waits until it can read it there, and logs in
    /// again. After that, one login is enough.
    pub fn go_online(&self, save: &mut Save) -> Result<()> {
        if save.profile.is_none() {
            let (mut line, profile) = self.meet(save)?;
            if value(&profile_of(&mut line, profile)?, "lastname").is_none() {
                let update = format!("\\updatepro\\\\sesskey\\1\\lastname\\{}\\partnerid\\11\\final\\", self.brand);
                line.write_all(update.as_bytes()).map_err(text)?;
            }
            if value(&profile_of(&mut line, profile)?, "lastname").as_ref() != Some(&self.brand) {
                return Err("the game waits forever: its name isn't in its profile".into());
            }
            line.write_all(b"\\logout\\\\sesskey\\1\\final\\").map_err(text)?;
            save.profile = Some(profile);
        }
        let (mut line, profile) = self.meet(save)?;
        if value(&profile_of(&mut line, profile)?, "lastname").as_ref() != Some(&self.brand) {
            return Err("the profile belongs to another game".into());
        }
        line.write_all(b"\\status\\1\\sesskey\\1\\statstring\\\\locstring\\\\final\\").map_err(text)?;
        self.sign_up()?;
        self.look_for_friends(profile)
    }

    /// Tells the master server that this game is there to play with.
    fn sign_up(&self) -> Result<()> {
        let name = if self.is_gen_5() { "syachi2ds" } else { "pokemondpds" };
        let at = SocketAddr::new(self.lookup(&format!("{name}.master.gs.nintendowifi.net"))?, self.available_port);
        let socket = UdpSocket::bind("0.0.0.0:0").map_err(text)?;
        socket.set_read_timeout(Some(Duration::from_secs(5))).map_err(text)?;
        let ask = |question: Vec<u8>| -> Result<Vec<u8>> {
            socket.send_to(&question, at).map_err(text)?;
            let mut reply = [0u8; 256];
            let n = socket.recv(&mut reply).map_err(|e| format!("the master server is silent: {e}"))?;
            Ok(reply[..n].to_vec())
        };
        let challenge = ask([b"\x03abcdgamename\0", name.as_bytes(), b"\0\0\0\0"].concat())?;
        if !challenge.starts_with(b"\xFE\xFD\x01abcd") || challenge.last() != Some(&0) {
            return Err("the master server didn't ask for a proof".into());
        }
        match ask(b"\x01abcdproof\0".to_vec())? == b"\xFE\xFD\x0Aabcd" {
            true => Ok(()),
            false => Err("the master server didn't accept the proof".into()),
        }
    }

    /// Looks up the friends in the save. Without an answer, the game gives up.
    fn look_for_friends(&self, profile: i32) -> Result<()> {
        let mut line = connect(SocketAddr::new(self.lookup("gpsp.gs.nintendowifi.net")?, self.search_port))?;
        let question = format!("\\otherslist\\\\sesskey\\1\\profileid\\{profile}\\numopids\\0\\opids\\\\namespaceid\\16\\final\\");
        line.write_all(question.as_bytes()).map_err(text)?;
        let answer = listen(&mut line)?;
        match answer.starts_with("\\otherslist\\") && answer.ends_with("\\oldone\\\\final\\") {
            true => Ok(()),
            false => Err(format!("strange list of friends: {answer}")),
        }
    }

    /// Checks that the service is up, logs in on the web and then to the friends server.
    fn meet(&self, save: &Save) -> Result<(TcpStream, i32)> {
        let name = if self.is_gen_5() { "syachi2ds" } else { "pokemondpds" };
        let at = SocketAddr::new(self.lookup(&format!("{name}.available.gs.nintendowifi.net"))?, self.available_port);
        let socket = UdpSocket::bind("0.0.0.0:0").map_err(text)?;
        socket.set_read_timeout(Some(Duration::from_secs(5))).map_err(text)?;
        socket.send_to(&[&[9, 0, 0, 0, 0][..], name.as_bytes(), &[0]].concat(), at).map_err(text)?;
        let mut reply = [0u8; 64];
        let n = socket.recv(&mut reply).map_err(|e| format!("61002, is the service there? {e}"))?;
        if reply[..n] != [0xFE, 0xFD, 9, 0, 0, 0, 0] {
            return Err("61002: the service has ended".into());
        }

        let brand = format!("{}{}", if self.is_gen_5() { "IRAJ" } else { "ADAJ" }, self.brand);
        self.login(&[("action", "acctcreate"), ("userid", USER)], "002")?;
        let web = self.login(&[("action", "login"), ("userid", USER), ("gsbrcd", &brand)], "001")?;
        let challenge = field(&web, "challenge").ok_or("no challenge")?;
        let token = field(&web, "token").ok_or("no token")?;

        let at = SocketAddr::new(self.lookup("gpcm.gs.nintendowifi.net")?, self.presence_port);
        let mut line = connect(at)?;
        let hello = listen(&mut line)?;
        let theirs = value(&hello, "challenge").ok_or("no greeting")?;
        let mine = "abcdefghijklmnopqrstuvwxyz012345";
        let secret = md5_text(&[&challenge]);
        let blank = " ".repeat(48);
        let proof = |a: &str, b: &str| md5_text(&[&secret, &blank, &token, a, b, &secret]);
        let message = format!(
            "\\login\\\\challenge\\{mine}\\authtoken\\{token}\\partnerid\\11\\response\\{}\\firewall\\1\\port\\0\
             \\productid\\10727\\gamename\\{name}\\namespaceid\\16\\sdkrevision\\3\\id\\1\\final\\",
            proof(mine, &theirs)
        );
        line.write_all(message.as_bytes()).map_err(text)?;
        let welcome = listen(&mut line)?;
        if !welcome.starts_with("\\lc\\2\\") || value(&welcome, "proof") != Some(proof(&theirs, mine)) {
            return Err(format!("login refused: {welcome}"));
        }
        let profile: i32 = value(&welcome, "profileid").and_then(|p| p.parse().ok()).ok_or("no profile number")?;
        if save.profile.is_some_and(|known| known != profile) {
            return Err("60000: the profile number isn't the one in the save".into());
        }
        Ok((line, profile))
    }

    /// One question to the counter: first a token, then the question itself.
    pub fn counter(&self, save: &Save, page: &str, payload: &[u8]) -> Result<Vec<u8>> {
        let gen_5 = self.is_gen_5();
        let (folder, salt, mask) = match gen_5 {
            false => ("pokemondpds", "sAdeqWo3voLeC5r16DYv", 0x4A3B2C1Du32),
            true => ("syachi2ds/web", "HZEdGCzcGGLvguqUEKQN", 0x2DB842B2),
        };
        let profile = save.profile.ok_or("not logged in yet")?;
        let path = format!("/{folder}/{page}?pid={profile}");
        let token = String::from_utf8(self.get(&path)?).map_err(text)?;
        if token.len() != 32 {
            return Err(format!("strange token {token:?}"));
        }
        let mut plain = profile.to_le_bytes().to_vec();
        if gen_5 {
            plain.extend((payload.len() as u32).to_le_bytes());
        }
        plain.extend(payload);
        let sum: u32 = plain.iter().map(|b| *b as u32).sum();
        if !gen_5 {
            let mut state = u64::from(sum | sum << 16);
            for byte in &mut plain {
                state = (state * 0x45 + 0x1111) % 0x8000_0000;
                *byte ^= (state >> 16) as u8;
            }
        }
        let data = untidy(url_base64(&[&(sum ^ mask).to_be_bytes()[..], &plain].concat()));
        let hash = hex(Sha1::digest(format!("{salt}{token}")));
        let mut answer = self.get(&format!("{path}&hash={hash}&data={data}"))?;
        if gen_5 {
            let seal = answer.split_off(answer.len().checked_sub(40).ok_or("the answer isn't sealed")?);
            if seal != hex(Sha1::digest(format!("{salt}{}{salt}", url_base64(&answer)))).into_bytes() {
                return Err("the answer's seal is wrong".into());
            }
        }
        Ok(answer)
    }

    fn get(&self, path: &str) -> Result<Vec<u8>> {
        let host = "gamestats2.gs.nintendowifi.net";
        let at = SocketAddr::new(self.lookup(host)?, self.http_port);
        let (head, body) = self.http(at, "GET", host, path, &[])?;
        if head.starts_with("HTTP/1.0 200") { Ok(body) } else { Err(head) }
    }

    fn code(&self, save: &Save, page: &str, payload: &[u8]) -> Result<u16> {
        let answer = self.counter(save, page, payload)?;
        <[u8; 2]>::try_from(&answer[..]).map(u16::from_le_bytes).map_err(|_| format!("{page} answered {} bytes", answer.len()))
    }

    fn record_size(&self) -> usize {
        if self.is_gen_5() { 296 } else { 292 }
    }

    /// Goes in and looks what is at the counter, as the game does every time. Saves like the game: it takes a
    /// Pokémon, writes half the save, tells the server, and writes the other half.
    pub fn visit(&self, save: &mut Save) -> Result<Visit> {
        if self.code(save, "worldexchange/info.asp", &[])? != 1 {
            return Err("the counter is closed".into());
        }
        if self.counter(save, "common/setProfile.asp", &[7; 100])? != [0; 8] {
            return Err("the counter doesn't want this trainer's profile".into());
        }
        let answer = self.counter(save, "worldexchange/result.asp", &[])?;
        match answer[..] {
            [5, 0] => Ok(match save.deposited.take() {
                None => Visit::Empty,
                Some(own) => Visit::OwnCopyBack(own),
            }),
            [4, 0] => Ok(Visit::StillThere),
            _ if answer.len() == self.record_size() => {
                if answer[if self.is_gen_5() { 0x123 } else { 0x121 }] == 0 {
                    return Err("the counter handed out something that wasn't traded".into());
                }
                let pokemon = answer[..236].to_vec();
                let own = save.deposited.take();
                let status = self.code(save, "worldexchange/delete.asp", &[])?;
                if status != 1 {
                    return Err(format!("the counter didn't accept the receipt: {status}"));
                }
                // The game compares species and personality; the first is inside the scrambled part, so let the test
                // look at that. Here: the same individual never evolves.
                let evolves_if_it_can = own.is_some_and(|o| o[..4] != pokemon[..4] || o[8..136] != pokemon[8..136]);
                Ok(Visit::Received { pokemon, evolves_if_it_can })
            }
            _ => Err(format!("the counter answered {} bytes", answer.len())),
        }
    }

    /// `pokemon` is 236 bytes, scrambled as in the save; `species` and `level` go on the slip.
    pub fn deposit(&self, save: &mut Save, pokemon: &[u8], species: u16, level: u8, version: u8) -> Result<()> {
        self.announce(save, pokemon, species, level, version)?;
        // The game writes half its save here: from now on the Pokémon is gone from the party.
        save.deposited = Some(pokemon.to_vec());
        match self.code(save, "worldexchange/post_finish.asp", &[0; 8])? {
            1 => Ok(()),
            other => Err(format!("the counter answered {other} at the end of the offer")),
        }
    }

    /// Only the first half of an offer, as if the console was switched off after it.
    pub fn announce(&self, save: &Save, pokemon: &[u8], species: u16, level: u8, version: u8) -> Result<()> {
        let gen_5 = self.is_gen_5();
        if gen_5 {
            let form = [&b"NDStoken\0"[..], &[0, 1], &pokemon[..220]].concat();
            let (head, body) = self.https_raw("pkvldtprod.nintendo.co.jp", "/pokemon/validate", &form)?;
            if !head.starts_with("HTTP/1.0 200") || body.len() != 1 + 4 + 128 || body[0] != 0 {
                return Err(format!("the Pokémon was found to be invalid: {head}"));
            }
        }
        let mut record = pokemon.to_vec();
        record.extend(species.to_le_bytes());
        record.extend([1, level, 25, 0, 3, 0, 0, 0, 0]);
        record.resize(self.record_size(), 0);
        let (name, at) = if gen_5 { (0x110, 0x124) } else { (0x10C, 0x122) };
        record[name..name + 4].copy_from_slice(&[0x2B, 1, 0xFF, 0xFF]);
        record[at] = version;
        record[at + 1] = 2;
        if gen_5 {
            record.resize(432, 9);
        }
        match self.code(save, "worldexchange/post.asp", &record)? {
            1 => Ok(()),
            other => Err(format!("the counter refused the offer: {other}")),
        }
    }

    pub fn take_back(&self, save: &mut Save) -> Result<Vec<u8>> {
        let record = self.counter(save, "worldexchange/get.asp", &[])?;
        if record.len() != self.record_size() {
            return Err(format!("the counter answered {} bytes", record.len()));
        }
        save.deposited = None;
        match self.code(save, "worldexchange/return.asp", &[])? {
            1 => Ok(record[..236].to_vec()),
            other => Err(format!("the counter answered {other}")),
        }
    }
}

pub(crate) const USER: &str = "4918075138361";

/// Real games leave rubbish in the unused bits of the last letter.
fn untidy(text: String) -> String {
    let letters = text.trim_end_matches('=');
    let spare = [0, 0, 15, 3][letters.len() % 4];
    let last = letters.chars().last().unwrap_or('A');
    const ALL: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let changed = ALL.as_bytes()[ALL.find(last).unwrap_or(0) | spare] as char;
    format!("{}{changed}{}", &letters[..letters.len().saturating_sub(1)], &text[letters.len()..])
}

fn url_base64(data: &[u8]) -> String {
    use base64::{engine::general_purpose::STANDARD, Engine};
    STANDARD.encode(data).replace('+', "-").replace('/', "_")
}

fn profile_of(line: &mut TcpStream, profile: i32) -> Result<String> {
    line.write_all(format!("\\getprofile\\\\sesskey\\1\\profileid\\{profile}\\id\\2\\final\\").as_bytes()).map_err(text)?;
    let info = listen(line)?;
    if !info.starts_with("\\pi\\") || value(&info, "profileid") != Some(profile.to_string()) {
        return Err(format!("no profile: {info}"));
    }
    Ok(info)
}

fn listen(line: &mut TcpStream) -> Result<String> {
    let mut all = Vec::new();
    let mut byte = [0];
    while !all.ends_with(b"\\final\\") {
        if line.read(&mut byte).map_err(text)? == 0 {
            return Err("the friends server hung up".into());
        }
        all.push(byte[0]);
    }
    String::from_utf8(all).map_err(text)
}

fn value(message: &str, name: &str) -> Option<String> {
    let parts: Vec<&str> = message.trim_start_matches('\\').split('\\').collect();
    parts.chunks(2).find(|p| p[0] == name).map(|p| p[1].to_string())
}
