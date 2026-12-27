//! What an app calls: signing in, getting the plans and signing out.

use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::copy::{Copy, State};
use crate::github::{Answer, Code, GitHub, Keys};
use crate::{Addresses, Problem, SignInStore, CLIENT_ID, SHORT_NAME};

/// What can be shown now, without asking GitHub.
#[derive(Debug)]
pub struct Shown {
    pub signed_in: bool,
    /// The folder to read with `plan_reader`.
    pub folder: Option<PathBuf>,
    /// Where the plans come from, as "owner/name".
    pub repository: Option<String>,
    /// When the app last got the plans.
    pub got: Option<SystemTime>,
    /// Files whose names can't be stored, as paths in the repository.
    pub left_out: Vec<String>,
}

/// A code that the person enters on GitHub to sign in.
pub struct CodeToEnter {
    pub code: String,
    /// The page to enter it on.
    pub page: String,
    /// How long to wait before the first check.
    pub check_every: Duration,
}

/// How far a sign-in has come.
#[derive(Debug, PartialEq, Eq)]
pub enum SignIn {
    /// Check again after this time.
    Waiting(Duration),
    SignedIn,
    Refused,
    RanOut,
    Cancelled,
}

/// The plans, for one person on one device.
///
/// When both locks are needed, `device` comes first.
pub struct Plans {
    github: GitHub,
    access_page: String,
    /// Never held during a request, so that cancelling doesn't have to wait.
    sign_ins: Mutex<SignIns>,
    /// Held from start to end, so that only one thing at a time changes it.
    device: Mutex<Device>,
}

#[derive(Default)]
struct SignIns {
    last_number: u64,
    under_way: Option<UnderWay>,
}

#[derive(Clone)]
struct UnderWay {
    number: u64,
    code: Arc<Code>,
    check_every: Duration,
    /// Kept until the sign-in is complete, because GitHub gives them only once.
    keys: Option<Keys>,
}

/// What this device keeps.
struct Device {
    keys: Option<Keys>,
    store: Box<dyn SignInStore>,
    copy: Copy,
}

impl Plans {
    /// `folder` is for the copy of the plans alone: signing out deletes it.
    pub fn new(folder: PathBuf, store: Box<dyn SignInStore>) -> Self {
        Self::with_addresses(folder, store, Addresses::default())
    }

    pub fn with_addresses(
        folder: PathBuf,
        store: Box<dyn SignInStore>,
        addresses: Addresses,
    ) -> Self {
        // A sign-in that can't be read counts as none.
        let stored = store.load().ok().flatten();
        let keys = stored.and_then(|stored| serde_json::from_slice(&stored).ok());
        Self {
            access_page: format!("{}/apps/{SHORT_NAME}/installations/new", addresses.web),
            github: GitHub::new(addresses, CLIENT_ID),
            sign_ins: Mutex::default(),
            device: Mutex::new(Device {
                keys,
                store,
                copy: Copy::new(folder),
            }),
        }
    }

    /// Makes no request, but waits for an update that is under way.
    pub fn shown(&self) -> Shown {
        let device = lock(&self.device);
        let state = device.copy.state().unwrap_or_default();
        Shown {
            signed_in: device.keys.is_some(),
            folder: device.copy.folder(),
            repository: state.repository,
            got: state
                .got
                .and_then(|got| UNIX_EPOCH.checked_add(Duration::from_secs(got))),
            left_out: state.left_out,
        }
    }

    /// Gets a code. A sign-in that was under way is replaced.
    pub fn start_sign_in(&self) -> Result<CodeToEnter, Problem> {
        let code = self.github.code()?;
        let to_enter = CodeToEnter {
            code: code.to_enter.clone(),
            page: code.page.clone(),
            check_every: code.check_every,
        };
        let mut sign_ins = lock(&self.sign_ins);
        sign_ins.last_number += 1;
        sign_ins.under_way = Some(UnderWay {
            number: sign_ins.last_number,
            check_every: code.check_every,
            code: Arc::new(code),
            keys: None,
        });
        Ok(to_enter)
    }

