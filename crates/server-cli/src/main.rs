//! The server without a window:
//! server-cli <ip> <game code> <gift file> [--ports dns,http,https[,available,presence,search]] (--cert <pem> --key <pem> | --pretend-cert)
use event_core::{cert::ServerIdentity, Config, GameCode, Gift, PostOffice, Server};

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let option = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    let [ip, code, file, ..] = &args[..] else {
        return Err("usage: server-cli <ip> <game code> <gift file> [--ports dns,http,https[,available,presence,search]] (--cert <pem> --key <pem> | --pretend-cert)".into());
    };
    let read = |path: &String| std::fs::read(path).map_err(|e| format!("{path}: {e}"));
    let mut config = Config::new(ip.parse().map_err(|_| format!("{ip} isn't an IP address"))?);
    if let Some(ports) = option("--ports") {
        let p: Vec<u16> = ports.split(',').filter_map(|p| p.parse().ok()).collect();
        let [dns, http, https, ref online @ ..] = p[..] else { return Err("--ports needs three or six numbers".into()) };
        (config.dns_port, config.http_port, config.https_port) = (dns, http, https);
        if let [available, presence, search] = *online {
            (config.available_port, config.presence_port, config.search_port) = (available, presence, search);
        }
    }
    config.identity = match (option("--cert"), option("--key")) {
        (Some(c), Some(k)) => {
            let text = |p| read(p).map(|b| String::from_utf8_lossy(&b).into_owned());
            Some(ServerIdentity::from_wii(&text(c)?, &text(k)?)?)
        }
        _ if args.iter().any(|a| a == "--pretend-cert") => Some(ServerIdentity::for_testing()?),
        _ => None,
    };
    let code = GameCode::parse(code).ok_or(format!("{code} isn't a Gen 4 or Gen 5 game code"))?;
    let gift = Gift::parse(&read(file)?)?;
    println!("offering \"{}\" to {} ({})", gift.title, code.game.name(), code.language());
    let office = PostOffice::default();
    office.shelf.offer(code, gift)?;
    let server = Server::start(config, office).await?;
    for warning in &server.warnings {
        eprintln!("{warning}");
    }
    let mut steps = server.watch();
    println!("ready: set the DS's DNS to {ip}");
    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => return Ok(()),
            Ok((from, s)) = steps.recv() => println!(
                "{from} {:?} {} {} {}", s.kind, if s.ok { "ok" } else { "FAILED" }, s.game.unwrap_or_default(), s.detail),
        }
    }
}
