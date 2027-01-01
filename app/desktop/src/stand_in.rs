//! Stands in for the window where there is none, so that the pages can be opened in a
//! browser. `app/screens` starts it, and passes on what the pages ask.
//!
//! Each line that comes in is a call, `{ "id", "command", "arguments" }`. The answer is
//! a line with the same `id`, and either `answer` or `problem`.

use std::env;
use std::io::{self, BufRead};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use github_plans::{Addresses, App, Plans, Product, SignInStore};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::new_version::{install_problem_text, Updates};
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

/// What the commands share, as in the window.
struct Shared {
    plans: Plans,
    page: CodePage,
    updates: Updates,
    /// How often an update was handed over.
    installs: AtomicUsize,
}

/// Answers until nothing more comes in. The program gets the folder for the copy of
/// the plans, and the address of a stand-in for GitHub: it never asks the real one.
pub fn run() {
    let mut given = env::args().skip(1);
    let (Some(folder), Some(address)) = (given.next(), given.next()) else {
        eprintln!("There is no window on this system. To see the pages, use app/screens.");
        std::process::exit(2);
    };
    let addresses = || Addresses {
        web: address.clone(),
        api: address.clone(),
    };
    let folder = PathBuf::from(folder);
    let downloads = folder.with_file_name("new-version");
    let app = Arc::new(Shared {
        plans: Plans::with_addresses(folder, Box::<Memory>::default(), addresses()),
        page: CodePage::default(),
        // As if the first version, with the first change, were installed.
        updates: Updates::new(addresses(), App::Tatty, 1, Some(1), downloads),
        installs: AtomicUsize::new(0),
    });
    for line in io::stdin().lock().lines() {
        let line = line.expect("the calls can't be read");
        let call: Call = serde_json::from_str(&line).expect("this is no call");
        let app = app.clone();
        // Side by side, as in the window, where one call doesn't wait for another.
        thread::spawn(move || {
            let answered = match answer(&app, &call) {
                Ok(answer) => json!({ "id": call.id, "answer": answer }),
                Err(problem) => json!({ "id": call.id, "problem": problem }),
            };
            println!("{answered}");
        });
    }
}

/// Does what the command of the same name does in the window. One that opens a page
/// answers with its address instead.
fn answer(app: &Shared, call: &Call) -> Result<Value, String> {
    let Shared { plans, page, .. } = app;
    let argument = |name: &str| {
        let value = call.arguments[name].as_str().map(str::to_owned);
        value.ok_or_else(|| format!("{} needs {name}", call.command))
    };
    let product = || {
        let product = Product::deserialize(&call.arguments["product"]);
        product.map_err(|reason| reason.to_string())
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
        "linkable" => value(crate::linkable(plans)?),
        "change_product" => value(crate::change_product(plans, &argument("name")?)),
        "add_product" => value(crate::add_product(plans, &product()?)),
        "edit_product" => value(crate::edit_product(plans, &argument("name")?, &product()?)),
        "remove_product" => value(crate::remove_product(plans, &argument("name")?)),
        "sign_out" => value(crate::sign_out(plans)),
        "open_page" => value(crate::page_address(plans, page, &argument("page")?)),
        "open_repository_access" => value(plans.repository_access_page(&argument("repository")?)),
        "open_link" => value(crate::link_address(argument("address")?)?),
        "installed_version" => value(app.updates.installed("0.1.1")),
        "find_new_version" => value(app.updates.find()?),
        "prepare_update" => value(true),
        "download_update" => {
            let build = call.arguments["build"].as_u64();
            value(
                app.updates
                    .download(build.ok_or("download_update needs build")?)?,
            )
        }
        "install_update" => {
            app.updates.ready()?;
            // Everything that Android can answer, one after the other.
            match app.installs.fetch_add(1, Ordering::Relaxed) % 4 {
                0 => value("cancelled"),
                1 => value("offline"),
                2 => Err(install_problem_text("There is no room for it")),
                _ => value("blocked"),
            }
        }
        other => Err(format!("There is no command {other}")),
    }
}

fn value(answer: impl Serialize) -> Result<Value, String> {
    serde_json::to_value(answer).map_err(|reason| reason.to_string())
}
