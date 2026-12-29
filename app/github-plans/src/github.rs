//! Every request to GitHub.

use std::collections::BTreeMap;
use std::io::Read;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};
use ureq::http::{Response, StatusCode};
use ureq::{Agent, Body};

use crate::{Addresses, Problem, PLANS_ENDING};

/// How long GitHub may take for each step of a request, and between two parts
/// of a download. A slow download that keeps moving goes on.
const LIMIT: Duration = Duration::from_secs(30);

/// A sign-in. It has no `Debug`, so that a key can't end up in a message.
#[derive(Serialize, Deserialize, Clone)]
pub(crate) struct Keys {
    pub access: String,
    /// In seconds since 1970, like `renewal_ends`.
    pub access_ends: u64,
    /// Works once: a renewal gives a new one.
    pub renewal: String,
    pub renewal_ends: u64,
}

/// A code to enter on GitHub. It has no `Debug` either, because whoever holds
/// `device` gets the keys once the code is approved.
pub(crate) struct Code {
    pub to_enter: String,
    /// The page to enter it on.
    pub page: String,
    device: String,
    pub check_every: Duration,
    pub ends: Instant,
}

/// What GitHub says about a code.
pub(crate) enum Answer {
    Waiting,
    /// Wait five seconds longer between checks from now on.
    SlowDown,
    Approved(Keys),
    Refused,
    RanOut,
}

pub(crate) struct GitHub {
    agent: Agent,
    addresses: Addresses,
    client_id: String,
}

impl GitHub {
    pub fn new(addresses: Addresses, client_id: &str) -> Self {
        Self::with_limit(addresses, client_id, LIMIT)
    }

    pub fn with_limit(addresses: Addresses, client_id: &str, limit: Duration) -> Self {
        let config = Agent::config_builder()
            .timeout_resolve(Some(limit))
            .timeout_connect(Some(limit))
            .timeout_recv_response(Some(limit))
            .timeout_per_read(Some(limit))
            .http_status_as_error(false)
            .user_agent("Tatty");
        // Some antivirus programs and company networks inspect connections with
        // a certificate of their own, which only the system knows.
        #[cfg(windows)]
        let config = config.tls_config(
            ureq::tls::TlsConfig::builder()
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        );
        Self {
            agent: config.build().into(),
            addresses,
            client_id: client_id.into(),
        }
    }

    /// Asks for a code that the person can enter to sign in.
    pub fn code(&self) -> Result<Code, Problem> {
        #[derive(Deserialize)]
        struct NewCode {
            user_code: String,
            verification_uri: String,
            device_code: String,
            interval: u64,
            expires_in: u64,
        }
        let asked = Instant::now();
        let new: NewCode = self
            .post("/login/device/code", &[("client_id", &self.client_id)])?
            .map_err(Refusal::into_problem)?;
        Ok(Code {
            to_enter: new.user_code,
            page: new.verification_uri,
            device: new.device_code,
            check_every: Duration::from_secs(new.interval),
            ends: asked + Duration::from_secs(new.expires_in),
        })
    }

    /// Asks once whether the code has been approved.
    pub fn check(&self, code: &Code) -> Result<Answer, Problem> {
        if Instant::now() >= code.ends {
            return Ok(Answer::RanOut);
        }
        let answer = self.keys(&[
            ("client_id", &self.client_id),
            ("device_code", &code.device),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
        ])?;
        match answer {
            Ok(keys) => Ok(Answer::Approved(keys)),
            Err(refusal) => match refusal.error.as_str() {
                "authorization_pending" => Ok(Answer::Waiting),
                "slow_down" => Ok(Answer::SlowDown),
                "access_denied" => Ok(Answer::Refused),
                "expired_token" => Ok(Answer::RanOut),
                _ => Err(refusal.into_problem()),
            },
        }
    }

    /// Exchanges the keys for new ones. The old ones stop working.
    pub fn renew(&self, keys: &Keys) -> Result<Keys, Problem> {
        self.keys(&[
            ("client_id", &self.client_id),
            ("refresh_token", &keys.renewal),
            ("grant_type", "refresh_token"),
        ])?
        .map_err(|refusal| match refusal.error.as_str() {
            "bad_refresh_token" => Problem::SignInEnded,
            _ => refusal.into_problem(),
        })
    }

    /// The number of the account that signed in. Unlike its name, it never changes.
    pub fn account(&self, keys: &Keys) -> Result<u64, Problem> {
        #[derive(Deserialize)]
        struct Account {
            id: u64,
        }
        let account: Account = json(self.get(keys, "/user", JSON)?)?;
        Ok(account.id)
    }

