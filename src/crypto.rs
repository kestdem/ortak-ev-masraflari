use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use pbkdf2::pbkdf2_hmac;
use serde::{de::DeserializeOwned, Serialize};
use sha2::{Digest, Sha256};

use crate::models::EncryptedEnvelope;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CryptoError {
    InvalidKey,
    EncryptionFailed,
    DecryptionFailed,
    InvalidBase64,
    InvalidUtf8,
}

#[derive(Clone)]
pub struct HouseKey([u8; 32]);

impl HouseKey {
    pub fn derive_from_invite(invite_code: &str, salt: &str) -> Result<Self, CryptoError> {
        let normalized = invite_code.trim().to_uppercase();
        if normalized.is_empty() || salt.is_empty() {
            return Err(CryptoError::InvalidKey);
        }
        let mut key = [0u8; 32];
        pbkdf2_hmac::<Sha256>(normalized.as_bytes(), salt.as_bytes(), 100_000, &mut key);
        Ok(Self(key))
    }
}

pub fn invite_hash(invite_code: &str) -> String {
    let normalized = invite_code.trim().to_uppercase();
    let digest = Sha256::digest(normalized.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn generate_invite_code() -> String {
    const CHARSET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut bytes = [0u8; 8];
    getrandom::getrandom(&mut bytes).expect("getrandom failed");
    let chars: Vec<char> = bytes
        .iter()
        .map(|b| CHARSET[(*b as usize) % CHARSET.len()] as char)
        .collect();
    format!(
        "EV-{}-{}",
        chars[0..4].iter().collect::<String>(),
        chars[4..8].iter().collect::<String>()
    )
}

pub fn generate_salt() -> String {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).expect("getrandom failed");
    B64.encode(bytes)
}

pub fn encrypt_json<T: Serialize>(
    key: &HouseKey,
    value: &T,
) -> Result<EncryptedEnvelope, CryptoError> {
    let json = serde_json::to_vec(value).map_err(|_| CryptoError::EncryptionFailed)?;
    let cipher = Aes256Gcm::new_from_slice(&key.0).map_err(|_| CryptoError::InvalidKey)?;
    let mut iv = [0u8; 12];
    getrandom::getrandom(&mut iv).map_err(|_| CryptoError::EncryptionFailed)?;
    let nonce = Nonce::from_slice(&iv);
    let ciphertext = cipher
        .encrypt(nonce, json.as_ref())
        .map_err(|_| CryptoError::EncryptionFailed)?;
    Ok(EncryptedEnvelope {
        iv: B64.encode(iv),
        ciphertext: B64.encode(ciphertext),
    })
}

pub fn decrypt_json<T: DeserializeOwned>(
    key: &HouseKey,
    env: &EncryptedEnvelope,
) -> Result<T, CryptoError> {
    let iv_bytes = B64
        .decode(env.iv.as_bytes())
        .map_err(|_| CryptoError::InvalidBase64)?;
    if iv_bytes.len() != 12 {
        return Err(CryptoError::DecryptionFailed);
    }
    let ct_bytes = B64
        .decode(env.ciphertext.as_bytes())
        .map_err(|_| CryptoError::InvalidBase64)?;
    let cipher = Aes256Gcm::new_from_slice(&key.0).map_err(|_| CryptoError::InvalidKey)?;
    let nonce = Nonce::from_slice(&iv_bytes);
    let plaintext = cipher
        .decrypt(nonce, ct_bytes.as_ref())
        .map_err(|_| CryptoError::DecryptionFailed)?;
    serde_json::from_slice(&plaintext).map_err(|_| CryptoError::InvalidUtf8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct SamplePayload {
        description: String,
        amount_kurus: i64,
    }

    #[test]
    fn roundtrip_encrypt_and_decrypt_with_derived_key() {
        let salt = generate_salt();
        let key = HouseKey::derive_from_invite("EV-ABCD-2345", &salt).unwrap();
        let payload = SamplePayload {
            description: "Market alışverişi".into(),
            amount_kurus: 45075,
        };
        let env = encrypt_json(&key, &payload).unwrap();
        assert!(!env.ciphertext.contains("Market"));
        let decoded: SamplePayload = decrypt_json(&key, &env).unwrap();
        assert_eq!(decoded, payload);
    }

    #[test]
    fn wrong_invite_code_fails_decryption() {
        let salt = generate_salt();
        let key1 = HouseKey::derive_from_invite("EV-AAAA-2222", &salt).unwrap();
        let key2 = HouseKey::derive_from_invite("EV-BBBB-3333", &salt).unwrap();
        let env = encrypt_json(&key1, &"gizli veri".to_string()).unwrap();
        assert!(matches!(
            decrypt_json::<String>(&key2, &env),
            Err(CryptoError::DecryptionFailed)
        ));
    }

    #[test]
    fn invite_code_matches_expected_format() {
        let code = generate_invite_code();
        assert!(code.starts_with("EV-"));
        assert_eq!(code.len(), 12);
    }
}
