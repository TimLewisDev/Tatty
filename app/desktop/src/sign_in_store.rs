//! Keeps the sign-in where the system keeps passwords: in the Windows Credential
//! Manager, or on Android encrypted with a key in the Android Keystore.

#[cfg(windows)]
use std::collections::HashMap;
use std::io;
use std::sync::Arc;

#[cfg(target_os = "android")]
use android_native_keyring_store::Store;
use github_plans::SignInStore;
use keyring_core::{CredentialStore, Entry, Error};
#[cfg(windows)]
use windows_native_keyring_store::Store;

pub struct DeviceStore(Entry);

impl DeviceStore {
    #[cfg(windows)]
    pub fn new() -> io::Result<Self> {
        let store: Arc<CredentialStore> = Store::new().map_err(other)?;
        // Local keeps it on this PC. Otherwise Windows may copy it to the
        // person's other PCs in a company network.
        let entry = Entry::new_in_store_with_modifiers(
            &store,
            "dev.timlewis.tatty.desktop",
            "GitHub",
            &HashMap::from([("persistence", "Local")]),
        );
        entry.map(Self).map_err(other)
    }

    #[cfg(target_os = "android")]
    pub fn new() -> io::Result<Self> {
        let store: Arc<CredentialStore> = Store::new().map_err(other)?;
        let entry = Entry::new_in_store(&store, "dev.timlewis.tatty", "GitHub");
        entry.map(Self).map_err(other)
    }
}

impl SignInStore for DeviceStore {
    fn load(&self) -> io::Result<Option<Vec<u8>>> {
        match self.0.get_secret() {
            Ok(sign_in) => Ok(Some(sign_in)),
            Err(Error::NoEntry) => Ok(None),
            Err(error) => Err(other(error)),
        }
    }

    fn save(&self, sign_in: &[u8]) -> io::Result<()> {
        self.0.set_secret(sign_in).map_err(other)
    }

    fn clear(&self) -> io::Result<()> {
        match self.0.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(error) => Err(other(error)),
        }
    }
}

/// Passes on only the error's text, because the error itself can hold the
/// stored bytes.
fn other(error: Error) -> io::Error {
    io::Error::other(error.to_string())
}
