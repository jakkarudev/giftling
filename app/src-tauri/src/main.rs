#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod firewall;
mod pictures;

use event_core::trade::{Counter, CounterView, Plan};
use event_core::{cert::ServerIdentity, presence, Config, Contents, GameCode, Generation, GiftKind, Library, PostOffice, Server, Step};
use fake_ds::FakeDs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::{broadcast::error::RecvError, Mutex as AsyncMutex};

type Reply<T> = Result<T, String>;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    /// Game code to gift id.
    offers: BTreeMap<String, String>,
    certificate_password: String,
    /// Game code to Friend Code, for cartridges that were online before.
    friend_codes: BTreeMap<String, String>,
}

struct App {
    folder: PathBuf,
    library: Mutex<Library>,
    saved: Mutex<Saved>,
    office: PostOffice,
    server: AsyncMutex<Option<(Ipv4Addr, Server)>>,
}

#[derive(Serialize)]
struct GiftView {
    id: String,
    title: String,
    number: u16,
    kind: GiftKind,
    contents: Contents,
    generation: Generation,
    source: String,
    /// Every game code it can be offered to.
    codes: Vec<String>,
}

#[derive(Serialize)]
struct Network {
    name: String,
    ip: Ipv4Addr,
}

#[derive(Serialize)]
struct Snapshot {
    gifts: Vec<GiftView>,
    offers: BTreeMap<String, String>,
    networks: Vec<Network>,
    has_certificate: bool,
    serving_on: Option<Ipv4Addr>,
    warnings: Vec<String>,
    friend_codes: BTreeMap<String, String>,
    trades: CounterView,
    firewall: firewall::Firewall,
}

#[derive(Clone, Serialize)]
struct DsStep {
    from: String,
    practice: bool,
    #[serde(flatten)]
    step: Step,
}

impl App {
    fn certificate(&self) -> PathBuf {
        self.folder.join("wii-certificate.p12")
    }

    fn save(&self, saved: &Saved) -> Reply<()> {
        let text = serde_json::to_vec_pretty(saved).map_err(|e| e.to_string())?;
        let new = self.folder.join("settings.json.new");
        fs::write(&new, text)
            .and_then(|_| fs::rename(&new, self.folder.join("settings.json")))
            .map_err(|e| format!("Can't save your choice: {e}"))
    }

    /// Puts the saved choices on the shelf, forgetting any whose gift is gone.
    fn restore_offers(&self) {
        let library = self.library.lock().unwrap();
        self.saved.lock().unwrap().offers.retain(|code, id| {
            let (Some(code), Some(shelved)) = (GameCode::parse(code), library.get(id)) else { return false };
            self.office.shelf.offer(code, shelved.gift.clone()).is_ok()
        });
    }
}

fn share_friend_codes(office: &PostOffice, codes: &BTreeMap<String, String>) {
    office.logins.set_known(codes.iter().filter_map(|(code, text)| {
        let code = GameCode::parse(code)?;
        Some((code, presence::read_friend_code(text, code).ok()?))
    }));
}

fn networks() -> Vec<Network> {
    // "Connecting" a UDP socket sends nothing; it only shows which network the computer would use.
    let main = std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| s.connect("192.0.2.1:9").and_then(|_| s.local_addr()))
        .map(|a| a.ip())
        .ok();
    let mut found: Vec<Network> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match i.ip() {
            IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_link_local() => Some(Network { name: i.name, ip }),
            _ => None,
        })
        .collect();
    found.sort_by_key(|n| Some(IpAddr::V4(n.ip)) != main);
    found
}

#[tauri::command]
async fn snapshot(app: State<'_, App>) -> Reply<Snapshot> {
    let running = app.server.lock().await.as_ref().map(|(ip, server)| (*ip, server.warnings.clone()));
    let (serving_on, warnings) = running.map_or((None, vec![]), |(ip, w)| (Some(ip), w));
    let library = app.library.lock().unwrap();
    let codes: Vec<GameCode> = GameCode::all().collect();
    let mut gifts: Vec<GiftView> = library
        .all()
        .map(|s| GiftView {
            id: s.id.clone(),
            title: s.gift.title.clone(),
            number: s.gift.card_id,
            kind: s.gift.kind,
            contents: s.gift.contents.clone(),
            generation: s.gift.generation,
            source: s.source.clone(),
            codes: codes.iter().filter(|c| s.suits(**c)).map(|c| c.to_string()).collect(),
        })
        .collect();
    gifts.sort_by(|a, b| (a.number, &a.source).cmp(&(b.number, &b.source)));
    drop(library);
    let (offers, friend_codes) = {
        let saved = app.saved.lock().unwrap();
        (saved.offers.clone(), saved.friend_codes.clone())
    };
    Ok(Snapshot {
        gifts,
        offers,
        networks: networks(),
        has_certificate: app.certificate().exists(),
        serving_on,
        warnings,
        friend_codes,
        trades: app.office.counter.view(),
        firewall: firewall::status(),
    })
}

