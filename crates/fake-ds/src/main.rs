//! fake-ds <dns ip:port> <game code> [http port] [https port] [output file] [available port] [presence port] [search port]
use std::process::exit;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(Ok(dns)), Some(code)) = (args.first().map(|a| a.parse()), args.get(1)) else {
        eprintln!("usage: fake-ds <dns ip:port> <game code> [http port] [https port] [output file] [available port] [presence port] [search port]");
        exit(2);
    };
    let port = |i: usize, default| args.get(i).and_then(|p| p.parse().ok()).unwrap_or(default);
    for suite in [4, 5] {
        let ds = fake_ds::FakeDs {
            http_port: port(2, 80),
            https_port: port(3, 443),
            available_port: port(5, 27900),
            presence_port: port(6, 29900),
            search_port: port(7, 29901),
            suite,
            ..fake_ds::FakeDs::new(code, dns)
        };
        match ds.receive_gift() {
            Ok(Some(gift)) => {
                println!("suite {suite}: received a gift of {} bytes", gift.len());
                if let Some(path) = args.get(4) {
                    std::fs::write(path, gift).expect("can't save the gift");
                }
            }
            Ok(None) => println!("suite {suite}: no gift available"),
            Err(e) => {
                eprintln!("suite {suite}: {e}");
                exit(1);
            }
        }
    }
}