    /// Asks once whether the code has been approved. After a problem, the
    /// sign-in is still under way and can be checked again.
    pub fn check_sign_in(&self) -> Result<SignIn, Problem> {
        let Some(asked) = lock(&self.sign_ins).under_way.clone() else {
            return Ok(SignIn::Cancelled);
        };
        let answer = match asked.keys {
            Some(keys) => Ok(Answer::Approved(keys)),
            None => self.github.check(&asked.code),
        };

        let mut sign_ins = lock(&self.sign_ins);
        let Some(current) = sign_ins.numbered(asked.number) else {
            return Ok(SignIn::Cancelled);
        };
        match answer? {
            Answer::Waiting => Ok(SignIn::Waiting(current.check_every)),
            Answer::SlowDown => {
                current.check_every += Duration::from_secs(5);
                Ok(SignIn::Waiting(current.check_every))
            }
            Answer::Refused => {
                sign_ins.under_way = None;
                Ok(SignIn::Refused)
            }
            Answer::RanOut => {
                sign_ins.under_way = None;
                Ok(SignIn::RanOut)
            }
            Answer::Approved(keys) => {
                current.keys = Some(keys.clone());
                drop(sign_ins);
                self.complete_sign_in(asked.number, keys)
            }
        }
    }

    fn complete_sign_in(&self, number: u64, keys: Keys) -> Result<SignIn, Problem> {
        let account = self.github.account(&keys);
        let mut device = lock(&self.device);
        // Held until everything is stored, so that cancelling comes either
        // before all of it or after.
        let mut sign_ins = lock(&self.sign_ins);
        if sign_ins.numbered(number).is_none() {
            return Ok(SignIn::Cancelled);
        }
        device.sign_in(account?, keys)?;
        sign_ins.under_way = None;
        Ok(SignIn::SignedIn)
    }

    pub fn cancel_sign_in(&self) {
        lock(&self.sign_ins).under_way = None;
    }

    /// Deletes the sign-in and the plans from the device. Makes no request.
    pub fn sign_out(&self) -> io::Result<()> {
        let mut device = lock(&self.device);
        device.store.clear()?;
        let cleared = device.copy.clear();
        // Also when that failed, because the stored sign-in is gone.
        device.keys = None;
        self.cancel_sign_in();
        cleared
    }

    /// Where the person gives Tatty access to a repository.
    pub fn access_page(&self) -> String {
        self.access_page.clone()
    }
}

impl SignIns {
    /// The sign-in with this number, unless it was cancelled or replaced.
    fn numbered(&mut self, number: u64) -> Option<&mut UnderWay> {
        self.under_way
            .as_mut()
            .filter(|under_way| under_way.number == number)
    }
}

impl Device {
    fn sign_in(&mut self, account: u64, keys: Keys) -> Result<(), Problem> {
        let state = match self.copy.state() {
            Some(state) if state.account == account => state,
            _ => {
                self.copy.clear()?;
                State {
                    account,
                    ..State::default()
                }
            }
        };
        self.save_keys(&keys)?;
        self.copy.save_state(&state)?;
        self.keys = Some(keys);
        Ok(())
    }

    fn save_keys(&self, keys: &Keys) -> io::Result<()> {
        self.store.save(&serde_json::to_vec(keys)?)
    }
}

