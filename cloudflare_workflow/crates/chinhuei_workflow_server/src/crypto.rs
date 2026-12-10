use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use hmac::{Hmac, Mac};
use mn_sql_protocol::auth::{GoogleIdTokenClaims, JwtClaims};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Deserialize)]
struct JwtHeader {
    alg: String,
    kid: Option<String>,
}

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn sign_hs256_jwt(claims: &JwtClaims, secret: &str) -> Result<String, String> {
    if secret.trim().is_empty() {
        return Err("missing jwt secret".into());
    }
    let header_b64 = URL_SAFE_NO_PAD.encode(br#"{"alg":"HS256","typ":"JWT"}"#);
    let payload_json = serde_json::to_vec(claims).map_err(|e| e.to_string())?;
    let payload_b64 = URL_SAFE_NO_PAD.encode(payload_json);
    let signing_input = format!("{header_b64}.{payload_b64}");

    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).map_err(|e| format!("hmac init: {e}"))?;
    mac.update(signing_input.as_bytes());
    let sig_b64 = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    Ok(format!("{signing_input}.{sig_b64}"))
}

pub fn verify_hs256_jwt(token: &str, secret: &str, now_unix: i64) -> Result<JwtClaims, String> {
    if secret.trim().is_empty() {
        return Err("missing jwt secret".into());
    }
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return Err("malformed jwt".into());
    }
    let header_bytes = URL_SAFE_NO_PAD
        .decode(parts[0])
        .map_err(|_| "invalid jwt header".to_string())?;
    let header: JwtHeader =
        serde_json::from_slice(&header_bytes).map_err(|_| "invalid jwt header json".to_string())?;
    if header.alg != "HS256" {
        return Err("unsupported jwt alg".into());
    }

    let signing_input = format!("{}.{}", parts[0], parts[1]);
    let provided_sig = URL_SAFE_NO_PAD
        .decode(parts[2])
        .map_err(|_| "invalid jwt signature encoding".to_string())?;

    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).map_err(|e| format!("hmac init: {e}"))?;
    mac.update(signing_input.as_bytes());
    let expected_sig = mac.finalize().into_bytes();

    if provided_sig.len() != expected_sig.len()
        || !bool::from(provided_sig.as_slice().ct_eq(expected_sig.as_slice()))
    {
        return Err("invalid jwt signature".into());
    }

    let payload_bytes = URL_SAFE_NO_PAD
        .decode(parts[1])
        .map_err(|_| "invalid jwt payload".to_string())?;
    let claims: JwtClaims = serde_json::from_slice(&payload_bytes)
        .map_err(|_| "invalid jwt claims json".to_string())?;

    if claims.exp <= now_unix {
        return Err("jwt expired".into());
    }
    Ok(claims)
}

pub fn verify_pkce_s256(code_verifier: &str, expected_challenge: &str) -> bool {
    let len = code_verifier.len();
    if !(43..=128).contains(&len) {
        return false;
    }
    let mut hasher = Sha256::new();
    hasher.update(code_verifier.as_bytes());
    let computed = URL_SAFE_NO_PAD.encode(hasher.finalize());
    let a = computed.as_bytes();
    let b = expected_challenge.as_bytes();
    a.len() == b.len() && bool::from(a.ct_eq(b))
}

pub fn parse_google_id_token(
    id_token: &str,
) -> Result<(String, GoogleIdTokenClaims, String, Vec<u8>), String> {
    let parts: Vec<&str> = id_token.split('.').collect();
    if parts.len() != 3 {
        return Err("malformed google id_token".into());
    }
    let header_bytes = URL_SAFE_NO_PAD
        .decode(parts[0])
        .map_err(|_| "invalid id_token header".to_string())?;
    let header: JwtHeader = serde_json::from_slice(&header_bytes)
        .map_err(|_| "invalid id_token header json".to_string())?;
    if header.alg != "RS256" {
        return Err("google id_token must use RS256".into());
    }
    let kid = header
        .kid
        .filter(|k| !k.trim().is_empty())
        .ok_or_else(|| "missing kid in google id_token".to_string())?;

    let payload_bytes = URL_SAFE_NO_PAD
        .decode(parts[1])
        .map_err(|_| "invalid id_token payload".to_string())?;
    let claims: GoogleIdTokenClaims = serde_json::from_slice(&payload_bytes)
        .map_err(|_| "invalid id_token claims json".to_string())?;

    let sig_bytes = URL_SAFE_NO_PAD
        .decode(parts[2])
        .map_err(|_| "invalid id_token signature".to_string())?;
    let signing_input = format!("{}.{}", parts[0], parts[1]);
    Ok((kid, claims, signing_input, sig_bytes))
}

