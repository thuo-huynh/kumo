//! The real requests. Those with the session follow no redirect and speak only https, so it
//! reaches Spotify and nothing else.

use std::time::Duration;

use async_trait::async_trait;
use reqwest::header::{HeaderValue, ACCEPT_LANGUAGE, AUTHORIZATION, COOKIE, RETRY_AFTER};
use reqwest::{Client, RequestBuilder};
use serde_json::Value;

use super::account::{Reply, Wire};
use crate::error::{AppError, Code, Result};

const QUERY_URL: &str = "https://api-partner.spotify.com/pathfinder/v2/query";
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";

pub struct Live(Client);

/// Without the address, which carries the one-time code.
fn failed(error: reqwest::Error) -> AppError {
    AppError::new(Code::Network, error.without_url().to_string())
}

fn secret(text: String) -> Result<HeaderValue> {
    let mut value = HeaderValue::from_str(&text)
        .map_err(|_| AppError::new(Code::InvalidInput, "Not a Spotify session"))?;
    value.set_sensitive(true);
    Ok(value)
}

impl Live {
    pub fn new() -> reqwest::Result<Self> {
        Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(30))
            .build()
            .map(Self)
    }

    async fn send(&self, request: RequestBuilder, sp_dc: Option<&str>) -> Result<Reply> {
        let mut request = request
            .header("Accept", "application/json, text/html, */*")
            .header("App-Platform", "WebPlayer")
            .header("Referer", "https://open.spotify.com/");
        if let Some(sp_dc) = sp_dc {
            request = request.header(COOKIE, secret(format!("sp_dc={sp_dc}"))?);
        }
        let response = request.send().await.map_err(failed)?;
        let wait = response.headers().get(RETRY_AFTER);
        Ok(Reply {
            status: response.status().as_u16(),
            wait: wait
                .and_then(|w| w.to_str().ok()?.parse().ok())
                .map(Duration::from_secs),
            body: response.text().await.map_err(failed)?,
        })
    }
}

#[async_trait]
impl Wire for Live {
    async fn get(&self, url: &str, sp_dc: Option<&str>) -> Result<Reply> {
        self.send(self.0.get(url), sp_dc).await
    }

    async fn query(
        &self,
        token: &str,
        sp_dc: &str,
        body: &Value,
        languages: Option<&str>,
    ) -> Result<Reply> {
        let mut request = self
            .0
            .post(QUERY_URL)
            .header(AUTHORIZATION, secret(format!("Bearer {token}"))?)
            .json(body);
        if let Some(languages) = languages {
            request = request.header(ACCEPT_LANGUAGE, languages);
        }
        self.send(request, Some(sp_dc)).await
    }
}