#[tauri::command]
async fn import_gifts(app: State<'_, App>, paths: Vec<PathBuf>) -> Reply<event_core::library::ImportReport> {
    app.library.lock().unwrap().import(&paths)
}

#[tauri::command]
async fn offer_gift(app: State<'_, App>, code: String, gift: Option<String>) -> Reply<()> {
    let parsed = GameCode::parse(&code).ok_or("That isn't a game this app knows.")?;
    let mut saved = app.saved.lock().unwrap();
    match gift {
        Some(id) => {
            let library = app.library.lock().unwrap();
            let shelved = library.get(&id).ok_or("That gift isn't in your library any more.")?;
            app.office.shelf.offer(parsed, shelved.gift.clone())?;
            saved.offers.insert(code, id);
        }
        None => {
            app.office.shelf.withdraw(parsed);
            saved.offers.remove(&code);
        }
    }
    app.save(&saved)
}

#[tauri::command]
async fn import_pokemon(app: State<'_, App>, paths: Vec<PathBuf>) -> Reply<event_core::library::ImportReport> {
    app.office.counter.import(&paths)
}

#[tauri::command]
async fn set_plan(app: State<'_, App>, generation: Generation, plan: Plan) -> Reply<()> {
    app.office.counter.set_plan(generation, plan)
}

#[tauri::command]
async fn remove_pokemon(app: State<'_, App>, id: String) -> Reply<()> {
    app.office.counter.remove(&id)
}

/// Saves a copy as an ordinary `.pk4` or `.pk5` file.
#[tauri::command]
async fn export_pokemon(app: State<'_, App>, id: String, path: PathBuf) -> Reply<()> {
    let (data, _) = app.office.counter.file(&id).ok_or("That Pokémon isn't in the box any more.")?;
    fs::write(path, data).map_err(|e| format!("Can't save the file: {e}"))
}

/// An empty text forgets it.
#[tauri::command]
async fn set_friend_code(app: State<'_, App>, code: String, text: String) -> Reply<()> {
    let parsed = GameCode::parse(&code).ok_or("That isn't a game this app knows.")?;
    let mut saved = app.saved.lock().unwrap();
    if text.trim().is_empty() {
        saved.friend_codes.remove(&code);
    } else {
        presence::read_friend_code(&text, parsed)?;
        saved.friend_codes.insert(code, text.trim().into());
    }
    app.save(&saved)?;
    share_friend_codes(&app.office, &saved.friend_codes);
    Ok(())
}

#[tauri::command]
async fn import_certificate(app: State<'_, App>, path: PathBuf, password: String) -> Reply<()> {
    let file = fs::read(path).map_err(|e| format!("This file can't be read: {e}"))?;
    ServerIdentity::from_p12(&file, &password)?;
    fs::write(app.certificate(), file).map_err(|e| format!("Can't save the certificate: {e}"))?;
    let mut saved = app.saved.lock().unwrap();
    saved.certificate_password = password;
    app.save(&saved)
}

/// Keeps a diary of what real consoles did, to find out what went wrong. Starts over when it gets long.
fn write_log(file: &PathBuf, from: &IpAddr, step: &Step) {
    if fs::metadata(file).is_ok_and(|m| m.len() > 1_000_000) {
        let _ = fs::remove_file(file);
    }
    let seconds = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs());
    let line = format!("{seconds} {from} {}\n", serde_json::to_string(step).unwrap_or_default());
    let _ = fs::OpenOptions::new().create(true).append(true).open(file).and_then(|mut f| f.write_all(line.as_bytes()));
}

fn forward_steps(window: AppHandle, server: &Server, practice: bool) {
    let mut steps = server.watch();
    let log = window.state::<App>().folder.join("ds-log.txt");
    tauri::async_runtime::spawn(async move {
        loop {
            match steps.recv().await {
                Ok((from, step)) => {
                    if !practice {
                        write_log(&log, &from, &step);
                    }
                    let _ = window.emit("ds-step", DsStep { from: from.to_string(), practice, step });
                }
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return,
            }
        }
    });
}

#[tauri::command]
async fn start_server(window: AppHandle, app: State<'_, App>, ip: Ipv4Addr) -> Reply<()> {
    let mut running = app.server.lock().await;
    *running = None;
    let mut config = Config::new(ip);
    if app.certificate().exists() {
        let file = fs::read(app.certificate()).map_err(|e| format!("Can't read the saved certificate: {e}"))?;
        let password = app.saved.lock().unwrap().certificate_password.clone();
        config.identity = Some(ServerIdentity::from_p12(&file, &password)?);
    }
    let server = Server::start(config, app.office.clone()).await?;
    forward_steps(window, &server, false);
    *running = Some((ip, server));
    Ok(())
}

