//! Pretend DS consoles trade with the real server the way the games do.
use event_core::trade::{Counter, Plan};
use event_core::{cert::ServerIdentity, presence::Logins, Config, Generation, Mon, PostOffice, Server, StepKind};
use fake_ds::{FakeDs, Save, Visit};
use std::net::Ipv4Addr;
use std::path::Path;

/// Runs a blocking test against a server that keeps its Pokémon in `folder`.
async fn with_server<T: Send + 'static>(folder: &Path, code: &str, work: impl FnOnce(FakeDs, Counter) -> T + Send + 'static) -> T {
    let config = Config {
        dns_port: 0,
        http_port: 0,
        https_port: 0,
        available_port: 0,
        presence_port: 0,
        search_port: 0,
        identity: Some(ServerIdentity::for_testing().unwrap()),
        ..Config::new(Ipv4Addr::LOCALHOST)
    };
    let counter = Counter::open(folder).unwrap();
    let logins = Logins::open(folder.join("profiles.json"));
    let server = Server::start(config, PostOffice { counter: counter.clone(), logins, ..Default::default() }).await.unwrap();
    let ds = FakeDs {
        http_port: server.http.port(),
        https_port: server.https.unwrap().port(),
        available_port: server.available.unwrap().port(),
        presence_port: server.presence.unwrap().port(),
        search_port: server.search.unwrap().port(),
        ..FakeDs::new(code, server.dns)
    };
    tokio::task::spawn_blocking(move || work(ds, counter)).await.unwrap()
}

/// A Pokémon as a file; `n` tells individuals apart.
fn pokemon(generation: Generation, species: u16, n: u32, item: u16) -> Mon {
    let mut d = vec![0; 136];
    d[..4].copy_from_slice(&(n * 7919).to_le_bytes());
    d[8..10].copy_from_slice(&species.to_le_bytes());
    d[10..12].copy_from_slice(&item.to_le_bytes());
    d[12..14].copy_from_slice(&[0x39, 0x30]);
    d[16..20].copy_from_slice(&30_000u32.to_le_bytes());
    d[0x48..0x5E].fill(0xFF);
    d[0x68..0x78].fill(0xFF);
    let sum = d[8..].chunks(2).fold(0u16, |s, c| s.wrapping_add(u16::from_le_bytes([c[0], c[1]])));
    d[6..8].copy_from_slice(&sum.to_le_bytes());
    Mon::from_file(generation, &d).unwrap()
}

/// Cartridge code, generation, the game's own version number, a Pokémon that evolves by trading.
const GAMES: [(&str, Generation, u8); 4] =
    [("CPUE", Generation::Four, 12), ("ADAE", Generation::Four, 10), ("IRBO", Generation::Five, 21), ("IRDO", Generation::Five, 22)];

fn received(generation: Generation, visit: Visit) -> (Mon, bool) {
    match visit {
        Visit::Received { pokemon, evolves_if_it_can } => (Mon::from_wire(generation, &pokemon).unwrap(), evolves_if_it_can),
        other => panic!("{other:?}"),
    }
}

