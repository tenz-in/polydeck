//! D5.1-only DNS helper. Wire protocol: argv `--resolve HOST PORT`; stdout is
//! zero or more newline-delimited IP literals; nonzero exit means failure.

#[cfg(windows)]
fn main() {
    use std::io::BufRead;
    use std::net::IpAddr;
    use std::time::Duration;

    let mut start_token = String::new();
    if std::io::stdin().lock().read_line(&mut start_token).is_err() || start_token != "GO\n" {
        eprintln!("missing parent start token");
        std::process::exit(2);
    }
    let args: Vec<String> = std::env::args().collect();
    #[cfg(debug_assertions)]
    if args.len() == 4 && args[1] == "--resolve" && args[2] == "--test-delay" {
        std::thread::sleep(Duration::from_secs(30));
        return;
    }
    if args.len() != 4 || args[1] != "--resolve" {
        eprintln!("invalid helper protocol");
        std::process::exit(2);
    }
    let port: u16 = match args[3].parse() {
        Ok(value) => value,
        Err(_) => {
            eprintln!("invalid port");
            std::process::exit(2);
        }
    };
    let results = polydeck_d5_1_spike::resolve_dns_locally(&args[2], port, Duration::from_secs(30));
    match results {
        Ok(addresses)
            if !addresses.is_empty() && addresses.len() <= polydeck_d5_1_spike::MAX_DNS_ANSWERS =>
        {
            for address in addresses {
                let ip: IpAddr = address.ip();
                println!("{ip}");
            }
        }
        Ok(_) => {
            eprintln!("empty or excessive address result");
            std::process::exit(1);
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Windows-only helper");
    std::process::exit(2);
}
