//! What an app calls: signing in, getting the plans and the pull requests, and
//! signing out.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use plan_reader::{PullRequests, RepositoryPulls};

use crate::copy::{Copy, State};
use crate::github::{Answer, Code, GitHub, Keys};
use crate::products::{
    checked, holds_plans, same, suggested_code, suggested_name, Product, ProductProblem, Products,
};
use crate::pulls::{Run, Stop};
use crate::{Addresses, Problem, RepositoryProblem, SignInStore, CLIENT_ID, SHORT_NAME};

/// What can be shown now, without asking GitHub.
#[derive(Debug)]
pub struct Shown {
    pub signed_in: bool,
    /// The folder to read with `plan_reader`.
    pub folder: Option<PathBuf>,
    /// The product that the plans belong to. `None` before one is added, and after the
    /// shown one was removed.
    pub product: Option<Product>,
    /// The names of the other products on this device.
    pub others: Vec<String>,
    /// The code repositories that the plans name although the product has another one,
    /// in small letters.
    pub other_code: Vec<String>,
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

/// What an update found.
#[derive(Debug, PartialEq, Eq)]
pub enum Updated {
    Current,
    /// No product is shown, so there is nothing to get.
    NoRepository,
}

/// The repositories that a product can be linked to, as "owner/name".
#[derive(Debug, PartialEq, Eq)]
pub struct Linkable {
    /// Those with plans that belong to no product yet.
    pub plans: Vec<String>,
    /// All others that were chosen for Tatty. A public one can be linked without that.
    pub code: Vec<String>,
}

impl Linkable {
    /// The code repository that is named like this one with plans.
    pub fn code_for(&self, plans: &str) -> Option<&str> {
        let code = self.code.iter().map(String::as_str);
        code.into_iter()
            .find(|code| same(code, suggested_code(plans)))
    }
}

/// The plans, for one person on one device.
///
/// When more than one lock is needed, `device` comes first and the copy's own
/// lock last. `runs` is only held for a moment, and nothing else is locked then.
pub struct Plans {
    github: GitHub,
    access_page: String,
    /// Never held during a request, so that cancelling doesn't have to wait.
    sign_ins: Mutex<SignIns>,
    /// Held from start to end, so that only one thing at a time changes it.
    device: Mutex<Device>,
    /// The one that `device` changes, for reading without waiting for `device`.
    copy: Arc<Copy>,
    runs: Mutex<Runs>,
}

/// The updates of the progress, and how the last one went.
#[derive(Default)]
struct Runs {
    /// The number of the newest one. An older one is over.
    newest: u64,
    /// The repositories that were read the last time.
    current: BTreeSet<String>,
    /// Those that couldn't be, with the page on GitHub that helps, if there is one.
    problems: BTreeMap<String, (RepositoryProblem, Option<String>)>,
}

impl Runs {
    /// Ends the one that is under way, and forgets how the last one went.
    fn end(&mut self) {
        *self = Self {
            newest: self.newest + 1,
            ..Self::default()
        };
    }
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
    copy: Arc<Copy>,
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
        let copy = Arc::new(Copy::new(folder));
        Self {
            access_page: format!("{}/apps/{SHORT_NAME}/installations/new", addresses.web),
            github: GitHub::new(addresses, CLIENT_ID),
            sign_ins: Mutex::default(),
            device: Mutex::new(Device {
                keys,
                store,
                copy: copy.clone(),
            }),
            copy,
            runs: Mutex::default(),
        }
    }

    /// Makes no request, but waits for an update that is under way.
    pub fn shown(&self) -> Shown {
        let device = lock(&self.device);
        let state = device.copy.state().unwrap_or_default();
        let (shown, others): (Vec<_>, Vec<_>) = device
            .products()
            .into_iter()
            .partition(|product| state.holds(&product.plans));
        let product = shown.into_iter().next();
        let code = product.as_ref().and_then(|product| product.code.as_ref());
        // One that can't be read is a problem of whoever reads the plans.
        let mut other_code = device.named_code().unwrap_or_default();
        other_code.retain(|named| code.is_some_and(|code| !same(named, code)));
        Shown {
            signed_in: device.keys.is_some(),
            folder: device.copy.folder(),
            product,
            others: others.into_iter().map(|product| product.name).collect(),
            other_code: other_code.into_iter().collect(),
            got: state
                .got
                .and_then(|got| UNIX_EPOCH.checked_add(Duration::from_secs(got))),
            left_out: state.left_out,
        }
    }

    /// Lends the folder with the plans on this device, and `None` without any.
    /// It stays whole until `work` is done. Doesn't wait for GitHub.
    ///
    /// New plans are put in use only after `work`, so it should be short. It
    /// must not call anything else here, which could then wait for itself.
    pub fn read<T>(&self, work: impl FnOnce(Option<&Path>) -> T) -> T {
        self.copy.read(work)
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
        // It could be another account's.
        lock(&self.runs).end();
        device.sign_in(account?, keys)?;
        sign_ins.under_way = None;
        Ok(SignIn::SignedIn)
    }

    pub fn cancel_sign_in(&self) {
        lock(&self.sign_ins).under_way = None;
    }

    /// Gets the current plans. After a problem, the ones from before stay.
    pub fn update(&self) -> Result<Updated, Problem> {
        let mut device = lock(&self.device);
        let updated = device.update(&self.github);
        if matches!(updated, Err(Problem::SignInEnded)) {
            device.forget_keys();
        }
        updated
    }

    /// What a new product can be linked to.
    pub fn linkable(&self) -> Result<Linkable, Problem> {
        let mut device = lock(&self.device);
        let found = device.ask(&self.github, |keys| self.github.chosen_repositories(keys));
        if matches!(found, Err(Problem::SignInEnded)) {
            device.forget_keys();
        }
        let linked = device.products();
        let (mut plans, code): (Vec<_>, Vec<_>) =
            found?.into_iter().partition(|name| holds_plans(name));
        plans.retain(|name| !linked.iter().any(|product| same(&product.plans, name)));
        Ok(Linkable { plans, code })
    }

    /// The products on this device, by name. Makes no request.
    pub fn products(&self) -> Vec<Product> {
        lock(&self.device).products()
    }

    /// Gets the plans of a new product, and then keeps and shows it. After a problem,
    /// everything stays as it was.
    pub fn add(&self, product: &Product) -> Result<(), ProductProblem> {
        let mut device = lock(&self.device);
        let added = device.add(&self.github, product);
        match added {
            Ok(()) => lock(&self.runs).end(),
            Err(ProductProblem::Other(Problem::SignInEnded)) => device.forget_keys(),
            Err(_) => {}
        }
        added
    }

    /// Gives the product with this name another name and another code repository. Its
    /// plans repository stays, whatever `product` says.
    pub fn edit(&self, name: &str, product: &Product) -> Result<(), ProductProblem> {
        let mut device = lock(&self.device);
        let edited = device.edit(&self.github, name, product);
        if let Err(ProductProblem::Other(Problem::SignInEnded)) = edited {
            device.forget_keys();
        }
        edited
    }

    /// Deletes a product from this device, with its plans and its progress. Makes no
    /// request.
    pub fn remove(&self, name: &str) -> Result<(), ProductProblem> {
        let mut device = lock(&self.device);
        // One that is under way could write the progress again.
        lock(&self.runs).end();
        device.remove(name)
    }

    /// Gets the plans of another product, by its plans repository. They then take the
    /// place of the ones on this device. After a problem, everything stays as it was.
    pub fn change_to(&self, repository: &str) -> Result<Updated, Problem> {
        let mut device = lock(&self.device);
        let mut products = device.products().into_iter();
        if !products.any(|product| product.plans == repository) {
            let reason = io::Error::other("there is no product with these plans");
            return Err(reason.into());
        }
        let updated = device
            .state(&self.github)
            .and_then(|state| device.get(&self.github, state, repository.into()));
        match updated {
            Ok(_) => lock(&self.runs).end(),
            Err(Problem::SignInEnded) => device.forget_keys(),
            // No access to this one says nothing about the one that is shown.
            Err(_) => {}
        }
        updated
    }

