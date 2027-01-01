//! Gets the plans from GitHub and keeps a copy of them on the device, with the pull
//! requests that tell how far their build is. Also finds and downloads a newer
//! version of the app.
//!
//! Holds no window code, so that any app can use it.

use std::io;

mod copy;
mod github;
mod new_version;
mod plans;
mod products;
mod pulls;

pub use new_version::{App, Download, NewVersion, NewVersions};
pub use plans::{CodeToEnter, Linkable, Plans, Shown, SignIn, Updated};
pub use products::{suggested_name, Product, ProductProblem};
pub use pulls::RepositoryProblem;

/// Tatty's registration on GitHub. Both values are public.
pub const CLIENT_ID: &str = "Iv23li3vRGFNUt1yRmgX";
/// The last part of the registration's public link.
pub const SHORT_NAME: &str = "tatty-plans";

/// How the name of every plans repository ends. Capitals make no difference.
pub const PLANS_ENDING: &str = "-plans";

/// Where GitHub is. Tests put a local server here.
pub struct Addresses {
    pub web: String,
    pub api: String,
}

impl Default for Addresses {
    fn default() -> Self {
        Self {
            web: "https://github.com".into(),
            api: "https://api.github.com".into(),
        }
    }
}

/// Keeps the sign-in in the device's protected storage. Each app has its own.
pub trait SignInStore: Send + Sync {
    fn load(&self) -> io::Result<Option<Vec<u8>>>;
    fn save(&self, sign_in: &[u8]) -> io::Result<()>;
    fn clear(&self) -> io::Result<()>;
}

/// Why the plans, the pull requests or the app could not be updated.
#[derive(Debug)]
pub enum Problem {
    SignInEnded,
    /// The repository can't be read any more.
    NoAccess,
    Unreachable,
    /// GitHub answered with something unexpected, in its own words.
    GitHub(String),
    /// The archive is broken or unsafe, or a new version of the app isn't whole.
    Archive(String),
    Device(io::Error),
}

impl From<io::Error> for Problem {
    fn from(error: io::Error) -> Self {
        Self::Device(error)
    }
}

/// An error from the device keeps its kind and its words.
impl Clone for Problem {
    fn clone(&self) -> Self {
        match self {
            Self::SignInEnded => Self::SignInEnded,
            Self::NoAccess => Self::NoAccess,
            Self::Unreachable => Self::Unreachable,
            Self::GitHub(text) => Self::GitHub(text.clone()),
            Self::Archive(reason) => Self::Archive(reason.clone()),
            Self::Device(error) => Self::Device(io::Error::new(error.kind(), error.to_string())),
        }
    }
}