    /// Every plans repository that Tatty may read, as "owner/name".
    pub fn plans_repositories(&self, keys: &Keys) -> Result<Vec<String>, Problem> {
        let mut found = Vec::new();
        for installation in every_page(|page| self.installations(keys, page))? {
            let repositories = every_page(|page| self.repositories(keys, installation.id, page))?;
            found.extend(
                repositories
                    .into_iter()
                    .filter(|repository| {
                        repository.name.to_ascii_lowercase().ends_with(PLANS_ENDING)
                    })
                    .map(|repository| repository.full_name),
            );
        }
        found.sort();
        found.dedup();
        Ok(found)
    }

    /// A page of the accounts where Tatty has access to something.
    pub fn installations(&self, keys: &Keys, page: u32) -> Result<Vec<Installation>, Problem> {
        #[derive(Deserialize)]
        struct Page {
            installations: Vec<Installation>,
        }
        let path = format!("/user/installations?per_page={PER_PAGE}&page={page}");
        let page: Page = json(self.get(keys, &path, JSON)?)?;
        Ok(page.installations)
    }

    /// A page of the repositories that were chosen for Tatty in one account.
    pub fn repositories(
        &self,
        keys: &Keys,
        installation: u64,
        page: u32,
    ) -> Result<Vec<Repository>, Problem> {
        #[derive(Deserialize)]
        struct Page {
            repositories: Vec<Repository>,
        }
        let path = format!(
            "/user/installations/{installation}/repositories?per_page={PER_PAGE}&page={page}"
        );
        let page: Page = json(self.get(keys, &path, JSON)?)?;
        Ok(page.repositories)
    }

    /// A page of ten pull requests, the last changed first. `None` if the list is
    /// still the one that had this `etag`.
    pub fn changed_pulls(
        &self,
        keys: &Keys,
        repository: &str,
        page: u32,
        etag: Option<&str>,
    ) -> Result<Option<ChangedPulls>, Problem> {
        let path = format!(
            "/repos/{repository}/pulls?state=all&sort=updated&direction=desc\
             &per_page={CHANGED_PER_PAGE}&page={page}"
        );
        let response = self.get_unless(keys, &path, JSON, etag)?;
        if response.status() == StatusCode::NOT_MODIFIED {
            return Ok(None);
        }
        let response = readable(response)?;
        let etag = response.headers().get("etag");
        let etag = etag.and_then(|etag| etag.to_str().ok()).map(str::to_owned);
        Ok(Some(ChangedPulls {
            etag,
            pulls: json(response)?,
        }))
    }

    /// A page of all pull requests of a repository.
    pub fn pulls(&self, keys: &Keys, repository: &str, page: u32) -> Result<Vec<Pull>, Problem> {
        let path = format!("/repos/{repository}/pulls?state=all&per_page={PER_PAGE}&page={page}");
        json(readable(self.get(keys, &path, JSON)?)?)
    }

    /// What only the answer about a single pull request says.
    pub fn merging(&self, keys: &Keys, repository: &str, number: u64) -> Result<Merging, Problem> {
        let path = format!("/repos/{repository}/pulls/{number}");
        json(readable(self.get(keys, &path, JSON)?)?)
    }

    /// A page of the checks of a commit.
    pub fn check_runs(
        &self,
        keys: &Keys,
        repository: &str,
        commit: &str,
        page: u32,
    ) -> Result<Vec<CheckRun>, Problem> {
        #[derive(Deserialize)]
        struct Page {
            check_runs: Vec<CheckRun>,
        }
        let path = format!(
            "/repos/{repository}/commits/{commit}/check-runs?per_page={PER_PAGE}&page={page}"
        );
        let page: Page = json(readable(self.get(keys, &path, JSON)?)?)?;
        Ok(page.check_runs)
    }

    /// What services reported about a commit in GitHub's older way.
    pub fn commit_status(
        &self,
        keys: &Keys,
        repository: &str,
        commit: &str,
    ) -> Result<CommitStatus, Problem> {
        let path = format!("/repos/{repository}/commits/{commit}/status?per_page={PER_PAGE}");
        json(readable(self.get(keys, &path, JSON)?)?)
    }

