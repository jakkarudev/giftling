//! A pretend DS receives a gift from the real server, over real sockets and the DS's own encryption.
use event_core::{cert::ServerIdentity, Config, GameCode, Gift, PostOffice, Server, StepKind};
use fake_ds::FakeDs;
use std::io::{Read, Write};
use std::net::Ipv4Addr;

fn gift(fill: u8) -> Gift {
    let mut card = vec![fill; 856];
    card[0x14C..0x14E].copy_from_slice(&0x1C00u16.to_le_bytes()); // Diamond, Pearl, Platinum
    Gift::parse(&card).unwrap()
}

async fn server() -> Server {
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
    Server::start(config, PostOffice::default()).await.unwrap()
}

async fn ask(server: &Server, code: &str, suite: u8) -> Result<Option<Vec<u8>>, String> {
    let ds = FakeDs {
        http_port: server.http.port(),
        https_port: server.https.unwrap().port(),
        suite,
        available_port: server.available.unwrap().port(),
        presence_port: server.presence.unwrap().port(),
        search_port: server.search.unwrap().port(),
        ..FakeDs::new(code, server.dns)
    };
    tokio::task::spawn_blocking(move || ds.receive_gift()).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_ds_receives_the_chosen_gift() {
    let server = server().await;
    let platinum = GameCode::parse("CPUE").unwrap();
    server.office.shelf.offer(platinum, gift(1)).unwrap();
    let mut steps = server.watch();

    for suite in [4, 5] {
        let received = ask(&server, "CPUE", suite).await.unwrap().expect("a gift");
        assert_eq!(received, gift(1).file());
    }

    let mut kinds = Vec::new();
    while let Ok((_, step)) = steps.try_recv() {
        assert!(step.ok, "{step:?}");
        kinds.push(step.kind);
    }
    let wanted = [
        StepKind::Dns,
        StepKind::ConnectionTest,
        StepKind::Login,
        StepKind::FindServer,
        StepKind::GiftCount,
        StepKind::GiftList,
        StepKind::Download,
    ];
    let mut order = kinds.iter();
    for kind in wanted {
        assert!(order.any(|k| *k == kind), "{kind:?} missing or out of order in {kinds:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_gift_can_change_while_running_and_only_reaches_its_game() {
    let server = server().await;
    let platinum = GameCode::parse("CPUE").unwrap();
    server.office.shelf.offer(platinum, gift(1)).unwrap();
    server.office.shelf.offer(platinum, gift(2)).unwrap();
    assert_eq!(ask(&server, "CPUE", 4).await.unwrap().unwrap(), gift(2).file());
    for other in ["CPUF", "ADAE", "IRBO"] {
        assert_eq!(ask(&server, other, 4).await.unwrap(), None, "{other}");
    }
    let (diamond, pearl) = (GameCode::parse("ADAE").unwrap(), GameCode::parse("APAE").unwrap());
    server.office.shelf.offer(diamond, gift(4)).unwrap();
    server.office.shelf.offer(pearl, gift(5)).unwrap();
    assert_eq!(ask(&server, "APAE", 4).await.unwrap().unwrap(), gift(5).file(), "Pearl gets its own gift");
    server.office.shelf.withdraw(platinum);
    assert_eq!(ask(&server, "CPUE", 4).await.unwrap(), None);
    assert!(server.office.shelf.offer(GameCode::parse("IPKE").unwrap(), gift(1)).is_err(), "not a HeartGold gift");
}

#[tokio::test(flavor = "multi_thread")]
async fn rubbish_does_not_stop_the_server() {
    let server = server().await;
    server.office.shelf.offer(GameCode::parse("ADAE").unwrap(), gift(3)).unwrap();
    let ports = [server.http, server.https.unwrap()];
    tokio::task::spawn_blocking(move || {
        for at in ports {
            for rubbish in [&b"\x16\x03\x00\xFF\xFF"[..], b"GET / HTTP/1.0\r\n\r\n", b"\x16\x03\x00\x00\x04\x01\x00\x00\x00", &[0xFF; 3000]] {
                let mut s = std::net::TcpStream::connect(at).unwrap();
                let _ = s.write_all(rubbish);
                let _ = s.shutdown(std::net::Shutdown::Write);
                let _ = s.read_to_end(&mut Vec::new());
            }
        }
    })
    .await
    .unwrap();
    assert!(ask(&server, "ADAE", 5).await.unwrap().is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn stopping_frees_the_ports() {
    let first = server().await;
    let at = first.http;
    drop(first);
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    tokio::net::TcpListener::bind(at).await.expect("port is free again");
}

#[tokio::test(flavor = "multi_thread")]
async fn dns_also_answers_over_tcp() {
    let server = server().await;
    let at = server.dns;
    let reply = tokio::task::spawn_blocking(move || {
        let query = b"\x12\x34\x01\x00\x00\x01\x00\x00\x00\x00\x00\x00\x03nas\x0cnintendowifi\x03net\x00\x00\x01\x00\x01";
        let mut s = std::net::TcpStream::connect(at).unwrap();
        s.write_all(&(query.len() as u16).to_be_bytes()).unwrap();
        s.write_all(query).unwrap();
        let mut len = [0; 2];
        s.read_exact(&mut len).unwrap();
        let mut reply = vec![0; u16::from_be_bytes(len) as usize];
        s.read_exact(&mut reply).unwrap();
        reply
    })
    .await
    .unwrap();
    assert!(reply.ends_with(&[127, 0, 0, 1]));
}

#[tokio::test(flavor = "multi_thread")]
async fn black_and_white_receive_theirs() {
    let server = server().await;
    let mut card = vec![0; 204];
    card[0x1A] = 151;
    card[0x60..0xAA].fill(0xFF);
    card[0x60..0x62].copy_from_slice(&[b'M', 0]);
    card[0xB3] = 1;
    let gift = Gift::parse(&card).unwrap();
    let mut steps = server.watch();
    for (code, language) in [("IRBO", 2), ("IRAD", 5), ("IREF", 3), ("IRDJ", 1)] {
        assert_eq!(ask(&server, code, 4).await.unwrap(), None, "nothing chosen yet");
        server.office.shelf.offer(GameCode::parse(code).unwrap(), gift.clone()).unwrap();
        let received = ask(&server, code, 5).await.unwrap().expect("a gift");
        assert_eq!((received.len(), received[0x2CB]), (720, language), "{code}");
        assert_eq!(received[..0xAC], card[..0xAC]);
    }
    let mut profiles = 0;
    while let Ok((_, step)) = steps.try_recv() {
        profiles += (step.kind == StepKind::Profile && step.ok) as usize;
    }
    assert_eq!(profiles, 16, "a cartridge that was never online logs in twice");
    assert!(server.office.shelf.offer(GameCode::parse("ADAE").unwrap(), gift).is_err());
}