#[cfg(target_arch = "wasm32")]
mod wasm_runtime {
    use super::*;
    use chrono::{DateTime, Utc};
    use mn_sql_protocol::auth::validate_google_claims;
    use serde::Deserialize;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use worker::{Error, Fetch, Method, Request, Result};

    #[derive(Debug, Deserialize)]
    struct GoogleCertsResponse {
        keys: Vec<serde_json::Value>,
    }

    pub fn now_unix_secs() -> i64 {
        (js_sys::Date::now() / 1000.0).floor() as i64
    }

    pub fn unix_to_iso8601(secs: i64) -> String {
        DateTime::<Utc>::from_timestamp(secs, 0)
            .map(|dt| dt.format("%Y-%m-%dT%H:%M:%SZ").to_string())
            .unwrap_or_else(|| "1970-01-01T00:00:00Z".to_string())
    }

    fn web_crypto() -> Result<web_sys::Crypto> {
        let crypto_val = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("crypto"))
            .map_err(|e| Error::JsError(format!("missing global crypto: {e:?}")))?;
        crypto_val
            .dyn_into::<web_sys::Crypto>()
            .map_err(|_| Error::JsError("global.crypto is not web_sys::Crypto".into()))
    }

    pub fn random_hex(bytes: usize) -> Result<String> {
        let mut buf = vec![0u8; bytes];
        web_crypto()?
            .get_random_values_with_u8_array(&mut buf)
            .map_err(|e| Error::JsError(format!("getRandomValues failed: {e:?}")))?;
        Ok(hex::encode(buf))
    }

    pub fn new_id(prefix: &str) -> Result<String> {
        Ok(format!("{prefix}_{}", random_hex(16)?))
    }

    pub async fn verify_google_id_token_jwks(
        id_token: &str,
        expected_aud: &str,
    ) -> Result<GoogleIdTokenClaims> {
        let (kid, claims, signing_input, sig_bytes) =
            parse_google_id_token(id_token).map_err(Error::RustError)?;

        validate_google_claims(&claims, expected_aud, now_unix_secs())
            .map_err(|e| Error::RustError(e.to_string()))?;

        let req = Request::new("https://www.googleapis.com/oauth2/v3/certs", Method::Get)?;
        let mut resp = Fetch::Request(req).send().await?;
        if resp.status_code() != 200 {
            return Err(Error::RustError(format!(
                "failed to fetch google certs: HTTP {}",
                resp.status_code()
            )));
        }
        let certs: GoogleCertsResponse = resp.json().await?;
        let jwk = certs
            .keys
            .into_iter()
            .find(|k| k.get("kid").and_then(|v| v.as_str()) == Some(kid.as_str()))
            .ok_or_else(|| Error::RustError("matching google jwk kid not found".into()))?;

        let subtle = web_crypto()?.subtle();

        let jwk_str = serde_json::to_string(&jwk).map_err(|e| Error::RustError(e.to_string()))?;
        let jwk_js = js_sys::JSON::parse(&jwk_str)
            .map_err(|e| Error::JsError(format!("jwk JSON.parse failed: {e:?}")))?;
        let jwk_obj: js_sys::Object = jwk_js
            .dyn_into()
            .map_err(|_| Error::JsError("jwk is not an object".into()))?;

        let import_alg = js_sys::Object::new();
        js_sys::Reflect::set(
            &import_alg,
            &JsValue::from_str("name"),
            &JsValue::from_str("RSASSA-PKCS1-v1_5"),
        )
        .map_err(|e| Error::JsError(format!("{e:?}")))?;
        js_sys::Reflect::set(
            &import_alg,
            &JsValue::from_str("hash"),
            &JsValue::from_str("SHA-256"),
        )
        .map_err(|e| Error::JsError(format!("{e:?}")))?;

        let usages = js_sys::Array::of1(&JsValue::from_str("verify"));
        let import_promise = subtle
            .import_key_with_object("jwk", &jwk_obj, &import_alg, false, &usages)
            .map_err(|e| Error::JsError(format!("import_key failed: {e:?}")))?;
        let key_val = JsFuture::from(import_promise)
            .await
            .map_err(|e| Error::JsError(format!("import_key await failed: {e:?}")))?;
        let crypto_key: web_sys::CryptoKey = key_val
            .dyn_into()
            .map_err(|_| Error::JsError("imported key is not CryptoKey".into()))?;

        let verify_alg = js_sys::Object::new();
        js_sys::Reflect::set(
            &verify_alg,
            &JsValue::from_str("name"),
            &JsValue::from_str("RSASSA-PKCS1-v1_5"),
        )
        .map_err(|e| Error::JsError(format!("{e:?}")))?;

        let mut sig = sig_bytes;
        let mut data = signing_input.into_bytes();
        let verify_promise = subtle
            .verify_with_object_and_u8_array_and_u8_array(
                &verify_alg,
                &crypto_key,
                &mut sig,
                &mut data,
            )
            .map_err(|e| Error::JsError(format!("subtle verify failed: {e:?}")))?;
        let verified = JsFuture::from(verify_promise)
            .await
            .map_err(|e| Error::JsError(format!("verify await failed: {e:?}")))?;
        if !verified.as_bool().unwrap_or(false) {
            return Err(Error::RustError("google id_token signature invalid".into()));
        }

        Ok(claims)
    }
}