    /// Gets the pull requests that tell how far the plans on this device are built. Also
    /// reads the product's code repository before a plan names it, to see whether Tatty
    /// has the access.
    /// What was got before stays for each repository that can't be read. A later call,
    /// [`add`](Self::add), [`change_to`](Self::change_to), [`remove`](Self::remove) and
    /// [`sign_out`](Self::sign_out) end it.
    ///
    /// Everything else here works meanwhile, because `device` is held only to get
    /// keys and to keep the result of one repository.
    pub fn update_progress(&self) -> Result<(), Problem> {
        let number = {
            let mut runs = lock(&self.runs);
            runs.newest += 1;
            runs.newest
        };
        let repositories = lock(&self.device).code()?;
        match self.run(number, &repositories) {
            Ok(()) | Err(Stop::Over) => Ok(()),
            Err(Stop::Problem(problem)) => {
                if matches!(problem, Problem::SignInEnded) {
                    let _ = self.keep(number, |device| {
                        device.forget_keys();
                        Ok(())
                    });
                }
                Err(problem)
            }
        }
    }

    fn run(&self, number: u64, repositories: &BTreeSet<String>) -> Result<(), Stop> {
        let keys = |refused: Option<&Keys>| {
            let mut device = lock(&self.device);
            self.check_run(number)?;
            Ok(device.working_keys(&self.github, refused)?)
        };
        let mut run = Run::new(&self.github, &keys);
        for repository in repositories {
            let kept = self.copy.progress().remove(repository);
            let read = run.read(repository, kept, now()).and_then(|new| {
                self.keep(number, |device| {
                    let mut progress = device.copy.progress();
                    progress.retain(|name, _| repositories.contains(name));
                    progress.insert(repository.clone(), new);
                    device.copy.save_progress(&progress)
                })
            });
            let result = match read {
                Err(Stop::Problem(Problem::NoAccess)) => {
                    run.why_no_access(repository, &self.access_page)
                }
                Err(stop) => Err(stop),
                Ok(()) => {
                    self.note(number, |runs| {
                        runs.problems.remove(repository);
                        runs.current.insert(repository.clone());
                    })?;
                    continue;
                }
            };
            let (problem, page) = match result {
                Ok(found) => found,
                Err(Stop::Over) => return Err(Stop::Over),
                Err(Stop::Problem(problem)) => {
                    // These two hold for every repository that is still to come.
                    if matches!(problem, Problem::Unreachable | Problem::SignInEnded) {
                        self.note(number, |runs| {
                            for left in repositories.range(repository.clone()..) {
                                let problem = RepositoryProblem::Other(problem.clone());
                                runs.current.remove(left);
                                runs.problems.insert(left.clone(), (problem, None));
                            }
                        })?;
                        return Err(problem.into());
                    }
                    (RepositoryProblem::Other(problem), None)
                }
            };
            self.note(number, |runs| {
                runs.current.remove(repository);
                runs.problems.insert(repository.clone(), (problem, page));
            })?;
        }
        // What no plan needs any more has no problem either.
        self.note(number, |runs| {
            runs.problems.retain(|name, _| repositories.contains(name));
        })
    }

    /// Fails once the run with this number is over.
    fn check_run(&self, number: u64) -> Result<(), Stop> {
        self.note(number, |_| ())
    }

    /// Notes how a run goes, unless it is over.
    fn note(&self, number: u64, change: impl FnOnce(&mut Runs)) -> Result<(), Stop> {
        let mut runs = lock(&self.runs);
        if runs.newest != number {
            return Err(Stop::Over);
        }
        change(&mut runs);
        Ok(())
    }

    /// Changes what the device keeps, unless the run with this number is over. What
    /// ends a run holds `device` too, so nothing is written after a sign-out.
    fn keep(
        &self,
        number: u64,
        change: impl FnOnce(&mut Device) -> io::Result<()>,
    ) -> Result<(), Stop> {
        let mut device = lock(&self.device);
        self.check_run(number)?;
        Ok(change(&mut device).map_err(Problem::from)?)
    }

    /// The pull requests that this device keeps. Makes no request.
    pub fn pull_requests(&self) -> PullRequests {
        let progress = self.copy.progress();
        let runs = lock(&self.runs);
        progress
            .into_iter()
            .map(|(repository, kept)| {
                let pulls = RepositoryPulls {
                    got: kept.got,
                    pulls: kept.pulls,
                    current: runs.current.contains(&repository),
                };
                (repository, pulls)
            })
            .collect()
    }

    /// Why the pull requests of a repository couldn't be read the last time, by the
    /// repository's name in small letters.
    pub fn progress_problems(&self) -> BTreeMap<String, RepositoryProblem> {
        let runs = lock(&self.runs);
        let problems = runs.problems.iter();
        problems
            .map(|(repository, (problem, _))| (repository.clone(), problem.clone()))
            .collect()
    }

    /// Where the person gives Tatty the access to a repository that it lacks.
    pub fn repository_access_page(&self, repository: &str) -> Option<String> {
        lock(&self.runs).problems.get(repository)?.1.clone()
    }

    /// Deletes the sign-in, the products, the plans and the progress from the device.
    /// Makes no request.
    pub fn sign_out(&self) -> io::Result<()> {
        let mut device = lock(&self.device);
        lock(&self.runs).end();
        device.store.clear()?;
        let cleared = device.copy.clear();
        // Also when that failed, because the stored sign-in is gone.
        device.keys = None;
        self.cancel_sign_in();
        cleared
    }

    /// Where the person chooses the repositories that Tatty may read.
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

    fn state(&mut self, github: &GitHub) -> Result<State, Problem> {
        if let Some(state) = self.copy.state() {
            return Ok(state);
        }
        // The state got lost, so nothing says whose plans these are.
        let state = State {
            account: self.ask(github, |keys| github.account(keys))?,
            ..State::default()
        };
        self.copy.save_state(&state)?;
        Ok(state)
    }

    /// The products of the account, by name. Without a list, a device from before there
    /// was one still has the repository of its plans, which makes a product.
    fn products(&self) -> Vec<Product> {
        let Some(state) = self.copy.state() else {
            return Vec::new();
        };
        let kept = self.copy.products();
        let mut products = kept
            .filter(|kept| kept.account == state.account)
            .map(|kept| kept.products)
            .unwrap_or_default();
        if let Some(plans) = state.repository {
            if !products.iter().any(|product| product.plans == plans) {
                let mut name = suggested_name(&plans);
                if products.iter().any(|product| same(&product.name, &name)) {
                    name.clone_from(&plans);
                }
                products.push(Product {
                    name,
                    plans,
                    code: None,
                });
            }
        }
        products.sort_by_key(|product| product.name.to_lowercase());
        products
    }

    fn save_products(&self, account: u64, products: Vec<Product>) -> io::Result<()> {
        self.copy.save_products(&Products { account, products })
    }

    fn add(&mut self, github: &GitHub, product: &Product) -> Result<(), ProductProblem> {
        let state = self.state(github)?;
        let account = state.account;
        let mut products = self.products();
        let product = checked(product, &products)?;
        self.check_code(github, &product)?;
        self.get(github, state, product.plans.clone())?;
        products.push(product);
        Ok(self.save_products(account, products)?)
    }

    fn edit(
        &mut self,
        github: &GitHub,
        name: &str,
        product: &Product,
    ) -> Result<(), ProductProblem> {
        let account = self.state(github)?.account;
        let (before, mut products) = self.take(name)?;
        let product = Product {
            plans: before.plans,
            ..product.clone()
        };
        let product = checked(&product, &products)?;
        if product.code != before.code {
            self.check_code(github, &product)?;
        }
        products.push(product);
        Ok(self.save_products(account, products)?)
    }

    fn remove(&mut self, name: &str) -> Result<(), ProductProblem> {
        let (product, products) = self.take(name)?;
        let state = self.copy.state().unwrap_or_default();
        if state.holds(&product.plans) {
            self.copy.clear_plans(state.account)?;
        } else {
            // Something of it can be left from when it was shown.
            let needed = self.code()?;
            let mut progress = self.copy.progress();
            let before = progress.len();
            progress.retain(|repository, _| needed.contains(repository));
            if progress.len() < before {
                self.copy.save_progress(&progress)?;
            }
        }
        Ok(self.save_products(state.account, products)?)
    }

    /// The product with this name, and the others.
    fn take(&self, name: &str) -> Result<(Product, Vec<Product>), ProductProblem> {
        let mut products = self.products();
        let found = products.iter().position(|product| product.name == name);
        let product = products.remove(found.ok_or(ProductProblem::Missing)?);
        Ok((product, products))
    }

    fn check_code(&mut self, github: &GitHub, product: &Product) -> Result<(), ProductProblem> {
        let code = product.code.clone().unwrap_or_default();
        match self.ask(github, |keys| github.check_access(keys, &code)) {
            Err(Problem::NoAccess) => Err(ProductProblem::CodeUnreadable(code)),
            other => Ok(other?),
        }
    }

