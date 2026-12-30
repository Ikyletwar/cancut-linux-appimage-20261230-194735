//! API key disimpan di penyimpanan rahasia sistem (Windows Credential Manager, Secret Service, atau Android Keystore), bukan di file setelan.
pub use crate::sistem::{secret_delete as delete, secret_load as load, secret_save as save};
