//! The Rust half of WhatsNow on Linux. Electron starts it and talks to it over
//! standard input and output, one JSON object per line:
//! `{id, method, params}` in, `{id, value | error, actions}` out.
//!
//! Authored and maintained solely by @benedictusrey.

mod desktop;
mod host;
mod polkit;

use host::{Host, Outcome, Paths};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn answer(id: &Value, result: Result<Value, String>, actions: Vec<Value>) {
    let reply = match result {
        Ok(value) => json!({ "id": id, "value": value, "actions": actions }),
        Err(error) => json!({ "id": id, "error": error, "actions": actions }),
    };
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{reply}").and_then(|()| out.flush());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, config, data, autostart, command @ ..] = args.as_slice() else {
        eprintln!("usage: whatsnow-backend CONFIG_DIR DATA_DIR AUTOSTART_DIR COMMAND...");
        std::process::exit(2);
    };
    let host = Arc::new(Mutex::new(Host::new(Paths {
        config: PathBuf::from(config),
        data: PathBuf::from(data),
        autostart: PathBuf::from(autostart),
        command: command.to_vec(),
    })));

    // Ends when Electron closes the pipe, so the backend never outlives it.
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(request) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let method = request["method"].as_str().unwrap_or_default().to_string();
        let outcome = host
            .lock()
            .unwrap()
            .handle(&method, &request["params"], None);
        match outcome {
            Outcome::Done(result, actions) => answer(&request["id"], result, actions),
            // The prompt waits for a person: everything else keeps running.
            Outcome::Authenticate => {
                let host = host.clone();
                std::thread::spawn(move || {
                    let confirmed = Some(polkit::authenticate());
                    let outcome =
                        host.lock()
                            .unwrap()
                            .handle(&method, &request["params"], confirmed);
                    if let Outcome::Done(result, actions) = outcome {
                        answer(&request["id"], result, actions);
                    }
                });
            }
        }
    }
}
