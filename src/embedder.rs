use std::time::Duration;

use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::{
    config::Config,
    secret::Secret,
    vector::{self, VectorError},
};

/// A server without a graphics card needs some seconds for many long texts.
const TIMEOUT: Duration = Duration::from_mins(2);

/// What a model wants to have in front of a text, so that it knows what the text is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Prompts {
    pub question: String,
    pub passage: String,
}

#[derive(Debug, thiserror::Error)]
pub enum EmbedderError {
    #[error("the server for embeddings did not answer: {0}")]
    Unreachable(#[source] reqwest::Error),
    #[error("the server for embeddings refused with {0}")]
    Refused(StatusCode),
    #[error("the server for embeddings answered with {found} vectors for {asked} texts")]
    Incomplete { found: usize, asked: usize },
    #[error(transparent)]
    Unusable(#[from] VectorError),
}

impl EmbedderError {
    /// Whether the texts are to blame, so that asking again for the same ones cannot help.
    pub fn is_about_texts(&self) -> bool {
        match self {
            Self::Refused(status) => {
                matches!(
                    status,
                    &StatusCode::BAD_REQUEST | &StatusCode::PAYLOAD_TOO_LARGE | &StatusCode::UNPROCESSABLE_ENTITY
                )
            }
            Self::Unusable(error) => *error == VectorError::NoDirection,
            Self::Unreachable(_) | Self::Incomplete { .. } => false,
        }
    }
}

/// The server that runs the model. It speaks the language of `OpenAI`, as most of them do.
pub struct Embedder {
    client: Client,
    url: Url,
    key: Option<Secret>,
    model: String,
    dimensions: usize,
    batch: usize,
}

#[derive(Serialize)]
struct Request<'a> {
    model: &'a str,
    input: &'a [String],
}

#[derive(Deserialize)]
struct Answer {
    data: Vec<Embedding>,
}

#[derive(Deserialize)]
struct Embedding {
    index: usize,
    embedding: Vec<f32>,
}

impl Embedder {
    pub fn new(client: Client, config: &Config) -> Result<Self, url::ParseError> {
        Ok(Self {
            client,
            url: config.embeddings_url.join("v1/embeddings")?,
            key: config.embeddings_key.clone(),
            model: config.served_model.clone(),
            dimensions: config.dimensions,
            batch: config.batch,
        })
    }

    /// Turns texts into vectors, in the same order.
    pub async fn embed(&self, texts: &[String]) -> Result<Vec<String>, EmbedderError> {
        let mut vectors = Vec::with_capacity(texts.len());
        for batch in texts.chunks(self.batch) {
            vectors.extend(self.embed_batch(batch).await?);
        }
        Ok(vectors)
    }

    async fn embed_batch(&self, texts: &[String]) -> Result<Vec<String>, EmbedderError> {
        let mut request = self.client.post(self.url.clone()).timeout(TIMEOUT).json(&Request {
            model: &self.model,
            input: texts,
        });
        if let Some(key) = &self.key {
            request = request.bearer_auth(key.reveal());
        }
        let response = request.send().await.map_err(EmbedderError::Unreachable)?;
        // What the server says may repeat the texts, so it does not go into the error.
        if !response.status().is_success() {
            return Err(EmbedderError::Refused(response.status()));
        }
        let Answer { mut data } = response.json().await.map_err(EmbedderError::Unreachable)?;
        data.sort_by_key(|embedding| embedding.index);
        if !data.iter().map(|embedding| embedding.index).eq(0..texts.len()) {
            return Err(EmbedderError::Incomplete {
                found: data.len(),
                asked: texts.len(),
            });
        }
        let vectors = data
            .iter()
            .map(|Embedding { embedding, .. }| vector::encode(embedding, self.dimensions));
        Ok(vectors.collect::<Result<_, _>>()?)
    }
}
