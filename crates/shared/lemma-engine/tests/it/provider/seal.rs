//! Sealing and opening secrets with keys derived from master secrets.

use std::error::Error;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use lemma_engine::provider::crypto::{CryptoError, derive_key, open, seal};

#[test]
fn sealed_secrets_open_only_under_their_master_secret() -> Result<(), Box<dyn Error>> {
    let key = derive_key("master");
    let (first, second) = (seal(&key, "sk-ключ")?, seal(&key, "sk-ключ")?);
    let mut tampered = STANDARD.decode(&first)?;
    *tampered.last_mut().ok_or("empty sealed payload")? ^= 1;

    assert_ne!(first, second, "each seal uses a fresh nonce");
    assert_eq!(
        (open(&derive_key("master"), &first)?, open(&key, &second)?),
        ("sk-ключ".to_owned(), "sk-ключ".to_owned())
    );
    let failures = [
        (open(&derive_key("rotated"), &first), CryptoError::Decrypt, "rotated master secret"),
        (open(&key, &STANDARD.encode(tampered)), CryptoError::Decrypt, "tampered payload"),
        (open(&key, "not base64!"), CryptoError::Encoding, "not base64"),
        (open(&key, &STANDARD.encode([0_u8; 11])), CryptoError::Encoding, "shorter than a nonce"),
    ];
    for (opened, error, case) in failures {
        assert_eq!(opened, Err(error), "{case}");
    }
    Ok(())
}
