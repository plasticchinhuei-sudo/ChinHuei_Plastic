use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use mn_sql_protocol::roles::ClientSource;
use rand::rngs::OsRng;
use rand::RngCore;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PkcePair {
    pub code_verifier: String,
    pub code_challenge: String,
    pub state: String,
}

impl PkcePair {
    pub fn generate() -> Self {
        let mut verifier_bytes = [0u8; 48];
        OsRng.fill_bytes(&mut verifier_bytes);
        let code_verifier = URL_SAFE_NO_PAD.encode(verifier_bytes);

        let mut hasher = Sha256::new();
        hasher.update(code_verifier.as_bytes());
        let code_challenge = URL_SAFE_NO_PAD.encode(hasher.finalize());

        let mut state_bytes = [0u8; 16];
        OsRng.fill_bytes(&mut state_bytes);
        let state = hex::encode(state_bytes);

        Self {
            code_verifier,
            code_challenge,
            state,
        }
    }
}

pub fn build_broker_login_url(
    server_url: &str,
    redirect_uri: &str,
    pkce: &PkcePair,
    client_source: ClientSource,
    device_id: &str,
) -> Result<String, url::ParseError> {
    let base = format!("{}/pc-login.html", server_url.trim_end_matches('/'));
    let mut parsed = url::Url::parse(&base)?;
    let src_str = match client_source {
        ClientSource::Web => "WEB",
        ClientSource::PcDesktop => "PC_DESKTOP",
        ClientSource::SketchupPlugin => "SKETCHUP_PLUGIN",
        ClientSource::External => "EXTERNAL",
    };
    parsed
        .query_pairs_mut()
        .append_pair("redirect", redirect_uri)
        .append_pair("state", &pkce.state)
        .append_pair("code_challenge", &pkce.code_challenge)
        .append_pair("client_source", src_str)
        .append_pair("device_id", device_id);
    Ok(parsed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_generate_produces_valid_s256_challenge() {
        let pair = PkcePair::generate();
        assert!(pair.code_verifier.len() >= 43);
        let mut hasher = Sha256::new();
        hasher.update(pair.code_verifier.as_bytes());
        assert_eq!(URL_SAFE_NO_PAD.encode(hasher.finalize()), pair.code_challenge);
        assert_eq!(pair.state.len(), 32);
    }
}