    /// The code repositories that the plans name, in small letters.
    fn named_code(&self) -> io::Result<BTreeSet<String>> {
        let named = self
            .copy
            .read(|folder| folder.map(plan_reader::code_repositories));
        Ok(named.transpose()?.unwrap_or_default())
    }

    /// The same, and the one of the product that is shown.
    fn code(&self) -> io::Result<BTreeSet<String>> {
        let mut code = self.named_code()?;
        let state = self.copy.state().unwrap_or_default();
        let mut products = self.products().into_iter();
        let shown = products.find(|product| state.holds(&product.plans));
        code.extend(shown.and_then(|shown| Some(shown.code?.to_ascii_lowercase())));
        Ok(code)
    }

    fn update(&mut self, github: &GitHub) -> Result<Updated, Problem> {
        let state = self.state(github)?;
        match state.repository.clone() {
            Some(repository) => self.get(github, state, repository),
            None => Ok(Updated::NoRepository),
        }
    }

    /// Gets the current plans of a repository. `state` is the one from before. The
    /// repository is saved only together with its plans, so that the state never names
    /// the wrong one for them.
    fn get(
        &mut self,
        github: &GitHub,
        state: State,
        repository: String,
    ) -> Result<Updated, Problem> {
        let newest = self.ask(github, |keys| github.newest_commit(keys, &repository))?;
        let got = Some(now());
        match newest {
            Some(commit)
                if state.commit.as_ref() == Some(&commit)
                    && state.repository.as_ref() == Some(&repository)
                    && self.copy.folder().is_some() =>
            {
                self.copy.save_state(&State { got, ..state })?;
            }
            Some(commit) => {
                let archive =
                    self.ask(github, |keys| github.archive(keys, &repository, &commit))?;
                let mut download = Download {
                    from: archive,
                    broke_off: false,
                };
                let new = State {
                    account: state.account,
                    repository: Some(repository),
                    commit: Some(commit),
                    got,
                    left_out: Vec::new(),
                };
                self.copy
                    .replace(new, &mut download)
                    .map_err(|problem| match problem {
                        Problem::Archive(_) if download.broke_off => Problem::Unreachable,
                        other => other,
                    })?;
            }
            None => self.copy.save_state(&State {
                account: state.account,
                repository: Some(repository),
                got,
                ..State::default()
            })?,
        }
        Ok(Updated::Current)
    }

    /// Makes a request with keys that still work. If GitHub refuses them all the
    /// same, it is made once more with new ones.
    fn ask<T>(
        &mut self,
        github: &GitHub,
        request: impl Fn(&Keys) -> Result<T, Problem>,
    ) -> Result<T, Problem> {
        let keys = self.working_keys(github, None)?;
        match request(&keys) {
            Err(Problem::SignInEnded) => request(&self.working_keys(github, Some(&keys))?),
            other => other,
        }
    }

    /// The keys, renewed if they are about to end or are the ones that GitHub
    /// `refused`. Somebody else may have renewed those already.
    fn working_keys(&mut self, github: &GitHub, refused: Option<&Keys>) -> Result<Keys, Problem> {
        let keys = self.keys.clone().ok_or(Problem::SignInEnded)?;
        let refused = refused.is_some_and(|refused| refused.access == keys.access);
        if refused || keys.access_ends <= now().saturating_add(60) {
            return self.renew(github, &keys);
        }
        Ok(keys)
    }

    fn renew(&mut self, github: &GitHub, keys: &Keys) -> Result<Keys, Problem> {
        let new = github.renew(keys)?;
        // The old ones have stopped working. If the new ones can't be stored,
        // they still do until the app is closed.
        let _ = self.save_keys(&new);
        self.keys = Some(new.clone());
        Ok(new)
    }

    /// GitHub has ended the sign-in. The plans stay.
    fn forget_keys(&mut self) {
        // Without keys, the store may hold some that it couldn't read before.
        if self.keys.take().is_some() {
            // If this fails, GitHub refuses them again after the next start.
            let _ = self.store.clear();
        }
    }

    fn save_keys(&self, keys: &Keys) -> io::Result<()> {
        self.store.save(&serde_json::to_vec(keys)?)
    }
}

/// Notes whether a download broke off. Without that, it would look like a
/// broken archive.
struct Download<R> {
    from: R,
    broke_off: bool,
}

impl<R: Read> Read for Download<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let result = self.from.read(buffer);
        if let Err(error) = &result {
            self.broke_off |= error.kind() != io::ErrorKind::Interrupted;
        }
        result
    }
}