#[cfg(target_arch = "wasm32")]
pub use wasm_runtime::*;

#[cfg(not(target_arch = "wasm32"))]
mod host_stubs {
    use super::*;
    use worker::{Error, Result};

    pub fn now_unix_secs() -> i64 {
        chrono::Utc::now().timestamp()
    }

    pub fn unix_to_iso8601(secs: i64) -> String {
        chrono::DateTime::<chrono::Utc>::from_timestamp(secs, 0)
            .map(|dt| dt.format("%Y-%m-%dT%H:%M:%SZ").to_string())
            .unwrap_or_else(|| "1970-01-01T00:00:00Z".to_string())
    }

    pub fn random_hex(_bytes: usize) -> Result<String> {
        Err(Error::RustError("wasm32 only".into()))
    }

    pub fn new_id(_prefix: &str) -> Result<String> {
        Err(Error::RustError("wasm32 only".into()))
    }

    pub async fn verify_google_id_token_jwks(
        _id_token: &str,
        _expected_aud: &str,
    ) -> Result<GoogleIdTokenClaims> {
        Err(Error::RustError("wasm32 only".into()))
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use host_stubs::*;

#[cfg(test)]
mod tests {
    use super::*;
    use mn_sql_protocol::roles::{ClientSource, Role, UserStatus};

    fn sample_claims(exp: i64) -> JwtClaims {
        JwtClaims {
            sub: "usr_1".into(),
            email: "ntoan.pham@gmail.com".into(),
            name: "Toan".into(),
            role: Role::Admin,
            status: UserStatus::Active,
            perm_ver: 1,
            client_source: ClientSource::Web,
            iat: 1_900_000_000,
            exp,
        }
    }

    #[test]
    fn jwt_hs256_roundtrip_and_tamper_rejection() {
        let secret = "0123456789abcdef0123456789abcdef";
        let claims = sample_claims(2_000_000_000);
        let token = sign_hs256_jwt(&claims, secret).unwrap();

        let verified = verify_hs256_jwt(&token, secret, 1_900_000_100).unwrap();
        assert_eq!(verified, claims);

        assert!(verify_hs256_jwt(&token, "wrong_secret", 1_900_000_100).is_err());

        let mut tampered = token.clone();
        let last = tampered.pop().unwrap();
        tampered.push(if last == 'a' { 'b' } else { 'a' });
        assert!(verify_hs256_jwt(&tampered, secret, 1_900_000_100).is_err());

        let expired = sign_hs256_jwt(&sample_claims(1_800_000_000), secret).unwrap();
        assert_eq!(
            verify_hs256_jwt(&expired, secret, 1_900_000_000).unwrap_err(),
            "jwt expired"
        );
    }

    #[test]
    fn pkce_s256_verification() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let mut hasher = Sha256::new();
        hasher.update(verifier.as_bytes());
        let challenge = URL_SAFE_NO_PAD.encode(hasher.finalize());

        assert!(verify_pkce_s256(verifier, &challenge));
        assert!(!verify_pkce_s256("wrong_verifier_with_valid_length_43_chars_ok", &challenge));
        assert!(!verify_pkce_s256("too_short", &challenge));
    }

    #[test]
    fn sha256_hex_is_deterministic() {
        assert_eq!(
            sha256_hex("hello"),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }
}
