//! Gets the plans from GitHub and keeps a copy of them on the device.
//!
//! Holds no window code, so that any app can use it.

use std::io;

mod copy;
mod github;
mod plans;

pub use plans::{CodeToEnter, Plans, Shown, SignIn, Updated};

/// Tatty's registration on GitHub. Both values are public.
pub const CLIENT_ID: &str = "Iv23li3vRGFNUt1yRmgX";
/// The last part of the registration's public link.
pub const SHORT_NAME: &str = "tatty-plans";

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

/// Why the plans could not be updated.
#[derive(Debug)]
pub enum Problem {
    SignInEnded,
    /// The repository can't be read any more.
    NoAccess,
    Unreachable,
    /// GitHub answered with something unexpected, in its own words.
    GitHub(String),
    /// The archive is broken or unsafe.
    Archive(String),
    Device(io::Error),
}

impl From<io::Error> for Problem {
    fn from(error: io::Error) -> Self {
        Self::Device(error)
    }
}
