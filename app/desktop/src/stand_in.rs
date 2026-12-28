//! Stands in for the window where there is none, so that the pages can be opened in a
//! browser. `app/screens` starts it, and passes on what the pages ask.
//!
//! Each line that comes in is a call, `{ "id", "command", "arguments" }`. The answer is
//! a line with the same `id`, and either `answer` or `problem`.

use std::env;
use std::io::{self, BufRead};
use std::sync::{Arc, Mutex};
use std::thread;

use github_plans::{Addresses, Plans, SignInStore};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::CodePage;

#[derive(Deserialize)]
struct Call {
    id: u64,
    command: String,
    #[serde(default)]
    arguments: Value,
}

/// Forgets the sign-in when it stops. The one in it is always made up.
#[derive(Default)]
struct Memory(Mutex<Option<Vec<u8>>>);

impl SignInStore for Memory {
    fn load(&self) -> io::Result<Option<Vec<u8>>> {
        Ok(self.0.lock().unwrap().clone())
    }

    fn save(&self, sign_in: &[u8]) -> io::Result<()> {
        *self.0.lock().unwrap() = Some(sign_in.to_vec());
        Ok(())
    }

    fn clear(&self) -> io::Result<()> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

/// Answers until nothing more comes in. The program gets the folder for the copy of
/// the plans, and the address of a stand-in for GitHub: it never asks the real one.
pub fn run() {
    let mut given = env::args().skip(1);
    let (Some(folder), Some(address)) = (given.next(), given.next()) else {
        eprintln!("There is no window on this system. To see the pages, use app/screens.");
        std::process::exit(2);
    };
    let addresses = Addresses {
        web: address.clone(),
        api: address,
    };
    let plans = Plans::with_addresses(folder.into(), Box::<Memory>::default(), addresses);
    let app = Arc::new((plans, CodePage::default()));
    for line in io::stdin().lock().lines() {
        let line = line.expect("the calls can't be read");
        let call: Call = serde_json::from_str(&line).expect("this is no call");
        let app = app.clone();
        // Side by side, as in the window, where one call doesn't wait for another.
        thread::spawn(move || {
            let answered = match answer(&app.0, &app.1, &call) {
                Ok(answer) => json!({ "id": call.id, "answer": answer }),
                Err(problem) => json!({ "id": call.id, "problem": problem }),
            };
            println!("{answered}");
        });
    }
}

/// Does what the command of the same name does in the window. One that opens a page
/// answers with its address instead.
fn answer(plans: &Plans, page: &CodePage, call: &Call) -> Result<Value, String> {
    let argument = |name: &str| {
        let value = call.arguments[name].as_str().map(str::to_owned);
        value.ok_or_else(|| format!("{} needs {name}", call.command))
    };
    match call.command.as_str() {
        "plans" => value(crate::view(plans, None)),
        "read_feature" => value(crate::read_feature(
            plans,
            &argument("project")?,
            &argument("feature")?,
        )?),
        "update" => value(crate::update(plans)),
        "update_progress" => value(crate::update_progress(plans)),
        "start_sign_in" => value(crate::start_sign_in(plans, page)?),
        "check_sign_in" => value(crate::check_sign_in(plans)?),
        "cancel_sign_in" => {
            plans.cancel_sign_in();
            Ok(Value::Null)
        }
        "choose_repository" => value(crate::choose_repository(plans, &argument("repository")?)?),
        "sign_out" => value(crate::sign_out(plans)),
        "open_page" => value(crate::page_address(plans, page, &argument("page")?)),
        "open_repository_access" => value(plans.repository_access_page(&argument("repository")?)),
        "open_link" => value(crate::link_address(argument("address")?)?),
        other => Err(format!("There is no command {other}")),
    }
}

fn value(answer: impl Serialize) -> Result<Value, String> {
    serde_json::to_value(answer).map_err(|reason| reason.to_string())
}