/// In seconds since 1970.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// A panic elsewhere doesn't matter here: what is on the disk is always whole.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::server::{Reply, Server};
    use flate2::{write::GzEncoder, Compression};
    use std::fs;
    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::thread;

    const CODE: &str = r#"{"user_code": "ABCD-1234", "device_code": "the-device",
        "verification_uri": "https://github.example/device", "interval": 5, "expires_in": 900}"#;
    const REPOSITORY: &str = "someone/tatty-plans";
    const OTHER: &str = "another/tatty-plans";
    /// When the plans in `got_plans` were got.
    const EARLIER: u64 = 1_700_000_000;

    const FILES: &[(&str, &str)] = &[
        (
            "Garden/GDN-4 Watering/GDN-4 Watering - Tech Plan.md",
            "- **Status:** Signed off\n",
        ),
        (
            "Garden/GDN-2 Seeds/GDN-2 Seeds - Tech Plan.md",
            "- **Status:** Draft\n",
        ),
        (
            "Kitchen/Recipes/Recipes - Tech Plan.md",
            "- **Status:** Shipped\n",
        ),
        ("Kitchen/Ideas.md", "# Ideas\n"),
    ];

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

        /// The stored key, if there is one.
        fn access(&self) -> Option<String> {
            let stored = self.load().unwrap()?;
            Some(serde_json::from_slice::<Keys>(&stored).ok()?.access)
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

        /// Signs in and gets `FILES` as the commit `aaa…`.
        fn sign_in_and_update(&self, plans: &Plans) {
            self.sign_in(plans, 7);
            self.link(REPOSITORY);
            self.prepare([commit('a'), Reply::ok(archive(FILES))]);
            assert_eq!(plans.update().unwrap(), Updated::Current);
            self.asked();
        }

        /// Links the plans as a version without products did.
        fn link(&self, repository: &str) {
            let copy = Copy::new(self.copy());
            let state = State {
                repository: Some(repository.into()),
                ..copy.state().unwrap()
            };
            copy.save_state(&state).unwrap();
        }

        /// Makes it seem that the plans were got a while ago.
        fn set_back_the_time(&self) {
            let copy = Copy::new(self.copy());
            let state = copy.state().unwrap();
            copy.save_state(&State {
                got: Some(EARLIER),
                ..state
            })
            .unwrap();
        }

        /// Puts plans on the device, as an update a while ago would have.
        fn got_plans(&self, account: u64) {
            let copy = Copy::new(self.copy());
            let state = State {
                account,
                repository: Some(REPOSITORY.into()),
                commit: Some("0123".into()),
                got: Some(EARLIER),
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

    /// GitHub's answers when Tatty may read these repositories.
    fn found(repositories: &[&str]) -> Vec<Reply> {
        let repositories: Vec<_> = repositories
            .iter()
            .map(|full| serde_json::json!({ "full_name": full }))
            .collect();
        vec![
            Reply::ok(r#"{"installations": [{"id": 1}]}"#),
            Reply::ok(serde_json::json!({ "repositories": repositories }).to_string()),
        ]
    }

    /// The newest commit, with a name that is one letter over and over.
    fn commit(letter: char) -> Reply {
        Reply::ok(name(letter))
    }

    fn name(letter: char) -> String {
        letter.to_string().repeat(40)
    }

    fn refused() -> Reply {
        Reply::new(401, &[], "{}")
    }

    fn archive(files: &[(&str, &str)]) -> Vec<u8> {
        let encoder = GzEncoder::new(Vec::new(), Compression::default());
        let mut archive = tar::Builder::new(encoder);
        for (path, contents) in files {
            let mut header = tar::Header::new_ustar();
            header.set_mode(0o644);
            header.set_size(contents.len() as u64);
            let path = format!("someone-tatty-plans-0123456/{path}");
            archive
                .append_data(&mut header, path, contents.as_bytes())
                .unwrap();
        }
        archive.into_inner().unwrap().finish().unwrap()
    }

    /// Where the newest commit and an archive are asked for.
    fn commit_path(repository: &str) -> String {
        format!("/repos/{repository}/commits/main")
    }

    fn archive_path(repository: &str, letter: char) -> String {
        format!("/repos/{repository}/tarball/{}", name(letter))
    }

    /// The names of the features listed.
    fn listed(plans: &Plans) -> Vec<String> {
        let folder = plans.shown().folder.expect("no plans to show");
        let projects = plan_reader::read_plans(&folder, &PullRequests::new()).unwrap();
        let features = projects.into_iter().flat_map(|project| project.features);
        features.map(|feature| feature.name).collect()
    }

    fn product(name: &str, plans: &str, code: &str) -> Product {
        Product {
            name: name.into(),
            plans: plans.into(),
            code: Some(code.into()),
        }
    }

    /// GitHub's answer about a code repository that Tatty can read.
    fn readable() -> Reply {
        Reply::ok("{}")
    }

    fn earlier() -> Option<SystemTime> {
        Some(UNIX_EPOCH + Duration::from_secs(EARLIER))
    }

    fn is_empty(shown: &Shown) -> bool {
        shown.folder.is_none()
            && shown.product.is_none()
            && shown.others.is_empty()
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
        assert_eq!(shown.product.unwrap().plans, REPOSITORY);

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
        setup.sign_in_and_update(&setup.open());
        let reopened = setup.open();
        assert!(reopened.shown().signed_in);
        assert_eq!(
            listed(&reopened),
            ["GDN-2 Seeds", "GDN-4 Watering", "Recipes"]
        );
        assert!(setup.asked().is_empty());

        setup.got_plans(7);
        let shown = setup.open().shown();
        assert!(shown.signed_in);
        assert_eq!(shown.folder, Some(setup.copy().join("0123")));
        assert_eq!(shown.product.unwrap().plans, REPOSITORY);
        assert_eq!(shown.got, earlier());
        assert_eq!(shown.left_out, ["Garden/what?.md"]);
        assert!(setup.asked().is_empty());

        // A stored sign-in that can't be read counts as none.
        setup.store.save(b"not a sign-in").unwrap();
        assert!(!setup.open().shown().signed_in);
    }

    #[test]
    fn an_update_lists_what_the_reader_lists() {
        let setup = Setup::new();
        let plans = setup.open();
        assert!(matches!(plans.update(), Err(Problem::SignInEnded)));
        assert!(setup.asked().is_empty());

        let before = SystemTime::now() - Duration::from_secs(1);
        setup.sign_in_and_update(&plans);
        let shown = plans.shown();
        assert!(shown.got.unwrap() >= before && shown.got.unwrap() <= SystemTime::now());
        assert_eq!(shown.product.unwrap().plans, REPOSITORY);

        let folder = setup.folder.join("by hand");
        write(&folder, FILES);
        let expected = plan_reader::read_plans(&folder, &PullRequests::new()).unwrap();
        assert_eq!(expected.len(), 2);
        assert_eq!(
            plan_reader::read_plans(&shown.folder.unwrap(), &PullRequests::new()).unwrap(),
            expected
        );
    }

    #[test]
    fn an_unchanged_version_is_not_downloaded_again() {
        let setup = Setup::new();
        let plans = setup.open();
        setup.sign_in_and_update(&plans);
        setup.set_back_the_time();
        assert_eq!(plans.shown().got, earlier());

        setup.prepare([commit('a')]);
        assert_eq!(plans.update().unwrap(), Updated::Current);
        assert_eq!(setup.asked(), [commit_path(REPOSITORY)]);
        assert!(plans.shown().got > earlier());
        assert_eq!(listed(&plans).len(), 3);

        setup.set_back_the_time();
        setup.prepare([commit('b'), Reply::ok(archive(&FILES[..1]))]);
        assert_eq!(plans.update().unwrap(), Updated::Current);
        assert_eq!(
            setup.asked(),
            [commit_path(REPOSITORY), archive_path(REPOSITORY, 'b')]
        );
        assert!(plans.shown().got > earlier());
        assert_eq!(listed(&plans), ["GDN-4 Watering"]);

        // If its folder is gone, the same version is needed again.
        fs::remove_dir_all(plans.shown().folder.unwrap()).unwrap();
        setup.prepare([commit('b'), Reply::ok(archive(&FILES[..1]))]);
        assert_eq!(plans.update().unwrap(), Updated::Current);
        assert_eq!(listed(&plans), ["GDN-4 Watering"]);

        // A repository can also have no commit.
        setup.set_back_the_time();
        setup.prepare([Reply::new(409, &[], "{}")]);
        assert_eq!(plans.update().unwrap(), Updated::Current);
        let shown = plans.shown();
        assert!(shown.folder.is_none() && shown.got > earlier());
    }

    /// The names of the products: the shown one, and the others.
    fn names(plans: &Plans) -> (Option<String>, Vec<String>) {
        let shown = plans.shown();
        (shown.product.map(|product| product.name), shown.others)
    }

    #[test]
    fn nothing_is_linked_until_a_product_is_added() {
        let setup = Setup::new();
        let plans = setup.open();
        setup.sign_in(&plans, 7);
        assert_eq!(plans.update().unwrap(), Updated::NoRepository);
        assert!(setup.asked().is_empty());

        // Only names with the ending are for plans, in any capitals.
        setup.prepare(found(&[
            "someone/recipe-app-plans",
            "someone/Tatty-Plans",
            "someone/plans-old",
            "someone/kitchen",
            "someone/Recipe-App",
        ]));
        let linkable = plans.linkable().unwrap();
        let expected = ["someone/Tatty-Plans", "someone/recipe-app-plans"];
        assert_eq!(linkable.plans, expected);
        let expected = ["someone/Recipe-App", "someone/kitchen", "someone/plans-old"];
        assert_eq!(linkable.code, expected);
        let code = |plans| linkable.code_for(plans);
        assert_eq!(code("someone/recipe-app-plans"), Some("someone/Recipe-App"));
        assert_eq!(code("someone/Tatty-Plans"), None);
        assert!(is_empty(&plans.shown()));
        setup.asked();

        let recipes = product("Recipes", "someone/recipe-app-plans", "someone/kitchen");
        setup.prepare([readable(), commit('a'), Reply::ok(archive(FILES))]);
        plans.add(&recipes).unwrap();
        assert_eq!(
            setup.asked(),
            [
                "/repos/someone/kitchen".to_owned(),
                commit_path(&recipes.plans),
                archive_path(&recipes.plans, 'a'),
            ]
        );
        assert_eq!(plans.shown().product, Some(recipes.clone()));
        assert_eq!(listed(&plans).len(), 3);

        // One more that Tatty may read isn't added by itself, also after a new start.
        let plans = setup.open();
        setup.prepare([commit('b'), Reply::ok(archive(&FILES[..1]))]);
        assert_eq!(plans.update().unwrap(), Updated::Current);
        assert_eq!(plans.products(), [recipes]);
        setup.prepare(found(&["someone/Recipe-App-plans", "someone/tatty-plans"]));
        assert_eq!(plans.linkable().unwrap().plans, ["someone/tatty-plans"]);
    }

    /// Signs in and adds "Garden", whose plans are `FILES`, and then "Shed", whose
    /// plans are only the first of them.
    fn with_two_products(setup: &Setup, plans: &Plans) {
        setup.sign_in(plans, 7);
        setup.prepare([readable(), commit('a'), Reply::ok(archive(FILES))]);
        let garden = product("Garden", REPOSITORY, "acme/garden");
        plans.add(&garden).unwrap();
        setup.prepare([readable(), commit('b'), Reply::ok(archive(&FILES[..1]))]);
        let shed = product("Shed", OTHER, "acme/shed");
        plans.add(&shed).unwrap();
        setup.asked();
    }

    #[test]
    fn a_product_that_cannot_be_added_changes_nothing() {
        let setup = Setup::new();
        let plans = setup.open();
        with_two_products(&setup, &plans);
        setup.set_back_the_time();
        let unchanged = |plans: &Plans| {
            assert_eq!(names(plans), (Some("Shed".into()), vec!["Garden".into()]));
            assert_eq!(plans.shown().got, earlier());
            assert_eq!(listed(plans), ["GDN-4 Watering"]);
        };
        let kitchen = product("Kitchen", "sam/kitchen-plans", "sam/kitchen");

        // What breaks a rule needs no request.
        let used = plans.add(&product("garden", "sam/kitchen-plans", "sam/kitchen"));
        assert!(matches!(used, Err(ProductProblem::NameUsed(_))));
        let used = plans.add(&product("Kitchen", "Another/tatty-plans", "sam/kitchen"));
        assert!(matches!(used, Err(ProductProblem::PlansUsed(name)) if name == "Shed"));
        assert!(setup.asked().is_empty());
        unchanged(&plans);

        setup.prepare([closed()]);
        let unreadable = plans.add(&kitchen);
        assert!(
            matches!(unreadable, Err(ProductProblem::CodeUnreadable(name)) if name == "sam/kitchen")
        );
        unchanged(&plans);
        for reply in [closed(), Reply::new(502, &[], "")] {
            setup.prepare([readable(), reply]);
            assert!(matches!(plans.add(&kitchen), Err(ProductProblem::Other(_))));
            unchanged(&plans);
        }
        setup.prepare([readable(), commit('c'), Reply::ok("not an archive")]);
        assert!(plans.add(&kitchen).is_err());
        unchanged(&plans);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let nowhere = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let offline = setup.open_at(nowhere);
        assert!(matches!(
            offline.add(&kitchen),
            Err(ProductProblem::Other(Problem::Unreachable))
        ));
        unchanged(&offline);

        // An ended sign-in keeps the products, and the same account finds them again.
        setup.prepare([refused(), error("bad_refresh_token")]);
        assert!(plans.add(&kitchen).is_err());
        assert!(!plans.shown().signed_in);
        unchanged(&plans);
        setup.sign_in(&plans, 7);
        unchanged(&plans);
        setup.sign_in(&plans, 8);
        assert!(is_empty(&plans.shown()) && plans.products().is_empty());
    }

    #[test]
    fn a_product_can_be_changed_and_removed() {
        let setup = Setup::new();
        let plans = setup.open();
        with_two_products(&setup, &plans);
        let progress = BTreeMap::from(["acme/shed", "acme/garden"].map(|name| {
            let kept = crate::copy::Kept {
                got: EARLIER,
                etag: None,
                newest: None,
                pulls: Vec::new(),
            };
            (name.to_owned(), kept)
        }));
        let copy = Copy::new(setup.copy());
        copy.save_progress(&progress).unwrap();

        // A new name needs no request, and its plans repository stays.
        let renamed = product("Tool shed", "sam/other-plans", "acme/shed");
        plans.edit("Shed", &renamed).unwrap();
        assert!(setup.asked().is_empty());
        let shown = plans.shown().product.unwrap();
        assert_eq!(shown, product("Tool shed", OTHER, "acme/shed"));
        assert_eq!(listed(&plans), ["GDN-4 Watering"]);

        // Another code repository has to be one that Tatty can read.
        let moved = product("Tool shed", OTHER, "acme/tools");
        setup.prepare([closed(), readable()]);
        assert!(matches!(
            plans.edit("Tool shed", &moved),
            Err(ProductProblem::CodeUnreadable(_))
        ));
        assert_eq!(plans.shown().product.unwrap(), shown);
        plans.edit("Tool shed", &moved).unwrap();
        assert_eq!(plans.shown().product.unwrap(), moved);
        let used = plans.edit("Tool shed", &product("Garden", OTHER, "acme/tools"));
        assert!(matches!(used, Err(ProductProblem::NameUsed(_))));
        let missing = plans.edit("Shed", &moved);
        assert!(matches!(missing, Err(ProductProblem::Missing)));
        setup.asked();

        // The shown one goes with its plans and its progress.
        plans.remove("Tool shed").unwrap();
        assert_eq!(names(&plans), (None, vec!["Garden".into()]));
        let shown = plans.shown();
        assert!(shown.signed_in && shown.folder.is_none() && shown.got.is_none());
        assert!(plans.pull_requests().is_empty());
        let left = fs::read_dir(setup.copy()).unwrap();
        let mut left: Vec<_> = left.map(|entry| entry.unwrap().file_name()).collect();
        left.sort();
        assert_eq!(left, ["products.json", "state.json"]);
        assert!(setup.asked().is_empty());

        // One that isn't shown leaves the shown one as it is.
        setup.prepare([commit('a'), Reply::ok(archive(FILES))]);
        plans.change_to(REPOSITORY).unwrap();
        setup.prepare([readable(), commit('b'), Reply::ok(archive(&FILES[..1]))]);
        plans.add(&product("Shed", OTHER, "acme/shed")).unwrap();
        copy.save_progress(&progress).unwrap();
        plans.remove("Garden").unwrap();
        assert_eq!(names(&plans), (Some("Shed".into()), Vec::new()));
        assert_eq!(listed(&plans), ["GDN-4 Watering"]);
        let kept: Vec<_> = plans.pull_requests().into_keys().collect();
        assert_eq!(kept, ["acme/shed"]);

        // Nothing but reading was ever asked for.
        let asked = setup.server.requests();
        assert!(!asked.is_empty() && asked.iter().all(|asked| asked.method == "GET"));

        plans.sign_out().unwrap();
        assert!(!setup.copy().exists() && plans.products().is_empty());
    }

    #[test]
    fn a_plan_can_name_another_code_repository() {
        let setup = Setup::new();
        let plans = setup.open();
        setup.sign_in(&plans, 7);
        let files = feature("GDN-1 Tap", "acme/Other");
        let files: Vec<_> = files.iter().map(|(p, t)| (&p[..], &t[..])).collect();
        setup.prepare([readable(), commit('a'), Reply::ok(archive(&files))]);
        plans
            .add(&product("Garden", REPOSITORY, "Acme/Demo"))
            .unwrap();
        assert_eq!(plans.shown().other_code, ["acme/other"]);

        // Both are read.
        setup.prepare(one_pull(4));
        setup.prepare(one_pull(5));
        plans.update_progress().unwrap();
        let both = [row("acme/demo", 4, true), row("acme/other", 5, true)];
        assert_eq!(progress(&plans), both);

        setup.prepare([readable()]);
        plans
            .edit("Garden", &product("Garden", REPOSITORY, "acme/other"))
            .unwrap();
        assert!(plans.shown().other_code.is_empty());
    }

    /// An address that promises a whole archive and closes halfway.
    fn breaks_off(archive: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/archive", listener.local_addr().unwrap());
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let lines = BufReader::new(&stream).lines();
            for line in lines {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            let length = archive.len();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n"
            )
            .unwrap();
            stream.write_all(&archive[..length / 2]).unwrap();
        });
        address
    }

    #[test]
    fn a_failure_keeps_the_last_plans() {
        let setup = Setup::new();
        let plans = setup.open();
        setup.sign_in_and_update(&plans);
        setup.set_back_the_time();
        let unchanged = |plans: &Plans| {
            let shown = plans.shown();
            assert_eq!(shown.got, earlier());
            assert_eq!(shown.product.unwrap().plans, REPOSITORY);
            assert_eq!(shown.folder, Some(setup.copy().join(name('a'))));
            assert_eq!(listed(plans).len(), 3);
        };

        // Out of reach: its port is free again once the listener is dropped.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let nowhere = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let offline = setup.open_at(nowhere);
        assert!(matches!(offline.update(), Err(Problem::Unreachable)));
        assert!(offline.shown().signed_in);
        unchanged(&offline);

        // A download that breaks off is out of reach too.
        let location = breaks_off(archive(FILES));
        let redirect = Reply::new(302, &[("Location", &location)], "");
        setup.prepare([commit('b'), redirect]);
        let result = plans.update();
        assert!(matches!(result, Err(Problem::Unreachable)), "{result:?}");
        unchanged(&plans);

        // One that arrives whole and is no archive isn't.
        setup.prepare([commit('b'), Reply::ok("not an archive")]);
        assert!(matches!(plans.update(), Err(Problem::Archive(_))));
        unchanged(&plans);

        // Access taken away. Each update tries the same one again, and no other.
        setup.asked();
        for _ in 0..2 {
            setup.prepare([closed()]);
            assert!(matches!(plans.update(), Err(Problem::NoAccess)));
            unchanged(&plans);
        }
        let path = commit_path(REPOSITORY);
        assert_eq!(setup.asked(), [path.clone(), path]);

        // Given back, with nothing new and then with something new.
        setup.prepare([commit('a')]);
        assert_eq!(plans.update().unwrap(), Updated::Current);
        assert!(plans.shown().got > earlier());
        setup.prepare([commit('b'), Reply::ok(archive(&FILES[..1]))]);
        assert_eq!(plans.update().unwrap(), Updated::Current);
        assert_eq!(listed(&plans), ["GDN-4 Watering"]);

        // The sign-in ended: the keys go, and the plans stay.
        setup.set_back_the_time();
        setup.prepare([refused(), error("bad_refresh_token")]);
        assert!(matches!(plans.update(), Err(Problem::SignInEnded)));
        assert!(setup.store.load().unwrap().is_none());
        let shown = plans.shown();
        assert!(!shown.signed_in);
        assert_eq!(shown.got, earlier());
        assert_eq!(listed(&plans), ["GDN-4 Watering"]);

        // They are still there after the same account signs in again.
        setup.sign_in(&plans, 7);
        assert_eq!(listed(&plans), ["GDN-4 Watering"]);
    }

    /// Keeps a second product beside the shown one, without getting its plans.
    fn add_other(setup: &Setup) {
        let copy = Copy::new(setup.copy());
        let products = Products {
            account: 7,
            products: vec![
                product("Shed", OTHER, "acme/shed"),
                product("Tatty", REPOSITORY, "acme/demo"),
            ],
        };
        copy.save_products(&products).unwrap();
    }

    #[test]
    fn a_change_takes_the_place_of_the_plans_only_when_they_are_there() {
        let setup = Setup::new();
        let plans = setup.open();
        setup.sign_in_and_update(&plans);
        assert!(plans.change_to(OTHER).is_err());
        assert!(setup.asked().is_empty());
        add_other(&setup);

        setup.prepare([commit('b'), Reply::ok(archive(&FILES[..1]))]);
        assert_eq!(plans.change_to(OTHER).unwrap(), Updated::Current);
        assert_eq!(
            setup.asked(),
            [commit_path(OTHER), archive_path(OTHER, 'b')]
        );
        assert_eq!(names(&plans), (Some("Shed".into()), vec!["Tatty".into()]));
        assert_eq!(listed(&plans), ["GDN-4 Watering"]);

        // It is remembered, and the same commit elsewhere isn't taken for this one.
        let plans = setup.open();
        setup.prepare([commit('b'), Reply::ok(archive(FILES))]);
        assert_eq!(plans.change_to(REPOSITORY).unwrap(), Updated::Current);
        assert_eq!(names(&plans), (Some("Tatty".into()), vec!["Shed".into()]));
        assert_eq!(listed(&plans).len(), 3);
        let folders = fs::read_dir(setup.copy()).unwrap();
        let folders = folders.filter(|entry| entry.as_ref().unwrap().path().is_dir());
        assert_eq!(folders.count(), 1);

        // One without a commit has no plans.
        setup.prepare([Reply::new(409, &[], "{}")]);
        assert_eq!(plans.change_to(OTHER).unwrap(), Updated::Current);
        let shown = plans.shown();
        assert_eq!(shown.product.unwrap().plans, OTHER);
        assert!(shown.folder.is_none() && shown.got.is_some());
    }

    #[test]
    fn a_change_that_fails_leaves_everything() {
        let setup = Setup::new();
        let plans = setup.open();
        with_features(&setup, &plans, &["acme/demo"]);
        add_other(&setup);
        setup.prepare(one_pull(4));
        plans.update_progress().unwrap();
        setup.set_back_the_time();
        let unchanged = |plans: &Plans, current| {
            let shown = plans.shown();
            assert_eq!(shown.got, earlier());
            assert_eq!(shown.product.unwrap().plans, REPOSITORY);
            assert_eq!(listed(plans), ["GDN-1 Tap"]);
            assert_eq!(progress(plans), [row("acme/demo", 4, current)]);
        };

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let nowhere = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let offline = setup.open_at(nowhere);
        assert!(matches!(offline.linkable(), Err(Problem::Unreachable)));
        let result = offline.change_to(OTHER);
        assert!(matches!(result, Err(Problem::Unreachable)));
        unchanged(&offline, false);

        let location = breaks_off(archive(FILES));
        let redirect = Reply::new(302, &[("Location", &location)], "");
        setup.prepare([commit('b'), redirect]);
        let result = plans.change_to(OTHER);
        assert!(matches!(result, Err(Problem::Unreachable)), "{result:?}");
        unchanged(&plans, true);

        // Also if both have the same commit.
        for letter in ['a', 'b'] {
            setup.prepare([commit(letter), Reply::ok("not an archive")]);
            assert!(matches!(plans.change_to(OTHER), Err(Problem::Archive(_))));
            unchanged(&plans, true);
        }

        // No access to the other one says nothing about this one.
        setup.prepare([Reply::new(404, &[], "{}")]);
        assert!(matches!(plans.change_to(OTHER), Err(Problem::NoAccess)));
        unchanged(&plans, true);
        setup.asked();
        setup.prepare([commit('a')]);
        assert_eq!(plans.update().unwrap(), Updated::Current);
        assert_eq!(setup.asked(), [commit_path(REPOSITORY)]);

        // The sign-in ended: the keys go, and the plans stay.
        setup.set_back_the_time();
        setup.prepare([refused(), error("bad_refresh_token")]);
        assert!(matches!(plans.change_to(OTHER), Err(Problem::SignInEnded)));
        assert!(!plans.shown().signed_in && setup.store.load().unwrap().is_none());
        unchanged(&plans, true);
    }

    #[test]
    fn a_device_from_an_earlier_version_keeps_its_repository() {
        let setup = Setup::new();
        setup.sign_in(&setup.open(), 7);
        let state = r#"{"account": 7, "repository": "someone/tatty-plans",
            "commit": "0123", "got": 1700000000, "leftOut": []}"#;
        fs::write(setup.copy().join("state.json"), state).unwrap();
        write(&setup.copy().join("0123"), FILES);
        let plans = setup.open();
        assert_eq!(listed(&plans).len(), 3);
        let before = Product {
            name: "Tatty".into(),
            plans: REPOSITORY.into(),
            code: None,
        };
        assert_eq!(plans.shown().product, Some(before.clone()));
        assert!(plans.shown().other_code.is_empty());
        assert!(setup.asked().is_empty());

        // It doesn't look for others.
        setup.prepare([commit('b'), Reply::ok(archive(&FILES[..1]))]);
        assert_eq!(plans.update().unwrap(), Updated::Current);
        assert_eq!(
            setup.asked(),
            [commit_path(REPOSITORY), archive_path(REPOSITORY, 'b')]
        );
        assert_eq!(plans.products(), [before]);

        // It stays beside a new one, and can be linked to its code.
        setup.prepare([readable(), commit('c'), Reply::ok(archive(FILES))]);
        plans.add(&product("Shed", OTHER, "acme/shed")).unwrap();
        assert_eq!(names(&plans), (Some("Shed".into()), vec!["Tatty".into()]));
        let linked = product("Tatty", REPOSITORY, "someone/tatty");
        setup.prepare([readable()]);
        plans.edit("Tatty", &linked).unwrap();
        assert_eq!(plans.products()[1], linked);
    }

    /// Takes the next request and leaves it without an answer.
    fn next_request(listener: &TcpListener) -> TcpStream {
        let (stream, _) = listener.accept().unwrap();
        let mut lines = BufReader::new(&stream).lines();
        while !lines.next().unwrap().unwrap().is_empty() {}
        stream
    }

    #[test]
    fn the_old_plans_can_be_read_while_github_does_not_answer() {
        let setup = Setup::new();
        setup.sign_in_and_update(&setup.open());
        let silent = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", silent.local_addr().unwrap());
        let read_during = |plans: &Plans, update: &thread::ScopedJoinHandle<_>| {
            let projects =
                plans.read(|folder| plan_reader::read_plans(folder.unwrap(), &PullRequests::new()));
            assert_eq!(projects.unwrap().len(), 2);
            assert!(!update.is_finished(), "reading had to wait");
        };

        // It says nothing at all.
        let plans = setup.open_at(address.clone());
        thread::scope(|scope| {
            let update = scope.spawn(|| plans.update());
            let connection = next_request(&silent);
            read_during(&plans, &update);
            drop(connection);
            assert!(update.join().unwrap().is_err());
        });

        // It stops halfway through the new plans.
        let plans = setup.open();
        let redirect = Reply::new(302, &[("Location", &address)], "");
        setup.prepare([commit('b'), redirect]);
        thread::scope(|scope| {
            let update = scope.spawn(|| plans.update());
            let mut connection = next_request(&silent);
            let archive = archive(&FILES[..1]);
            let (half, rest) = archive.split_at(archive.len() / 2);
            let length = archive.len();
            write!(
                connection,
                "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n"
            )
            .unwrap();
            connection.write_all(half).unwrap();
            let unpacking = setup.copy().join(format!("{}.new", name('b')));
            while !unpacking.exists() && !update.is_finished() {
                thread::sleep(Duration::from_millis(1));
            }
            read_during(&plans, &update);
            connection.write_all(rest).unwrap();
            drop(connection);
            assert_eq!(update.join().unwrap().unwrap(), Updated::Current);
        });
        assert_eq!(listed(&plans), ["GDN-4 Watering"]);
    }

    #[test]
    fn reading_always_finds_one_whole_version() {
        let setup = Setup::new();
        let plans = setup.open();
        setup.sign_in_and_update(&plans);

        // Every file holds the name of its version.
        let paths: Vec<String> = (0..20).map(|n| format!("Garden/{n}.md")).collect();
        let version = |letter: char| {
            let text = name(letter);
            let files: Vec<_> = paths.iter().map(|path| (&path[..], &text[..])).collect();
            [commit(letter), Reply::ok(archive(&files))]
        };
        let update = |letter: char| {
            setup.prepare(version(letter));
            assert_eq!(plans.update().unwrap(), Updated::Current);
        };
        let read = || {
            plans.read(|folder| {
                let folder = folder.expect("no plans to read");
                let version = folder.file_name().unwrap().to_str().unwrap();
                for path in &paths {
                    assert_eq!(fs::read_to_string(folder.join(path)).unwrap(), version);
                }
                version.to_owned()
            })
        };

        update('b');
        thread::scope(|scope| {
            let updates = scope.spawn(|| "cdefab".repeat(4).chars().for_each(update));
            while !updates.is_finished() {
                read();
            }
        });
        assert_eq!(read(), name('b'));
    }

    #[test]
    fn signing_out_waits_for_a_reader_and_leaves_no_folder() {
        let setup = Setup::new();
        let plans = setup.open();
        assert!(plans.read(|folder| folder.is_none()));
        setup.sign_in_and_update(&plans);

        thread::scope(|scope| {
            let sign_out = plans.read(|folder| {
                let sign_out = scope.spawn(|| plans.sign_out());
                // Gone from the store, so the plans are next.
                while setup.store.access().is_some() {
                    thread::sleep(Duration::from_millis(1));
                }
                thread::sleep(Duration::from_millis(20));
                let projects =
                    plan_reader::read_plans(folder.unwrap(), &PullRequests::new()).unwrap();
                assert_eq!(projects.len(), 2);
                assert!(!sign_out.is_finished());
                sign_out
            });
            sign_out.join().unwrap().unwrap();
        });
        assert!(plans.read(|folder| folder.is_none()));
        assert!(!setup.copy().exists());
    }

    #[test]
    fn keys_are_renewed_in_time_or_when_refused() {
        const RENEWAL: &str = "/login/oauth/access_token";
        let setup = Setup::new();
        let plans = setup.open();
        setup.sign_in_and_update(&plans);
        assert_eq!(setup.store.access().as_deref(), Some("first"));

        // Refused before their time. The new ones end within a minute.
        setup.prepare([refused(), keys("second", 30), commit('a')]);
        assert_eq!(plans.update().unwrap(), Updated::Current);
        let path = commit_path(REPOSITORY);
        assert_eq!(setup.asked(), [&path, RENEWAL, &path]);
        assert_eq!(setup.store.access().as_deref(), Some("second"));

        // So the next update renews them first, and goes on with keys that
        // can't be stored.
        setup.store.set_locked(true);
        setup.prepare([keys("third", 28800), commit('a')]);
        assert_eq!(plans.update().unwrap(), Updated::Current);
        let requests = setup.server.requests();
        assert_eq!(requests.len(), 2);
        assert!(requests[0].body.contains("refresh_token=second-renewal"));
        assert_eq!(requests[1].header("authorization"), Some("Bearer third"));
        assert_eq!(setup.store.access().as_deref(), Some("second"));

        // A renewal that fails for another reason doesn't end the sign-in.
        setup.prepare([refused(), Reply::new(502, &[], "")]);
        assert!(matches!(plans.update(), Err(Problem::GitHub(_))));
        assert!(plans.shown().signed_in);
    }

    #[test]
    fn a_lost_state_is_made_again() {
        let setup = Setup::new();
        let plans = setup.open();
        setup.sign_in_and_update(&plans);
        fs::write(setup.copy().join("state.json"), "not a state").unwrap();

        // Nothing says whose plans they are, so they aren't shown.
        setup.prepare([id(7)]);
        assert_eq!(plans.update().unwrap(), Updated::NoRepository);
        assert!(is_empty(&plans.shown()));
        setup.link(REPOSITORY);
        setup.prepare([commit('a'), Reply::ok(archive(FILES))]);
        assert_eq!(plans.update().unwrap(), Updated::Current);
        assert_eq!(listed(&plans).len(), 3);
        // It belongs to the same account as before.
        setup.sign_in(&plans, 7);
        assert_eq!(listed(&plans).len(), 3);
    }

    /// The files of a signed-off feature that is built in this repository.
    fn feature(name: &str, repository: &str) -> [(String, String); 2] {
        let file = |document: &str| format!("Garden/{name}/{name} - {document}.md");
        let breakdown = format!(
            "- **Repo:** `{repository}`\n\n## Work Units\n\n| ID | Depends on |\n|---|---|\n\
             | WU1 | — |\n\n## WU1 — Tap\n\n| **Needs revision** | 1 |\n"
        );
        [
            (file("Tech Plan"), "- **Status:** Signed off\n".into()),
            (file("Task Breakdown"), breakdown),
        ]
    }

    /// Signs in and gets a feature for each of these repositories.
    fn with_features(setup: &Setup, plans: &Plans, repositories: &[&str]) {
        let features = repositories.iter().enumerate();
        let files: Vec<_> = features
            .flat_map(|(n, repository)| feature(&format!("GDN-{} Tap", n + 1), repository))
            .collect();
        let files: Vec<_> = files.iter().map(|(p, t)| (&p[..], &t[..])).collect();
        setup.sign_in(plans, 7);
        setup.link(REPOSITORY);
        setup.prepare([commit('a'), Reply::ok(archive(&files))]);
        assert_eq!(plans.update().unwrap(), Updated::Current);
        setup.asked();
    }

    /// GitHub's answers about a repository with one merged pull request, when
    /// nothing of it is kept.
    fn one_pull(number: u64) -> [Reply; 2] {
        let pull = serde_json::json!([{
            "number": number, "state": "closed", "merged_at": "2025-03-14T01:02:03Z",
            "draft": false, "html_url": "https://github.example/pull",
            "updated_at": "2025-03-14T01:02:03Z",
            "body": "A secret of this repository\n\nTatty-Unit: GDN-1 WU1 r1",
            "auto_merge": null,
            "head": {"sha": "0123", "repo": {"id": 1}},
            "base": {"sha": "4567", "repo": {"id": 1}},
        }])
        .to_string();
        let first = Reply::new(200, &[("ETag", "\"one\"")], &pull);
        [first, Reply::ok(pull)]
    }

    fn unchanged() -> Reply {
        Reply::new(304, &[], "")
    }

    fn closed() -> Reply {
        Reply::new(404, &[], "{}")
    }

    /// Where Tatty has access, with these permissions.
    fn chosen(repository: &str, permissions: &[&str]) -> [Reply; 2] {
        let permissions: BTreeMap<_, _> = permissions.iter().map(|name| (name, "read")).collect();
        let page = "https://github.example/settings/installations/1";
        let installation =
            serde_json::json!({"id": 1, "html_url": page, "permissions": permissions});
        let repository = serde_json::json!({ "full_name": repository });
        [
            Reply::ok(serde_json::json!({"installations": [installation]}).to_string()),
            Reply::ok(serde_json::json!({"repositories": [repository]}).to_string()),
        ]
    }

    /// The repositories with the numbers of their pull requests, and whether they
    /// are current.
    fn progress(plans: &Plans) -> Vec<(String, Vec<u64>, bool)> {
        let all = plans.pull_requests().into_iter();
        all.map(|(name, kept)| {
            let numbers = kept.pulls.iter().map(|pull| pull.number).collect();
            (name, numbers, kept.current)
        })
        .collect()
    }

    fn row(name: &str, number: u64, current: bool) -> (String, Vec<u64>, bool) {
        (name.into(), vec![number], current)
    }

    #[test]
    fn the_progress_of_every_repository_is_kept() {
        let setup = Setup::new();
        let plans = setup.open();
        assert!(plans.pull_requests().is_empty());
        plans.update_progress().unwrap();
        with_features(&setup, &plans, &["Acme/Demo", "acme/other"]);

        setup.prepare(one_pull(4));
        setup.prepare(one_pull(5));
        plans.update_progress().unwrap();
        let both = |current| [row("acme/demo", 4, current), row("acme/other", 5, current)];
        assert_eq!(progress(&plans), both(true));
        assert!(plans.progress_problems().is_empty());
        let file = fs::read_to_string(setup.copy().join("progress.json")).unwrap();
        assert!(file.contains("GDN-1") && !file.contains("secret"));

        // It is still there after a new start, but may have changed since.
        let plans = setup.open();
        assert_eq!(progress(&plans), both(false));
        setup.asked();
        setup.prepare([unchanged(), unchanged()]);
        plans.update_progress().unwrap();
        assert_eq!(progress(&plans), both(true));
        assert_eq!(
            setup.asked(),
            ["/repos/acme/demo/pulls", "/repos/acme/other/pulls"]
        );

        // One that no plan needs any more goes.
        let files = feature("GDN-1 Tap", "acme/other");
        let files: Vec<_> = files.iter().map(|(p, t)| (&p[..], &t[..])).collect();
        setup.prepare([commit('b'), Reply::ok(archive(&files)), unchanged()]);
        plans.update().unwrap();
        plans.update_progress().unwrap();
        assert_eq!(progress(&plans), [row("acme/other", 5, true)]);

        plans.sign_out().unwrap();
        assert!(plans.pull_requests().is_empty() && !setup.copy().exists());
    }

    #[test]
    fn a_repository_that_fails_does_not_stop_the_others() {
        let setup = Setup::new();
        let plans = setup.open();
        with_features(&setup, &plans, &["acme/a", "acme/b", "acme/c"]);
        for number in [1, 2, 3] {
            setup.prepare(one_pull(number));
        }
        plans.update_progress().unwrap();

        setup.prepare([unchanged(), Reply::new(502, &[], ""), unchanged()]);
        plans.update_progress().unwrap();
        let expected = [
            row("acme/a", 1, true),
            row("acme/b", 2, false),
            row("acme/c", 3, true),
        ];
        assert_eq!(progress(&plans), expected);
        let problems = plans.progress_problems();
        assert_eq!(problems.len(), 1);
        assert!(matches!(
            problems["acme/b"],
            RepositoryProblem::Other(Problem::GitHub(_))
        ));
        assert!(plans.repository_access_page("acme/b").is_none());

        // It is over once the repository can be read again.
        setup.prepare([unchanged(), unchanged(), unchanged()]);
        plans.update_progress().unwrap();
        assert!(plans.progress_problems().is_empty());
        assert!(progress(&plans).iter().all(|(_, _, current)| *current));

        // Without a connection, nothing more is asked for.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let nowhere = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let offline = setup.open_at(nowhere);
        assert!(matches!(
            offline.update_progress(),
            Err(Problem::Unreachable)
        ));
        let problems = offline.progress_problems();
        assert_eq!(problems.len(), 3);
        assert!(problems
            .values()
            .all(|problem| matches!(problem, RepositoryProblem::Other(Problem::Unreachable))));
        assert_eq!(progress(&offline)[2], row("acme/c", 3, false));

        // The sign-in ended: the keys go, and the progress stays.
        setup.prepare([refused(), error("bad_refresh_token")]);
        assert!(matches!(plans.update_progress(), Err(Problem::SignInEnded)));
        assert!(!plans.shown().signed_in);
        assert_eq!(progress(&plans)[0], row("acme/a", 1, false));
        assert_eq!(plans.progress_problems().len(), 3);
    }

    #[test]
    fn says_which_access_is_missing_and_where_to_give_it() {
        const ALL: [&str; 4] = ["contents", "pull_requests", "checks", "statuses"];
        let setup = Setup::new();
        let plans = setup.open();
        with_features(&setup, &plans, &["acme/a", "acme/demo"]);
        setup.prepare(one_pull(1));
        setup.prepare(one_pull(2));
        plans.update_progress().unwrap();
        let missing = |permissions: &[&str], refusal: u16| {
            setup.prepare([unchanged(), Reply::new(refusal, &[], "{}")]);
            setup.prepare(chosen("Acme/Demo", permissions));
            plans.update_progress().unwrap();
            assert_eq!(progress(&plans)[1], row("acme/demo", 2, false));
            let page = plans.repository_access_page("acme/demo");
            (plans.progress_problems().remove("acme/demo").unwrap(), page)
        };

        for without in 1..4 {
            let mut permissions = ALL.to_vec();
            permissions.remove(without);
            let (problem, page) = missing(&permissions, 403);
            assert!(matches!(problem, RepositoryProblem::NotApproved));
            let expected = "https://github.example/settings/installations/1";
            assert_eq!(page.as_deref(), Some(expected));
        }
        let (problem, page) = missing(&ALL, 403);
        assert!(matches!(
            problem,
            RepositoryProblem::Other(Problem::NoAccess)
        ));
        assert!(page.is_none());

        // Neither is chosen, which takes one look through the installations.
        setup.asked();
        setup.prepare([closed()]);
        setup.prepare(chosen("acme/else", &ALL));
        setup.prepare([closed()]);
        plans.update_progress().unwrap();
        assert_eq!(setup.asked().len(), 4);
        for repository in ["acme/a", "acme/demo"] {
            assert!(matches!(
                plans.progress_problems()[repository],
                RepositoryProblem::NotChosen
            ));
            let page = plans.repository_access_page(repository);
            assert_eq!(page, Some(plans.access_page()));
        }

        // Without the permissions, the plans still come.
        setup.prepare([commit('b'), Reply::ok(archive(FILES))]);
        assert_eq!(plans.update().unwrap(), Updated::Current);
        assert_eq!(listed(&plans).len(), 3);
    }

    #[test]
    fn everything_else_works_while_github_is_silent() {
        let setup = Setup::new();
        with_features(&setup, &setup.open(), &["acme/demo"]);
        add_other(&setup);
        let silent = TcpListener::bind("127.0.0.1:0").unwrap();
        let web = setup.server.address();
        let api = format!("http://{}", silent.local_addr().unwrap());
        // What makes no request, or only a short one, is done while a run waits for
        // its answer. That then arrives, whole.
        let during = |work: &dyn Fn(&Plans)| {
            let addresses = Addresses {
                web: web.clone(),
                api: api.clone(),
            };
            let store = Box::new(setup.store.clone());
            let plans = Plans::with_addresses(setup.copy(), store, addresses);
            thread::scope(|scope| {
                let run = scope.spawn(|| plans.update_progress());
                let mut connection = next_request(&silent);
                work(&plans);
                assert!(!run.is_finished(), "it had to wait");
                write!(
                    connection,
                    "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n[]"
                )
                .unwrap();
                drop(connection);
                // Whatever took its place, the run ends without another request.
                assert!(run.join().unwrap().is_ok());
            });
            assert!(plans.pull_requests().is_empty());
            assert!(!setup.copy().join("progress.json").exists());
            plans
        };

        during(&|plans| {
            assert!(plans.shown().signed_in);
            plans.remove("Shed").unwrap();
        });
        during(&|plans| {
            thread::scope(|scope| {
                let update = scope.spawn(|| plans.update());
                // It gets as far as its own request.
                drop(next_request(&silent));
                assert!(matches!(update.join().unwrap(), Err(Problem::Unreachable)));
            });
            // A second run ends the first.
            thread::scope(|scope| {
                let second = scope.spawn(|| plans.update_progress());
                drop(next_request(&silent));
                assert!(second.join().unwrap().is_err());
            });
        });
        let plans = during(&|plans| plans.sign_out().unwrap());
        assert!(!setup.copy().exists());
        assert!(plans.progress_problems().is_empty());
        assert!(!plans.shown().signed_in);
    }

    #[test]
    fn a_run_renews_refused_keys_once() {
        let setup = Setup::new();
        let plans = setup.open();
        with_features(&setup, &plans, &["acme/demo"]);
        setup.prepare([refused(), keys("second", 28800)]);
        setup.prepare(one_pull(4));
        plans.update_progress().unwrap();
        assert_eq!(progress(&plans), [row("acme/demo", 4, true)]);
        let requests = setup.server.requests();
        assert_eq!(requests.len(), 4);
        assert_eq!(requests[3].header("authorization"), Some("Bearer second"));
        assert_eq!(setup.store.access().as_deref(), Some("second"));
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
