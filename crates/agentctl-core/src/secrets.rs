use crate::error::{AgentCtlError, Result};
use base64::{engine::general_purpose::STANDARD, Engine};

const SECRET_PREFIX: &str = "agctl:v1:";

/// Obfuscate API keys at rest (XOR + base64). Not cryptographic-grade; use env override for production secrets.
pub fn encode_secret(plain: &str) -> String {
    let key = machine_key();
    let encoded: Vec<u8> = plain
        .bytes()
        .enumerate()
        .map(|(i, b)| b ^ key[i % key.len()])
        .collect();
    format!("{SECRET_PREFIX}{}", STANDARD.encode(encoded))
}

pub fn decode_secret(stored: &str) -> Result<String> {
    if !stored.starts_with(SECRET_PREFIX) {
        return Err(AgentCtlError::Validation("invalid secret format".into()));
    }
    let key = machine_key();
    let bytes = STANDARD
        .decode(stored.trim_start_matches(SECRET_PREFIX))
        .map_err(|e| AgentCtlError::Validation(e.to_string()))?;
    let plain: String = bytes
        .iter()
        .enumerate()
        .map(|(i, b)| (b ^ key[i % key.len()]) as char)
        .collect();
    Ok(plain)
}

fn machine_key() -> Vec<u8> {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    home.bytes()
        .chain(b"agentctl-secret-key".iter().copied())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_secret() {
        let enc = encode_secret("sk-test-key-12345");
        let dec = decode_secret(&enc).unwrap();
        assert_eq!(dec, "sk-test-key-12345");
    }
}