    /// The newest commit on `main`. `None` if there is none yet.
    pub fn newest_commit(&self, keys: &Keys, repository: &str) -> Result<Option<String>, Problem> {
        let path = format!("/repos/{repository}/commits/main");
        let response = self.get(keys, &path, "application/vnd.github.sha")?;
        if matches!(
            response.status(),
            StatusCode::CONFLICT | StatusCode::UNPROCESSABLE_ENTITY
        ) {
            return Ok(None);
        }
        let mut response = readable(response)?;
        let body = read(&mut response)?;
        // It becomes the name of a folder, so nothing else may pass.
        match String::from_utf8(body) {
            Ok(commit) if commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit()) => {
                Ok(Some(commit))
            }
            _ => Err(Problem::GitHub("unexpected name for a commit".into())),
        }
    }

    /// The files of a commit, as a gzipped tar archive of any size.
    ///
    /// The download goes on while it is read, so reading fails when the
    /// connection does.
    pub fn archive(
        &self,
        keys: &Keys,
        repository: &str,
        commit: &str,
    ) -> Result<impl Read, Problem> {
        // GitHub redirects to another address, which has a short-lived key of
        // its own. `ureq` doesn't send ours along.
        let path = format!("/repos/{repository}/tarball/{commit}");
        let response = readable(self.get(keys, &path, JSON)?)?;
        Ok(response.into_body().into_reader())
    }

    /// A file of one of Tatty's own releases. They are public, so no key is sent.
    /// The download goes on while it is read, as with `archive`.
    pub fn release_file(&self, tag: &str, file: &str) -> Result<Response<Body>, Problem> {
        let web = &self.addresses.web;
        let address = format!("{web}/TimLewisDev/Tatty/releases/download/{tag}/{file}");
        readable(self.agent.get(address).call().map_err(unreachable)?)
    }

    fn keys(&self, form: &[(&str, &str)]) -> Result<Result<Keys, Refusal>, Problem> {
        #[derive(Deserialize)]
        struct NewKeys {
            access_token: String,
            expires_in: Option<u64>,
            #[serde(default)]
            refresh_token: String,
            refresh_token_expires_in: Option<u64>,
        }
        // From before the request, so that a key never seems to last too long.
        let asked = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        // Without a time, a key doesn't end.
        let ends = |lasts: Option<u64>| lasts.map_or(u64::MAX, |lasts| asked.saturating_add(lasts));
        let answer = self.post::<NewKeys>("/login/oauth/access_token", form)?;
        Ok(answer.map(|new| Keys {
            access: new.access_token,
            access_ends: ends(new.expires_in),
            renewal: new.refresh_token,
            renewal_ends: ends(new.refresh_token_expires_in),
        }))
    }

    /// Only for signing in: nothing else sends anything to GitHub.
    fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        form: &[(&str, &str)],
    ) -> Result<Result<T, Refusal>, Problem> {
        let mut response = self
            .agent
            .post(format!("{}{path}", self.addresses.web))
            .header("Accept", "application/json")
            .send_form(form.iter().copied())
            .map_err(unreachable)?;
        let body = read(&mut response)?;
        // GitHub refuses with status 200, so only the body tells.
        if let Ok(refusal) = serde_json::from_slice(&body) {
            return Ok(Err(refusal));
        }
        serde_json::from_slice(&body)
            .map(Ok)
            .map_err(|_| unexpected(response.status(), &body))
    }

    fn get(&self, keys: &Keys, path: &str, accept: &str) -> Result<Response<Body>, Problem> {
        self.get_unless(keys, path, accept, None)
    }

    /// The answer is empty, with the status 304, if it would still be the one that
    /// had this `etag`.
    fn get_unless(
        &self,
        keys: &Keys,
        path: &str,
        accept: &str,
        etag: Option<&str>,
    ) -> Result<Response<Body>, Problem> {
        let mut request = self
            .agent
            .get(format!("{}{path}", self.addresses.api))
            .header("Authorization", format!("Bearer {}", keys.access))
            .header("Accept", accept)
            .header("X-GitHub-Api-Version", "2022-11-28");
        if let Some(etag) = etag {
            request = request.header("If-None-Match", etag);
        }
        let response = request.call().map_err(unreachable)?;
        if response.status() == StatusCode::UNAUTHORIZED {
            return Err(Problem::SignInEnded);
        }
        Ok(response)
    }
}

const JSON: &str = "application/vnd.github+json";

const PER_PAGE: usize = 100;
/// Few, because most of them are often not new.
pub(crate) const CHANGED_PER_PAGE: usize = 10;

/// Gets every page of a list, each with up to a hundred items. Pages count from 1.
pub(crate) fn every_page<T, E>(mut get: impl FnMut(u32) -> Result<Vec<T>, E>) -> Result<Vec<T>, E> {
    let mut all = Vec::new();
    for page in 1.. {
        let new = get(page)?;
        let last = new.len() < PER_PAGE;
        all.extend(new);
        if last {
            break;
        }
    }
    Ok(all)
}

/// Tatty's access to the repositories of one account.
#[derive(Deserialize)]
pub(crate) struct Installation {
    pub id: u64,
    /// Its settings on GitHub, where new permissions are approved.
    #[serde(default)]
    pub html_url: String,
    /// What it may do, such as "pull_requests" with "read".
    #[serde(default)]
    pub permissions: BTreeMap<String, String>,
}