#[tauri::command]
async fn allow_through_firewall() -> Reply<()> {
    tauri::async_runtime::spawn_blocking(firewall::allow).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn stop_server(app: State<'_, App>) -> Reply<()> {
    *app.server.lock().await = None;
    Ok(())
}

#[tauri::command]
async fn pictures(app: State<'_, App>) -> Reply<BTreeMap<String, String>> {
    Ok(pictures::all(&app.folder.join("pictures")))
}

#[tauri::command]
async fn save_picture(app: State<'_, App>, name: String, image: Vec<u8>) -> Reply<()> {
    pictures::save(&app.folder.join("pictures"), &name, &image)
}

/// A pretend DS asks for the gift inside this computer: the real exchange, but nothing touches the network.
#[tauri::command]
async fn practice(window: AppHandle, app: State<'_, App>, code: String) -> Reply<usize> {
    let config = Config {
        dns_port: 0,
        http_port: 0,
        https_port: 0,
        available_port: 0,
        presence_port: 0,
        search_port: 0,
        identity: Some(ServerIdentity::for_testing()?),
        ..Config::new(Ipv4Addr::LOCALHOST)
    };
    // The gifts are real; the login and the trading counter are blank ones.
    let office = PostOffice { shelf: app.office.shelf.clone(), ..Default::default() };
    let server = Server::start(config, office).await?;
    forward_steps(window, &server, true);
    let ds = FakeDs {
        http_port: server.http.port(),
        https_port: server.https.ok_or("The practice server didn't start.")?.port(),
        available_port: server.available.map_or(0, |a| a.port()),
        presence_port: server.presence.map_or(0, |a| a.port()),
        search_port: server.search.map_or(0, |a| a.port()),
        ..FakeDs::new(&code, server.dns)
    };
    let gift = tauri::async_runtime::spawn_blocking(move || ds.receive_gift()).await.map_err(|e| e.to_string())??;
    Ok(gift.map_or(0, |g| g.len()))
}

/// The app had another name before its first release. Its gifts and Pokémon move along.
fn move_old_folder(folder: &Path) -> std::io::Result<()> {
    let before = folder.with_file_name("app.wonderpost.desktop");
    if folder.exists() || !before.exists() {
        return Ok(());
    }
    fs::rename(before, folder)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|handle| {
            // Another folder can be given, to try things without touching the real collection.
            let folder = match std::env::var_os("GIFTLING_FOLDER") {
                Some(folder) => folder.into(),
                None => {
                    let folder = handle.path().app_data_dir()?;
                    move_old_folder(&folder)?;
                    folder
                }
            };
            fs::create_dir_all(&folder)?;
            let saved = fs::read(folder.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
            let app = App {
                library: Mutex::new(Library::open(folder.join("gifts"))?),
                saved: Mutex::new(saved.unwrap_or_default()),
                office: PostOffice {
                    counter: Counter::open(folder.join("trades"))?,
                    logins: presence::Logins::open(folder.join("profiles.json")),
                    ..Default::default()
                },
                server: AsyncMutex::new(None),
                folder,
            };
            app.restore_offers();
            share_friend_codes(&app.office, &app.saved.lock().unwrap().friend_codes);
            handle.manage(app);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            import_gifts,
            offer_gift,
            import_pokemon,
            set_plan,
            remove_pokemon,
            export_pokemon,
            set_friend_code,
            import_certificate,
            start_server,
            stop_server,
            pictures,
            save_picture,
            allow_through_firewall,
            practice
        ])
        .run(tauri::generate_context!())
        .expect("the app window couldn't open");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_old_folder_along_but_never_overwrites() {
        let root = std::env::temp_dir().join(format!("giftling-move-{}", std::process::id()));
        let (old, new) = (root.join("app.wonderpost.desktop"), root.join("app.giftling.desktop"));
        fs::create_dir_all(old.join("trades")).unwrap();
        fs::write(old.join("trades/trades.json"), "kept").unwrap();
        move_old_folder(&new).unwrap();
        assert!(!old.exists());
        assert_eq!(fs::read_to_string(new.join("trades/trades.json")).unwrap(), "kept");

        fs::create_dir_all(&old).unwrap();
        move_old_folder(&new).unwrap();
        assert!(old.exists() && new.join("trades/trades.json").exists(), "a folder already in use stays");
        fs::remove_dir_all(&root).unwrap();
    }
}
