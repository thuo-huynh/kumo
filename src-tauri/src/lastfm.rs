//! Last.fm as a place to send listens to, with an API key the user made: Kumo has none of
//! its own, and never could keep one secret.

use std::collections::BTreeMap;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{AppError, Code, Result};
use crate::scrobble::{Outcome, Service};

const API: &str = "https://ws.audioscrobbler.com/2.0/";

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Key {
    pub key: String,
    pub secret: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    #[serde(flatten)]
    pub key: Key,
    pub session: String,
    pub user_name: String,
}

impl Key {
    /// Both are 32 hexadecimal digits.
    pub fn new(key: &str, secret: &str) -> Option<Self> {
        let clean = |text: &str| {
            let text = text.trim();
            (text.len() == 32 && text.bytes().all(|b| b.is_ascii_hexdigit()))
                .then(|| text.to_string())
        };
        Some(Self {
            key: clean(key)?,
            secret: clean(secret)?,
        })
    }

    /// The parameters of a call with its signature. `format` is no part of what is signed.
    fn signed(&self, method: &str, extra: Params) -> Params {
        let mut params = extra;
        params.insert("method".into(), method.into());
        params.insert("api_key".into(), self.key.clone());
        let mut text: String = params.iter().map(|(k, v)| format!("{k}{v}")).collect();
        text.push_str(&self.secret);
        params.insert("api_sig".into(), format!("{:x}", md5::compute(text)));
        params.insert("format".into(), "json".into());
        params
    }

    /// Where the user allows Kumo to scrobble for them.
    pub fn allow_address(&self, token: &str) -> String {
        format!(
            "https://www.last.fm/api/auth/?api_key={}&token={token}",
            self.key
        )
    }
}

/// Sorted by name, as the signature wants them.
type Params = BTreeMap<String, String>;

async fn call(client: &reqwest::Client, params: &Params) -> Result<Value> {
    // Without the address: it is the same for all, and errors are logged.
    let network = |e: reqwest::Error| AppError::new(Code::Network, e.without_url().to_string());
    let answer = client
        .post(API)
        .form(params)
        .send()
        .await
        .map_err(network)?;
    let status = answer.status();
    let text = answer.text().await.map_err(network)?;
    serde_json::from_str(&text)
        .map_err(|_| AppError::new(Code::Network, format!("Last.fm answered {status}")))
}

/// The number of the error in an answer.
fn refusal(answer: &Value) -> Option<u64> {
    answer["error"].as_u64()
}

/// The user has not pressed "Yes" on the page yet.
const NOT_ALLOWED_YET: u64 = 14;

fn said(answer: &Value, name: &str) -> Result<String> {
    match (&answer[name], refusal(answer)) {
        (Value::String(text), None) if !text.is_empty() => Ok(text.clone()),
        (_, Some(NOT_ALLOWED_YET)) => Err(AppError::new(
            Code::NotFound,
            "Last.fm has not been told yes yet",
        )),
        _ => Err(AppError::new(
            Code::InvalidInput,
            answer["message"].as_str().unwrap_or("No answer"),
        )),
    }
}

/// First step of signing in: a token for the user to say yes to.
pub async fn token(client: &reqwest::Client, key: &Key) -> Result<String> {
    let answer = call(client, &key.signed("auth.getToken", Params::new())).await?;
    said(&answer, "token")
}

/// Last step: the token, once allowed, becomes a session that does not run out.
pub async fn session(client: &reqwest::Client, key: &Key, token: &str) -> Result<Account> {
    let extra = Params::from([("token".into(), token.into())]);
    account(
        key,
        &call(client, &key.signed("auth.getSession", extra)).await?,
    )
}

fn account(key: &Key, answer: &Value) -> Result<Account> {
    // An error stands at the top, not in the session.
    let part = answer.get("session").unwrap_or(answer);
    Ok(Account {
        key: key.clone(),
        session: said(part, "key")?,
        user_name: said(part, "name")?,
    })
}

pub struct LastFm {
    pub client: reqwest::Client,
    pub account: Account,
}

/// What Last.fm calls the parts of a listen, which waits in the form ListenBrainz takes.
fn parts(metadata: &Value) -> Vec<(&'static str, String)> {
    let mut parts = Vec::new();
    for (theirs, ours) in [
        ("artist", "artist_name"),
        ("track", "track_name"),
        ("album", "release_name"),
    ] {
        if let Some(text) = metadata[ours].as_str().filter(|t| !t.is_empty()) {
            parts.push((theirs, text.to_string()));
        }
    }
    if let Some(ms) = metadata["additional_info"]["duration_ms"].as_u64() {
        parts.push(("duration", (ms / 1000).to_string()));
    }
    parts
}