#[derive(Deserialize)]
pub(crate) struct Repository {
    pub name: String,
    pub full_name: String,
}

pub(crate) struct ChangedPulls {
    pub etag: Option<String>,
    pub pulls: Vec<Pull>,
}

/// A pull request as a list has it.
#[derive(Deserialize)]
pub(crate) struct Pull {
    pub number: u64,
    /// "open" or "closed".
    pub state: String,
    pub merged_at: Option<String>,
    #[serde(default)]
    pub draft: bool,
    pub html_url: String,
    pub updated_at: String,
    pub body: Option<String>,
    pub auto_merge: Option<IgnoredAny>,
    pub head: Branch,
    pub base: Branch,
}

#[derive(Deserialize)]
pub(crate) struct Branch {
    pub sha: String,
    /// `None` once a fork has been deleted.
    pub repo: Option<BranchRepository>,
}

#[derive(Deserialize, PartialEq)]
pub(crate) struct BranchRepository {
    id: u64,
}

#[derive(Deserialize)]
pub(crate) struct Merging {
    /// `None` while GitHub is working it out.
    pub mergeable: Option<bool>,
    pub auto_merge: Option<IgnoredAny>,
}

#[derive(Deserialize)]
pub(crate) struct CheckRun {
    pub name: String,
    pub status: String,
    pub conclusion: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct CommitStatus {
    /// All of them taken together.
    pub state: String,
    pub total_count: u64,
    pub statuses: Vec<ServiceStatus>,
}

#[derive(Deserialize)]
pub(crate) struct ServiceStatus {
    /// The name of the service.
    pub context: String,
    pub state: String,
}

/// Why GitHub gives no code or no keys.
#[derive(Deserialize)]
struct Refusal {
    error: String,
    error_description: Option<String>,
}

impl Refusal {
    fn into_problem(self) -> Problem {
        Problem::GitHub(self.error_description.unwrap_or(self.error))
    }
}

/// No whole answer came. The error itself is dropped, because it can hold an
/// address with a key in it.
fn unreachable(_: ureq::Error) -> Problem {
    Problem::Unreachable
}

fn read(response: &mut Response<Body>) -> Result<Vec<u8>, Problem> {
    response.body_mut().read_to_vec().map_err(unreachable)
}

fn json<T: DeserializeOwned>(mut response: Response<Body>) -> Result<T, Problem> {
    let body = read(&mut response)?;
    if response.status().is_success() {
        if let Ok(value) = serde_json::from_slice(&body) {
            return Ok(value);
        }
    }
    Err(unexpected(response.status(), &body))
}

/// Passes on an answer about a repository if it is one that can be used.
fn readable(mut response: Response<Body>) -> Result<Response<Body>, Problem> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    // GitHub also answers 403 when it has had too many requests.
    let too_many = response
        .headers()
        .get("x-ratelimit-remaining")
        .is_some_and(|left| left == "0");
    match status {
        StatusCode::NOT_FOUND => Err(Problem::NoAccess),
        StatusCode::FORBIDDEN if !too_many => Err(Problem::NoAccess),
        _ => Err(unexpected(status, &read(&mut response)?)),
    }
}

/// GitHub's own message if there is one. Never the body itself, which can hold
/// a key.
fn unexpected(status: StatusCode, body: &[u8]) -> Problem {
    #[derive(Deserialize)]
    struct Message {
        message: String,
    }
    Problem::GitHub(match serde_json::from_slice(body) {
        Ok(Message { message }) => message,
        Err(_) => format!("unexpected answer with status {}", status.as_u16()),
    })
}

/// Stands in for GitHub in the tests.
#[cfg(test)]
pub(crate) mod server {
    use std::collections::VecDeque;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::Duration;

    #[derive(Clone, Debug)]
    pub struct Request {
        pub method: String,
        /// With the query.
        pub path: String,
        /// Each as "name: value", with the name in small letters.
        pub headers: Vec<String>,
        pub body: String,
    }

    impl Request {
        pub fn header(&self, name: &str) -> Option<&str> {
            self.headers
                .iter()
                .find_map(|line| line.strip_prefix(name)?.strip_prefix(": "))
        }
    }

    /// A prepared answer.
    pub struct Reply {
        parts: Vec<Vec<u8>>,
        pause: Duration,
        /// Keep the connection open afterwards, as if more were coming.
        hold: bool,
    }