fn give(ds: &FakeDs, save: &mut Save, mon: &Mon, version: u8) {
    ds.deposit(save, &mon.to_wire(), mon.species(), mon.level(), version).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pokemon_goes_in_and_another_comes_out() {
    for (code, generation, version) in GAMES {
        let folder = tempfile::tempdir().unwrap();
        with_server(folder.path(), code, move |ds, counter| {
            let mut save = Save::default();
            ds.go_online(&mut save).unwrap();
            assert_eq!(ds.visit(&mut save).unwrap(), Visit::Empty);

            let (mine, event) = (pokemon(generation, 25, 1, 0), pokemon(generation, 151, 2, 0));
            give(&ds, &mut save, &mine, version);
            assert_eq!(ds.visit(&mut save).unwrap(), Visit::StillThere, "nothing chosen yet");
            assert_eq!(counter.view().desks[0].offered.as_ref().unwrap().species, 25);

            let file = std::env::temp_dir().join(format!("giftling-{}-{code}.{}", std::process::id(), event.extension()));
            std::fs::write(&file, event.to_file()).unwrap();
            assert_eq!(counter.import(std::slice::from_ref(&file)).unwrap().added, 1);
            std::fs::remove_file(file).unwrap();
            counter.set_plan(generation, Plan::Swap { send: Some(event.id()) }).unwrap();

            let (got, _) = received(generation, ds.visit(&mut save).unwrap());
            assert_eq!(got, event, "unchanged");
            assert_eq!(ds.visit(&mut save).unwrap(), Visit::Empty);
            let view = counter.view();
            let here = |id: &str| view.pokemon.iter().find(|p| p.id == id).unwrap().kept.here;
            assert!(here(&mine.id()) && !here(&event.id()));
            assert_eq!(view.plans[&u8::from(generation)], Plan::Swap { send: None }, "it isn't sent twice");
            // It really is the same file as before.
            assert_eq!(counter.file(&mine.id()).unwrap().0, mine.to_file());
        })
        .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn pokemon_evolve_by_going_there_and_back() {
    for (code, generation, version) in GAMES {
        let folder = tempfile::tempdir().unwrap();
        with_server(folder.path(), code, move |ds, counter| {
            counter.set_plan(generation, Plan::Evolve).unwrap();
            let mut save = Save::default();
            ds.go_online(&mut save).unwrap();

            // Something that can't evolve is left alone.
            give(&ds, &mut save, &pokemon(generation, 25, 5, 0), version);
            assert_eq!(ds.visit(&mut save).unwrap(), Visit::StillThere);
            ds.take_back(&mut save).unwrap();

            let haunter = pokemon(generation, 93, 1, 0);
            give(&ds, &mut save, &haunter, version);
            let (stand_in, _) = received(generation, ds.visit(&mut save).unwrap());
            assert!(stand_in.is_stand_in());
            assert_eq!(counter.view().desks[0].owed, [haunter.id()]);

            // A second one can be used instead of the stand-in...
            let machoke = pokemon(generation, 67, 2, 0);
            give(&ds, &mut save, &machoke, version);
            let (back, evolves) = received(generation, ds.visit(&mut save).unwrap());
            assert!(back == haunter && evolves, "Haunter comes home and becomes Gengar");

            // ...which brings the last one home.
            give(&ds, &mut save, &stand_in, version);
            let (back, evolves) = received(generation, ds.visit(&mut save).unwrap());
            assert!(back == machoke && evolves);
            assert!(counter.view().desks[0].owed.is_empty());
            assert!(!counter.view().pokemon.iter().any(|p| p.pokemon.nickname.as_deref() == Some("STAND-IN")));

            // Offering the stand-in again brings nothing, but it isn't lost either.
            give(&ds, &mut save, &stand_in, version);
            assert_eq!(ds.visit(&mut save).unwrap(), Visit::StillThere);
            assert_eq!(ds.take_back(&mut save).unwrap(), stand_in.to_wire());
        })
        .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn two_of_the_same_kind_and_the_pair_of_gen_5() {
    let folder = tempfile::tempdir().unwrap();
    with_server(folder.path(), "IRBO", |ds, counter| {
        let five = Generation::Five;
        counter.set_plan(five, Plan::Evolve).unwrap();
        let mut save = Save::default();
        ds.go_online(&mut save).unwrap();
        for (species, partner) in [(588, 616), (616, 588), (525, 504)] {
            let mine = pokemon(five, species, u32::from(species), 0);
            give(&ds, &mut save, &mine, 21);
            let (stand_in, _) = received(five, ds.visit(&mut save).unwrap());
            assert_eq!(stand_in.species(), partner);
            assert_eq!(stand_in.item() == 229, partner != 504, "an Everstone keeps it as it is");
            give(&ds, &mut save, &stand_in, 21);
            assert_eq!(received(five, ds.visit(&mut save).unwrap()), (mine, true));
        }
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_lost_when_things_go_wrong() {
    for (code, generation, version) in GAMES {
        let folder = tempfile::tempdir().unwrap();
        let (haunter, onix) = (pokemon(generation, 93, 1, 0), pokemon(generation, 95, 2, 0));
        let (h, o) = (haunter.clone(), onix.clone());
        // Switched off in the middle of offering: the game still has it, and the app has a copy.
        let mut save = with_server(folder.path(), code, move |ds, counter| {
            let mut save = Save::default();
            ds.go_online(&mut save).unwrap();
            ds.announce(&save, &h.to_wire(), 93, h.level(), version).unwrap();
            assert_eq!(ds.visit(&mut save).unwrap(), Visit::Empty);
            assert_eq!(counter.view().pokemon.iter().filter(|p| !p.kept.here).count(), 1);
            give(&ds, &mut save, &h, version);
            save
        })
        .await;

        // The app was closed and opened again.
        let save = with_server(folder.path(), code, move |ds, counter| {
            let known = save.profile;
            ds.go_online(&mut save).expect("the same profile number as before");
            assert_eq!(save.profile, known);
            counter.set_plan(generation, Plan::Evolve).unwrap();
            // The game sees what waits for it, and is switched off before it takes it...
            let first = ds.counter(&save, "worldexchange/result.asp", &[]).unwrap();
            assert!(first.len() > 290);
            assert_eq!(ds.counter(&save, "worldexchange/return.asp", &[]).unwrap(), [2, 0], "too late to take back");
            // ...and what waits doesn't change any more, whatever is chosen in the app.
            counter.set_plan(generation, Plan::Swap { send: None }).unwrap();
            assert_eq!(ds.counter(&save, "worldexchange/result.asp", &[]).unwrap(), first);
            assert!(counter.remove(&haunter.id()).is_err());
            save
        })
        .await;

        with_server(folder.path(), code, move |ds, counter| {
            let mut save = save;
            let (stand_in, _) = received(generation, ds.visit(&mut save).unwrap());
            assert!(stand_in.is_stand_in());
            assert_eq!(counter.view().desks[0].owed.len(), 1, "still owed after all that");
            // Asking again after the receipt changes nothing.
            let again = ds.counter(&save, "worldexchange/delete.asp", &[]).unwrap();
            assert_eq!(again, if generation == Generation::Four { [3, 0] } else { [5, 0] });

            // Taking back works, and leaves a copy.
            give(&ds, &mut save, &o, version);
            assert_eq!(ds.visit(&mut save).unwrap(), Visit::StillThere);
            let taken = ds.take_back(&mut save).unwrap();
            assert_eq!(taken, o.to_wire());
            assert_eq!(ds.visit(&mut save).unwrap(), Visit::Empty);
            assert!(counter.file(&o.id()).is_some());
        })
        .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn rubbish_and_unfit_pokemon_are_refused() {
    let folder = tempfile::tempdir().unwrap();
    with_server(folder.path(), "ADAE", |ds, counter| {
        let four = Generation::Four;
        let mut save = Save::default();
        ds.go_online(&mut save).unwrap();
        let mut damaged = pokemon(four, 93, 1, 0).to_wire();
        damaged[40] ^= 0xFF;
        assert!(ds.deposit(&mut save.clone(), &damaged, 93, 20, 10).unwrap_err().contains("refused"));
        assert!(ds.counter(&save, "worldexchange/post.asp", &[1; 50]).is_err());
        assert!(ds.counter(&save, "worldexchange/nothing.asp", &[]).is_err());
        for path in ["?pid=1&hash=x&data=y", "?pid=", "", "?pid=99999999999", "?pid=1&hash=%&data=%%%"] {
            let mut s = std::net::TcpStream::connect(("127.0.0.1", ds.http_port)).unwrap();
            use std::io::{Read, Write};
            write!(s, "GET /pokemondpds/worldexchange/post.asp{path} HTTP/1.1\r\n\r\n").unwrap();
            let mut answer = String::new();
            s.read_to_string(&mut answer).unwrap();
            assert!(answer.starts_with("HTTP/1.0 400"), "{path}: {answer}");
        }

        // A HeartGold item can't go to Diamond; a Gen 5 Pokémon can't be chosen at all.
        let dir = tempfile::tempdir().unwrap();
        let (apricorn, five) = (pokemon(four, 25, 3, 485), pokemon(Generation::Five, 25, 3, 0));
        std::fs::write(dir.path().join("a.pk4"), apricorn.to_file()).unwrap();
        std::fs::write(dir.path().join("b.pk5"), five.to_file()).unwrap();
        counter.import(&[dir.path().into()]).unwrap();
        assert!(counter.set_plan(four, Plan::Swap { send: Some(five.id()) }).is_err());
        counter.set_plan(four, Plan::Swap { send: Some(apricorn.id()) }).unwrap();
        give(&ds, &mut save, &pokemon(four, 93, 1, 0), 10);
        assert_eq!(ds.visit(&mut save).unwrap(), Visit::StillThere, "better nothing than something broken");
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_app_hears_about_every_step() {
    let folder = tempfile::tempdir().unwrap();
    let counter = Counter::open(folder.path()).unwrap();
    counter.set_plan(Generation::Four, Plan::Evolve).unwrap();
    let config = Config {
        dns_port: 0,
        http_port: 0,
        https_port: 0,
        available_port: 0,
        presence_port: 0,
        search_port: 0,
        identity: Some(ServerIdentity::for_testing().unwrap()),
        ..Config::new(Ipv4Addr::LOCALHOST)
    };
    let server = Server::start(config, PostOffice { counter, ..Default::default() }).await.unwrap();
    let mut steps = server.watch();
    let ds = FakeDs {
        http_port: server.http.port(),
        https_port: server.https.unwrap().port(),
        available_port: server.available.unwrap().port(),
        presence_port: server.presence.unwrap().port(),
        search_port: server.search.unwrap().port(),
        ..FakeDs::new("CPUE", server.dns)
    };
    tokio::task::spawn_blocking(move || {
        let mut save = Save::default();
        ds.go_online(&mut save).unwrap();
        ds.visit(&mut save).unwrap();
        give(&ds, &mut save, &pokemon(Generation::Four, 93, 1, 0), 12);
        ds.visit(&mut save).unwrap();
        // A cartridge that has another number in its save hangs up.
        ds.go_online(&mut Save { profile: Some(1), ..Default::default() }).unwrap_err();
    })
    .await
    .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let mut all = Vec::new();
    while let Ok((_, step)) = steps.try_recv() {
        all.push((step.kind, step.ok));
    }
    let mut order = all.iter();
    for wanted in [
        (StepKind::Login, true),
        (StepKind::Profile, true),
        (StepKind::TradeOpen, true),
        (StepKind::TradeOffer, true),
        (StepKind::TradeAnswer, true),
        (StepKind::TradeDone, true),
        (StepKind::Profile, false),
    ] {
        assert!(order.any(|s| *s == wanted), "{wanted:?} missing or out of order in {all:?}");
    }
}