fn scrobbles(listens: &[Value]) -> Params {
    let mut params = Params::new();
    for (i, listen) in listens.iter().enumerate() {
        for (name, value) in parts(&listen["track_metadata"]) {
            params.insert(format!("{name}[{i}]"), value);
        }
        let at = listen["listened_at"].as_i64().unwrap_or_default();
        params.insert(format!("timestamp[{i}]"), at.to_string());
    }
    params
}

fn outcome(answer: &Result<Value>) -> Outcome {
    match answer.as_ref().map(refusal) {
        Ok(None) => Outcome::Sent,
        // The session, the key or its signature is no good.
        Ok(Some(4 | 9 | 10 | 13 | 14 | 26)) => Outcome::Unauthorized,
        // Missing or impossible values.
        Ok(Some(6 | 7)) => Outcome::Rejected,
        _ => Outcome::Later,
    }
}

impl LastFm {
    async fn write(&self, method: &str, mut params: Params) -> Outcome {
        params.insert("sk".into(), self.account.session.clone());
        let params = self.account.key.signed(method, params);
        outcome(&call(&self.client, &params).await)
    }
}

#[async_trait]
impl Service for LastFm {
    async fn submit(&self, listens: &[Value]) -> Outcome {
        self.write("track.scrobble", scrobbles(listens)).await
    }

    async fn playing_now(&self, metadata: &Value) -> Outcome {
        let params = parts(metadata)
            .into_iter()
            .map(|(name, value)| (name.to_string(), value))
            .collect();
        self.write("track.updateNowPlaying", params).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn key() -> Key {
        Key::new(&"a".repeat(32), &format!(" {} ", "b".repeat(32))).unwrap()
    }

    #[test]
    fn a_call_is_signed_over_its_sorted_parameters() {
        let signed = key().signed(
            "auth.getSession",
            Params::from([("token".into(), "xyz".into())]),
        );
        let text = format!(
            "api_key{}methodauth.getSessiontokenxyz{}",
            "a".repeat(32),
            "b".repeat(32)
        );
        assert_eq!(signed["api_sig"], format!("{:x}", md5::compute(text)));
        assert_eq!(signed["format"], "json");
        // Ten comes before one, as "0" does before "]".
        let many: Vec<_> = (0..11).map(|_| json!({ "listened_at": 1 })).collect();
        let names: Vec<_> = scrobbles(&many).into_keys().collect();
        assert_eq!(
            names[..3],
            ["timestamp[0]", "timestamp[10]", "timestamp[1]"]
        );
        assert!(Key::new("short", &"b".repeat(32)).is_none());
    }

    #[test]
    fn a_listen_in_the_words_of_last_fm() {
        let listen = json!({ "listened_at": 1700, "track_metadata": {
            "artist_name": "Ana", "track_name": "Late", "additional_info": { "duration_ms": 200_999 } } });
        let params = scrobbles(&[listen]);
        let expected = [
            ("artist[0]", "Ana"),
            ("duration[0]", "200"),
            ("timestamp[0]", "1700"),
            ("track[0]", "Late"),
        ];
        let expected = expected.map(|(k, v)| (k.to_string(), v.to_string()));
        assert_eq!(params, Params::from(expected));
    }

    #[test]
    fn reads_the_answers() {
        let yes = json!({ "session": { "name": "ana", "key": "k", "subscriber": 0 } });
        let account = super::account(&key(), &yes).unwrap();
        assert_eq!(
            (account.user_name.as_str(), account.session.as_str()),
            ("ana", "k")
        );
        let code = |answer| super::account(&key(), &answer).err().unwrap().code;
        assert_eq!(
            code(json!({ "error": 14, "message": "no" })),
            Code::NotFound
        );
        assert_eq!(
            code(json!({ "error": 10, "message": "no" })),
            Code::InvalidInput
        );

        let said = |n: u64| outcome(&Ok(json!({ "error": n, "message": "" })));
        assert_eq!(outcome(&Ok(json!({ "scrobbles": {} }))), Outcome::Sent);
        assert_eq!(said(9), Outcome::Unauthorized);
        assert_eq!(said(6), Outcome::Rejected);
        for later in [8, 11, 16, 29] {
            assert_eq!(said(later), Outcome::Later);
        }
        assert_eq!(
            outcome(&Err(AppError::new(Code::Network, ""))),
            Outcome::Later
        );
    }
}