    impl Reply {
        pub fn new(status: u16, headers: &[(&str, &str)], body: impl AsRef<[u8]>) -> Self {
            let body = body.as_ref();
            let mut head = format!("HTTP/1.1 {status} Status\r\nConnection: close\r\n");
            for (name, value) in headers {
                head += &format!("{name}: {value}\r\n");
            }
            head += &format!("Content-Length: {}\r\n\r\n", body.len());
            Self {
                parts: vec![head.into_bytes(), body.to_vec()],
                pause: Duration::ZERO,
                hold: false,
            }
        }

        pub fn ok(body: impl AsRef<[u8]>) -> Self {
            Self::new(200, &[], body)
        }

        /// No answer at all.
        pub fn silence() -> Self {
            Self {
                parts: Vec::new(),
                pause: Duration::ZERO,
                hold: true,
            }
        }

        /// Sends the body one byte at a time, with a pause before each.
        pub fn slowly(mut self, pause: Duration) -> Self {
            let body = self.parts.pop().unwrap();
            self.parts.extend(body.iter().map(|byte| vec![*byte]));
            self.pause = pause;
            self
        }

        /// Closes the connection before the last byte of the body.
        pub fn cut_off(mut self) -> Self {
            self.parts.last_mut().unwrap().pop();
            self
        }

        /// Never sends the last byte of the body.
        pub fn stuck(mut self) -> Self {
            self.parts.last_mut().unwrap().pop();
            self.hold = true;
            self
        }
    }

    /// Gives the prepared answers in order, and records the requests.
    pub struct Server {
        port: u16,
        replies: Arc<Mutex<VecDeque<Reply>>>,
        requests: Arc<Mutex<Vec<Request>>>,
    }

    impl Server {
        pub fn start() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let server = Self {
                port: listener.local_addr().unwrap().port(),
                replies: Arc::default(),
                requests: Arc::default(),
            };
            let replies = server.replies.clone();
            let requests = server.requests.clone();
            // It ends with the test program.
            thread::spawn(move || {
                let mut held = Vec::new();
                for stream in listener.incoming() {
                    let mut stream = stream.unwrap();
                    let Some(request) = receive(&stream) else {
                        continue;
                    };
                    requests.lock().unwrap().push(request);
                    let reply = replies.lock().unwrap().pop_front();
                    let reply = reply.unwrap_or_else(|| Reply::new(500, &[], "nothing prepared"));
                    for part in &reply.parts {
                        thread::sleep(reply.pause);
                        // The other side may have given up.
                        if stream.write_all(part).is_err() {
                            break;
                        }
                    }
                    if reply.hold {
                        held.push(stream);
                    }
                }
            });
            server
        }

        pub fn address(&self) -> String {
            format!("http://127.0.0.1:{}", self.port)
        }

        /// The same server under another host name.
        pub fn other_address(&self) -> String {
            format!("http://localhost:{}", self.port)
        }

        pub fn prepare(&self, reply: Reply) {
            self.replies.lock().unwrap().push_back(reply);
        }

        /// The requests since the last call.
        pub fn requests(&self) -> Vec<Request> {
            std::mem::take(&mut self.requests.lock().unwrap())
        }
    }

    fn receive(stream: &TcpStream) -> Option<Request> {
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let mut words = line.split_whitespace();
        let mut request = Request {
            method: words.next()?.into(),
            path: words.next()?.into(),
            headers: Vec::new(),
            body: String::new(),
        };
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).ok()?;
            let Some((name, value)) = line.trim_end().split_once(": ") else {
                break;
            };
            let name = name.to_ascii_lowercase();
            request.headers.push(format!("{name}: {value}"));
        }
        let length = request.header("content-length").unwrap_or("0");
        let mut body = vec![0; length.parse().ok()?];
        reader.read_exact(&mut body).ok()?;
        request.body = String::from_utf8(body).ok()?;
        Some(request)
    }
}

#[cfg(test)]
mod tests {
    use super::server::{Reply, Server};
    use super::*;

