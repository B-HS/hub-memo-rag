use std::time::Duration;

use reqwest::{Client, Method, StatusCode};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use url::Url;

use crate::{config::Config, secret::Secret};

/// How long the hub may wait for work before it answers that there is none.
const WAIT_SECONDS: u64 = 25;
/// Longer than the hub waits.
const TIMEOUT: Duration = Duration::from_secs(WAIT_SECONDS + 15);

#[derive(Debug, thiserror::Error)]
pub enum HubError {
    #[error("the hub did not answer: {0}")]
    Unreachable(#[source] reqwest::Error),
    #[error("the hub refused the token with {0}")]
    TokenRefused(StatusCode),
    #[error("the hub works with another model")]
    OtherModel,
    #[error("the hub refused with {0}")]
    Refused(StatusCode),
}

/// The API of the hub, as far as this server may use it.
pub struct Hub {
    client: Client,
    work_url: Url,
    results_url: Url,
    token: Secret,
    model: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WorkRequest<'a> {
    model: &'a str,
    wait_seconds: u64,
}

/// What the hub needs vectors for.
#[derive(Debug, Default, Deserialize)]
pub struct Work {
    /// Somebody waits for these.
    #[serde(default)]
    pub questions: Vec<Question>,
    #[serde(default)]
    pub chunks: Vec<Chunk>,
}

#[derive(Debug, Deserialize)]
pub struct Question {
    pub id: String,
    pub text: String,
}

/// A part of a memo.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chunk {
    pub id: u64,
    /// The hub only takes a vector for the text that it has now.
    pub content_hash: String,
    pub text: String,
}

#[derive(Debug, Default, Serialize)]
pub struct Results {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub questions: Vec<QuestionVector>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub chunks: Vec<ChunkVector>,
    /// The model cannot do anything with these. The hub leaves them out until their text changes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub failed: Vec<FailedChunk>,
}

#[derive(Debug, Serialize)]
pub struct QuestionVector {
    pub id: String,
    pub vector: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChunkVector {
    pub id: u64,
    pub content_hash: String,
    pub vector: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FailedChunk {
    pub id: u64,
    pub content_hash: String,
}

#[derive(Serialize)]
struct NamedResults<'a> {
    model: &'a str,
    #[serde(flatten)]
    results: &'a Results,
}

/// What became of the results.
#[derive(Debug, Deserialize)]
pub struct Receipt {
    #[serde(default)]
    pub stored: usize,
    /// How many texts have changed in the meantime. The hub gives them out again.
    #[serde(default)]
    pub stale: usize,
}

#[derive(Deserialize)]
struct Envelope<T> {
    data: T,
}

impl Work {
    pub fn is_empty(&self) -> bool {
        self.questions.is_empty() && self.chunks.is_empty()
    }
}

impl Hub {
    pub fn new(client: Client, config: &Config) -> Result<Self, url::ParseError> {
        Ok(Self {
            client,
            work_url: config.hub_url.join("api/memo/rag/work")?,
            results_url: config.hub_url.join("api/memo/rag/results")?,
            token: config.hub_token.clone(),
            model: config.model.clone(),
        })
    }

    /// Asks for work, and waits for some time if there is none.
    pub async fn work(&self) -> Result<Work, HubError> {
        let request = WorkRequest {
            model: &self.model,
            wait_seconds: WAIT_SECONDS,
        };
        self.send(Method::POST, &self.work_url, &request).await
    }

    pub async fn store(&self, results: &Results) -> Result<Receipt, HubError> {
        let named = NamedResults {
            model: &self.model,
            results,
        };
        self.send(Method::PUT, &self.results_url, &named).await
    }

    async fn send<T: DeserializeOwned>(&self, method: Method, url: &Url, body: &impl Serialize) -> Result<T, HubError> {
        let request = self.client.request(method, url.clone()).bearer_auth(self.token.reveal());
        let response = request.timeout(TIMEOUT).json(body).send().await.map_err(HubError::Unreachable)?;
        match response.status() {
            status if status.is_success() => {
                let Envelope { data } = response.json().await.map_err(HubError::Unreachable)?;
                Ok(data)
            }
            status @ (StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) => Err(HubError::TokenRefused(status)),
            StatusCode::CONFLICT => Err(HubError::OtherModel),
            status => Err(HubError::Refused(status)),
        }
    }
}