/// A panic elsewhere doesn't matter here: what is on the disk is always whole.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::server::{Reply, Server};
    use std::fs;
    use std::path::Path;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::thread;

    const CODE: &str = r#"{"user_code": "ABCD-1234", "device_code": "the-device",
        "verification_uri": "https://github.example/device", "interval": 5, "expires_in": 900}"#;
    const REPOSITORY: &str = "someone/tatty-plans";

    /// A store in memory. Its clones share what is stored.
    #[derive(Clone, Default)]
    struct Store(Arc<Mutex<Stored>>);

    #[derive(Default)]
    struct Stored {
        sign_in: Option<Vec<u8>>,
        /// Refuse every change.
        locked: bool,
    }

    impl Store {
        fn change(&self, sign_in: Option<Vec<u8>>) -> io::Result<()> {
            let mut stored = self.0.lock().unwrap();
            if stored.locked {
                return Err(io::Error::other("locked"));
            }
            stored.sign_in = sign_in;
            Ok(())
        }

        fn set_locked(&self, locked: bool) {
            self.0.lock().unwrap().locked = locked;
        }
    }

    impl SignInStore for Store {
        fn load(&self) -> io::Result<Option<Vec<u8>>> {
            Ok(self.0.lock().unwrap().sign_in.clone())
        }
        fn save(&self, sign_in: &[u8]) -> io::Result<()> {
            self.change(Some(sign_in.into()))
        }
        fn clear(&self) -> io::Result<()> {
            self.change(None)
        }
    }

    /// A device with its own folder and store, and a server as its GitHub.
    struct Setup {
        folder: PathBuf,
        store: Store,
        server: Server,
    }

    impl Setup {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let name = format!(
                "github-plans-app-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let folder = std::env::temp_dir().join(name);
            fs::create_dir(&folder).unwrap();
            Self {
                folder,
                store: Store::default(),
                server: Server::start(),
            }
        }

        fn copy(&self) -> PathBuf {
            self.folder.join("copy")
        }

        /// What the app has after it is opened.
        fn open(&self) -> Plans {
            self.open_at(self.server.address())
        }

        fn open_at(&self, address: String) -> Plans {
            let addresses = Addresses {
                web: address.clone(),
                api: address,
            };
            Plans::with_addresses(self.copy(), Box::new(self.store.clone()), addresses)
        }

        fn prepare(&self, replies: impl IntoIterator<Item = Reply>) {
            for reply in replies {
                self.server.prepare(reply);
            }
        }

        /// The paths asked for since the last call, without their queries.
        fn asked(&self) -> Vec<String> {
            let requests = self.server.requests();
            let path = |path: &str| path.split('?').next().unwrap().to_owned();
            requests.iter().map(|asked| path(&asked.path)).collect()
        }

        fn sign_in(&self, plans: &Plans, account: u64) {
            self.prepare([Reply::ok(CODE), keys("first", 28800), id(account)]);
            plans.start_sign_in().unwrap();
            assert_eq!(plans.check_sign_in().unwrap(), SignIn::SignedIn);
            self.asked();
        }

        /// Puts plans on the device, as an update a while ago would have.
        fn got_plans(&self, account: u64) {
            let copy = Copy::new(self.copy());
            let state = State {
                account,
                repository: Some(REPOSITORY.into()),
                commit: Some("0123".into()),
                got: Some(1_700_000_000),
                left_out: vec!["Garden/what?.md".into()],
            };
            copy.save_state(&state).unwrap();
            write(&self.copy().join("0123"), &[("Garden/Notes.md", "Notes")]);
        }
    }

    impl Drop for Setup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    fn write(folder: &Path, files: &[(&str, &str)]) {
        for (path, contents) in files {
            let file = folder.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, contents).unwrap();
        }
    }

    fn keys(name: &str, last: u64) -> Reply {
        Reply::ok(format!(
            r#"{{"access_token": "{name}", "expires_in": {last},
                "refresh_token": "{name}-renewal", "refresh_token_expires_in": 15897600}}"#
        ))
    }

    fn id(account: u64) -> Reply {
        Reply::ok(format!(r#"{{"id": {account}}}"#))
    }

    fn error(name: &str) -> Reply {
        Reply::ok(format!(r#"{{"error": "{name}"}}"#))
    }

    fn is_empty(shown: &Shown) -> bool {
        shown.folder.is_none()
            && shown.repository.is_none()
            && shown.got.is_none()
            && shown.left_out.is_empty()
    }

    #[test]
    fn a_code_is_checked_until_it_is_approved() {
        let setup = Setup::new();
        let plans = setup.open();
        assert!(!plans.shown().signed_in);
        assert_eq!(plans.check_sign_in().unwrap(), SignIn::Cancelled);
        assert!(setup.asked().is_empty());

        setup.prepare([Reply::ok(CODE)]);
        let code = plans.start_sign_in().unwrap();
        assert_eq!(code.code, "ABCD-1234");
        assert_eq!(code.page, "https://github.example/device");
        assert_eq!(code.check_every, Duration::from_secs(5));

        setup.prepare([
            error("authorization_pending"),
            error("slow_down"),
            error("authorization_pending"),
        ]);
        for seconds in [5, 10, 10] {
            let waiting = SignIn::Waiting(Duration::from_secs(seconds));
            assert_eq!(plans.check_sign_in().unwrap(), waiting);
        }

        // GitHub gives the keys once, so trouble after that must not lose them.
        setup.prepare([keys("first", 28800), Reply::new(502, &[], "")]);
        assert!(matches!(plans.check_sign_in(), Err(Problem::GitHub(_))));
        assert!(!plans.shown().signed_in);
        setup.asked();
        setup.prepare([id(7)]);
        assert_eq!(plans.check_sign_in().unwrap(), SignIn::SignedIn);
        assert_eq!(setup.asked(), ["/user"]);
        assert!(plans.shown().signed_in);

        for (answer, result) in [
            ("access_denied", SignIn::Refused),
            ("expired_token", SignIn::RanOut),
        ] {
            setup.prepare([Reply::ok(CODE), error(answer)]);
            plans.start_sign_in().unwrap();
            assert_eq!(plans.check_sign_in().unwrap(), result);
            assert_eq!(plans.check_sign_in().unwrap(), SignIn::Cancelled);
        }
    }

    #[test]
    fn an_approval_after_cancelling_stores_nothing() {
        const PAUSE: Duration = Duration::from_millis(20);
        // Cancelled while GitHub answers the check, and while it names the account.
        for (replies, last_request) in [
            (
                vec![keys("first", 28800).slowly(PAUSE)],
                "/login/oauth/access_token",
            ),
            (vec![keys("first", 28800), id(7).slowly(PAUSE)], "/user"),
        ] {
            let setup = Setup::new();
            let plans = setup.open();
            setup.prepare([Reply::ok(CODE)]);
            plans.start_sign_in().unwrap();
            setup.asked();

            setup.prepare(replies);
            thread::scope(|scope| {
                let check = scope.spawn(|| plans.check_sign_in());
                while !setup.asked().iter().any(|path| path == last_request) {
                    thread::sleep(Duration::from_millis(1));
                }
                plans.cancel_sign_in();
                assert!(!check.is_finished(), "cancelling had to wait");
                assert_eq!(check.join().unwrap().unwrap(), SignIn::Cancelled);
            });

            assert!(!plans.shown().signed_in);
            assert!(setup.store.load().unwrap().is_none());
            assert!(!setup.copy().exists());
        }
    }

    #[test]
    fn another_account_starts_empty() {
        let setup = Setup::new();
        let plans = setup.open();
        setup.sign_in(&plans, 7);
        setup.got_plans(7);

        // The same account keeps its plans.
        setup.sign_in(&plans, 7);
        let shown = plans.shown();
        assert!(shown.folder.is_some());
        assert_eq!(shown.repository.as_deref(), Some(REPOSITORY));

        setup.sign_in(&plans, 8);
        let shown = plans.shown();
        assert!(shown.signed_in);
        assert!(is_empty(&shown), "{shown:?}");
        assert!(!setup.copy().join("0123").exists());
    }

    #[test]
    fn signing_out_leaves_nothing() {
        let setup = Setup::new();
        let plans = setup.open();
        setup.sign_in(&plans, 7);
        setup.got_plans(7);

        // A sign-in that can't be deleted leaves everything as it was.
        setup.store.set_locked(true);
        assert!(plans.sign_out().is_err());
        let shown = plans.shown();
        assert!(shown.signed_in && shown.folder.is_some());

        setup.store.set_locked(false);
        setup.prepare([Reply::ok(CODE)]);
        plans.start_sign_in().unwrap();
        setup.asked();
        plans.sign_out().unwrap();
        assert!(setup.store.load().unwrap().is_none());
        assert!(!setup.copy().exists());
        let shown = plans.shown();
        assert!(!shown.signed_in && is_empty(&shown), "{shown:?}");
        // The sign-in that was under way is over too.
        assert_eq!(plans.check_sign_in().unwrap(), SignIn::Cancelled);
        assert!(setup.asked().is_empty());
    }

    #[test]
    fn stays_signed_in_and_shows_the_last_plans() {
        let setup = Setup::new();
        setup.sign_in(&setup.open(), 7);
        setup.got_plans(7);

        let shown = setup.open().shown();
        assert!(shown.signed_in);
        assert_eq!(shown.folder, Some(setup.copy().join("0123")));
        assert_eq!(shown.repository.as_deref(), Some(REPOSITORY));
        let got = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        assert_eq!(shown.got, Some(got));
        assert_eq!(shown.left_out, ["Garden/what?.md"]);
        assert!(setup.asked().is_empty());

        // A stored sign-in that can't be read counts as none.
        setup.store.save(b"not a sign-in").unwrap();
        assert!(!setup.open().shown().signed_in);
    }

    #[test]
    fn the_access_page_is_on_github() {
        let setup = Setup::new();
        let plans = Plans::new(setup.copy(), Box::new(setup.store.clone()));
        assert_eq!(
            plans.access_page(),
            format!("https://github.com/apps/{SHORT_NAME}/installations/new")
        );
    }
}