    const CODE: &str = r#"{"user_code": "ABCD-1234", "device_code": "the-device",
        "verification_uri": "https://github.example/device", "interval": 5, "expires_in": 900}"#;
    const NEW_KEYS: &str = r#"{"access_token": "new-access", "expires_in": 28800,
        "refresh_token": "new-renewal", "refresh_token_expires_in": 15897600}"#;

    fn github(server: &Server) -> GitHub {
        github_with_limit(server, LIMIT)
    }

    fn github_with_limit(server: &Server, limit: Duration) -> GitHub {
        let addresses = Addresses {
            web: server.address(),
            api: server.address(),
        };
        GitHub::with_limit(addresses, "the-app", limit)
    }

    fn keys() -> Keys {
        Keys {
            access: "old-access".into(),
            access_ends: 0,
            renewal: "old-renewal".into(),
            renewal_ends: 0,
        }
    }

    fn now() -> u64 {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        since.unwrap().as_secs()
    }

    /// `Keys` can't be printed, so neither can a result that holds them.
    fn problem<T>(result: Result<T, Problem>) -> Problem {
        result.err().expect("a problem")
    }

    #[test]
    fn a_code_is_checked_until_it_is_answered() {
        let server = Server::start();
        let github = github(&server);

        server.prepare(Reply::ok(CODE));
        let mut code = github.code().unwrap();
        assert_eq!(code.to_enter, "ABCD-1234");
        assert_eq!(code.page, "https://github.example/device");
        assert_eq!(code.check_every, Duration::from_secs(5));
        let left = code.ends - Instant::now();
        assert!(left > Duration::from_secs(800) && left <= Duration::from_secs(900));
        let requests = server.requests();
        assert_eq!(requests[0].path, "/login/device/code");
        assert_eq!(requests[0].header("accept"), Some("application/json"));
        assert_eq!(requests[0].header("user-agent"), Some("Tatty"));
        assert_eq!(requests[0].body, "client_id=the-app");

        let check = |body: &str| {
            server.prepare(Reply::ok(body));
            github.check(&code)
        };
        assert!(matches!(
            check(r#"{"error": "authorization_pending"}"#),
            Ok(Answer::Waiting)
        ));
        assert!(matches!(
            check(r#"{"error": "slow_down", "interval": 10}"#),
            Ok(Answer::SlowDown)
        ));
        assert!(matches!(
            check(r#"{"error": "access_denied"}"#),
            Ok(Answer::Refused)
        ));
        assert!(matches!(
            check(r#"{"error": "expired_token"}"#),
            Ok(Answer::RanOut)
        ));
        let other = r#"{"error": "device_flow_disabled", "error_description": "Turned off."}"#;
        assert!(matches!(check(other), Err(Problem::GitHub(text)) if text == "Turned off."));

        let before = now();
        let Ok(Answer::Approved(keys)) = check(NEW_KEYS) else {
            panic!("not approved");
        };
        assert_eq!(keys.access, "new-access");
        assert_eq!(keys.renewal, "new-renewal");
        assert!((before + 28800..=now() + 28800).contains(&keys.access_ends));
        assert!((before + 15897600..=now() + 15897600).contains(&keys.renewal_ends));

        let Ok(Answer::Approved(keys)) = check(r#"{"access_token": "lasting"}"#) else {
            panic!("not approved");
        };
        assert_eq!((keys.access_ends, keys.renewal_ends), (u64::MAX, u64::MAX));

        let requests = server.requests();
        assert_eq!(requests.len(), 7);
        for request in requests {
            assert_eq!(request.path, "/login/oauth/access_token");
            assert_eq!(
                request.body,
                "client_id=the-app&device_code=the-device\
                 &grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code"
            );
        }

        // A code whose time is over isn't asked about.
        code.ends = Instant::now();
        assert!(matches!(github.check(&code), Ok(Answer::RanOut)));
        assert!(server.requests().is_empty());
    }

    #[test]
    fn a_renewal_gives_new_keys_or_ends_the_sign_in() {
        let server = Server::start();
        let github = github(&server);

        server.prepare(Reply::ok(NEW_KEYS));
        let before = now();
        let new = github.renew(&keys()).ok().unwrap();
        assert_eq!(new.access, "new-access");
        assert_eq!(new.renewal, "new-renewal");
        assert!(new.access_ends >= before + 28800);
        let requests = server.requests();
        assert_eq!(requests[0].path, "/login/oauth/access_token");
        assert_eq!(
            requests[0].body,
            "client_id=the-app&refresh_token=old-renewal&grant_type=refresh_token"
        );

        server.prepare(Reply::ok(r#"{"error": "bad_refresh_token"}"#));
        assert!(matches!(
            problem(github.renew(&keys())),
            Problem::SignInEnded
        ));

        // Trouble on GitHub's side doesn't end the sign-in.
        server.prepare(Reply::new(502, &[], "<html>Bad gateway</html>"));
        assert!(matches!(
            problem(github.renew(&keys())),
            Problem::GitHub(text) if text == "unexpected answer with status 502"
        ));
    }

    #[test]
    fn the_account_is_asked_for_with_the_key() {
        let server = Server::start();
        let github = github(&server);

        server.prepare(Reply::ok(r#"{"login": "someone", "id": 42}"#));
        assert_eq!(github.account(&keys()).unwrap(), 42);
        let requests = server.requests();
        assert_eq!(requests[0].path, "/user");
        assert_eq!(
            requests[0].header("authorization"),
            Some("Bearer old-access")
        );
        assert_eq!(requests[0].header("accept"), Some(JSON));
        assert_eq!(
            requests[0].header("x-github-api-version"),
            Some("2022-11-28")
        );

        server.prepare(Reply::new(401, &[], r#"{"message": "Bad credentials"}"#));
        assert!(matches!(
            problem(github.account(&keys())),
            Problem::SignInEnded
        ));
    }

    #[test]
    fn a_silent_server_is_given_up() {
        let server = Server::start();
        let github = github_with_limit(&server, Duration::from_millis(200));
        let started = Instant::now();

        server.prepare(Reply::silence());
        assert!(matches!(problem(github.code()), Problem::Unreachable));
        server.prepare(Reply::silence());
        assert!(matches!(
            problem(github.account(&keys())),
            Problem::Unreachable
        ));
        // Or it falls silent halfway.
        server.prepare(Reply::ok(r#"{"id": 42}"#).stuck());
        assert!(matches!(
            problem(github.account(&keys())),
            Problem::Unreachable
        ));
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn a_closed_address_is_unreachable() {
        // Its port is free again once it is dropped.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let addresses = Addresses {
            web: address.clone(),
            api: address,
        };
        let github = GitHub::new(addresses, "the-app");
        assert!(matches!(problem(github.code()), Problem::Unreachable));
    }

    /// A page of repositories, named by their full names.
    fn repositories<'a>(names: impl IntoIterator<Item = &'a str>) -> Reply {
        let repositories: Vec<_> = names
            .into_iter()
            .map(|full| {
                let name = full.split_once('/').unwrap().1;
                serde_json::json!({"name": name, "full_name": full})
            })
            .collect();
        Reply::ok(serde_json::json!({"repositories": repositories}).to_string())
    }

    #[test]
    fn repositories_are_found_on_every_page() {
        let server = Server::start();
        let github = github(&server);

        server.prepare(Reply::ok(r#"{"installations": [{"id": 1}, {"id": 2}]}"#));
        let mut full_page = vec!["someone/garden"; 99];
        full_page.push("someone/recipe-app-plans");
        server.prepare(repositories(full_page));
        server.prepare(repositories(["someone/Tatty-Plans", "someone/kitchen"]));
        server.prepare(repositories([
            "a-club/garden-plans",
            "someone/plans-old",
            "someone/plans",
            "someone/Tatty-Plans",
        ]));
        assert_eq!(
            github.plans_repositories(&keys()).unwrap(),
            [
                "a-club/garden-plans",
                "someone/Tatty-Plans",
                "someone/recipe-app-plans"
            ]
        );
        let paths: Vec<_> = server.requests().into_iter().map(|r| r.path).collect();
        assert_eq!(
            paths,
            [
                "/user/installations?per_page=100&page=1",
                "/user/installations/1/repositories?per_page=100&page=1",
                "/user/installations/1/repositories?per_page=100&page=2",
                "/user/installations/2/repositories?per_page=100&page=1",
            ]
        );

        // The installations can take more than one page too.
        let installations = vec![serde_json::json!({"id": 1}); 100];
        let page = serde_json::json!({ "installations": installations });
        server.prepare(Reply::ok(page.to_string()));
        server.prepare(Reply::ok(r#"{"installations": []}"#));
        for _ in 0..100 {
            server.prepare(repositories([]));
        }
        assert!(github.plans_repositories(&keys()).unwrap().is_empty());
        assert_eq!(
            server.requests()[1].path,
            "/user/installations?per_page=100&page=2"
        );
    }

    #[test]
    fn a_repository_can_be_closed_or_empty() {
        const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
        let server = Server::start();
        let github = github(&server);
        let newest = |reply: Reply| {
            server.prepare(reply);
            github.newest_commit(&keys(), "someone/tatty-plans")
        };

        assert_eq!(newest(Reply::ok(COMMIT)).unwrap().as_deref(), Some(COMMIT));
        let requests = server.requests();
        assert_eq!(requests[0].path, "/repos/someone/tatty-plans/commits/main");
        assert_eq!(
            requests[0].header("accept"),
            Some("application/vnd.github.sha")
        );

        for status in [409, 422] {
            let reply = Reply::new(status, &[], r#"{"message": "No commit"}"#);
            assert_eq!(newest(reply).unwrap(), None);
        }
        for status in [403, 404] {
            let refusal = || Reply::new(status, &[("X-RateLimit-Remaining", "12")], "{}");
            assert!(matches!(problem(newest(refusal())), Problem::NoAccess));
            server.prepare(refusal());
            let archive = github.archive(&keys(), "someone/tatty-plans", COMMIT);
            assert!(matches!(problem(archive), Problem::NoAccess));
        }
        assert!(matches!(
            problem(newest(Reply::new(401, &[], "{}"))),
            Problem::SignInEnded
        ));

        // Too many requests say nothing about the repository.
        let message = r#"{"message": "Slow down."}"#;
        for (status, left) in [(403, "0"), (429, "12")] {
            let reply = Reply::new(status, &[("X-RateLimit-Remaining", left)], message);
            assert!(matches!(
                problem(newest(reply)),
                Problem::GitHub(text) if text == "Slow down."
            ));
        }

        for odd in ["", "../../0123456789abcdef0123456789abcdef01", "0123456"] {
            assert!(matches!(
                problem(newest(Reply::ok(odd))),
                Problem::GitHub(_)
            ));
        }
    }

    #[test]
    fn the_key_does_not_follow_a_redirect() {
        let server = Server::start();
        let files = Server::start();
        let github = github(&server);

        let address = format!("{}/the-archive?token=short", files.other_address());
        server.prepare(Reply::new(302, &[("Location", &address)], ""));
        files.prepare(Reply::ok(b"\x1f\x8bplans"));
        let mut archive = Vec::new();
        github
            .archive(&keys(), "someone/tatty-plans", "0123")
            .ok()
            .unwrap()
            .read_to_end(&mut archive)
            .unwrap();
        assert_eq!(archive, b"\x1f\x8bplans");

        let asked = server.requests();
        assert_eq!(asked[0].path, "/repos/someone/tatty-plans/tarball/0123");
        assert_eq!(asked[0].header("authorization"), Some("Bearer old-access"));
        let sent = files.requests();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].path, "/the-archive?token=short");
        assert_eq!(sent[0].header("authorization"), None);
        assert!(!format!("{sent:?}").contains("old-access"));
    }

    #[test]
    fn a_slow_download_goes_on_and_a_stuck_one_fails() {
        let server = Server::start();
        let limit = Duration::from_secs(1);
        let github = github_with_limit(&server, limit);
        let download = |reply: Reply| {
            server.prepare(reply);
            let mut text = String::new();
            let archive = github.archive(&keys(), "someone/tatty-plans", "0123");
            let mut archive = archive.ok().unwrap();
            archive.read_to_string(&mut text).map(|_| text)
        };

        let started = Instant::now();
        let slow = Reply::ok("the plans").slowly(limit / 5);
        assert_eq!(download(slow).unwrap(), "the plans");
        assert!(started.elapsed() > limit);

        assert!(download(Reply::ok("the plans").stuck()).is_err());
    }

    #[test]
    fn only_signing_in_posts() {
        let server = Server::start();
        let github = github(&server);

        server.prepare(Reply::ok(CODE));
        let code = github.code().unwrap();
        server.prepare(Reply::ok(NEW_KEYS));
        assert!(github.check(&code).is_ok());
        server.prepare(Reply::ok(NEW_KEYS));
        assert!(github.renew(&keys()).is_ok());
        server.prepare(Reply::ok(r#"{"id": 42}"#));
        assert!(github.account(&keys()).is_ok());
        server.prepare(Reply::ok(r#"{"installations": [{"id": 1}]}"#));
        server.prepare(repositories(["someone/tatty-plans"]));
        assert!(github.plans_repositories(&keys()).is_ok());
        server.prepare(Reply::ok("0".repeat(40)));
        assert!(github.newest_commit(&keys(), "someone/tatty-plans").is_ok());
        server.prepare(Reply::ok("the plans"));
        assert!(github
            .archive(&keys(), "someone/tatty-plans", "0123")
            .is_ok());

        server.prepare(Reply::ok("[]"));
        assert!(github
            .changed_pulls(&keys(), "acme/demo", 1, Some("\"1\""))
            .is_ok());
        server.prepare(Reply::ok("[]"));
        assert!(github.pulls(&keys(), "acme/demo", 1).is_ok());
        server.prepare(Reply::ok(r#"{"mergeable": true}"#));
        assert!(github.merging(&keys(), "acme/demo", 4).is_ok());
        server.prepare(Reply::ok(r#"{"check_runs": []}"#));
        assert!(github.check_runs(&keys(), "acme/demo", "0123", 1).is_ok());
        server.prepare(Reply::ok(
            r#"{"state": "pending", "total_count": 0, "statuses": []}"#,
        ));
        assert!(github.commit_status(&keys(), "acme/demo", "0123").is_ok());

        let requests = server.requests();
        assert_eq!(requests.len(), 13);
        for request in requests {
            let signs_in = ["/login/device/code", "/login/oauth/access_token"]
                .contains(&request.path.as_str());
            let expected = if signs_in { "POST" } else { "GET" };
            assert_eq!(request.method, expected, "{}", request.path);
        }
    }
}
