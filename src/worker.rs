use std::{slice, time::Duration};

use reqwest::{Client, redirect::Policy};
use tokio::time::sleep;

use crate::{
    config::Config,
    embedder::{Embedder, EmbedderError, Prompts},
    hub::{Chunk, ChunkVector, FailedChunk, Hub, HubError, Question, QuestionVector, Results, Work},
};

const FIRST_PAUSE: Duration = Duration::from_secs(1);
const LONGEST_PAUSE: Duration = Duration::from_mins(1);
/// Nothing but new settings help, so asking often would only fill the logs of the hub.
const REFUSED_PAUSE: Duration = Duration::from_mins(5);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("the connections cannot be made: {0}")]
    Client(#[from] reqwest::Error),
    #[error("an address is not usable: {0}")]
    Address(#[from] url::ParseError),
}

#[derive(Debug, thiserror::Error)]
enum RoundError {
    #[error(transparent)]
    Hub(#[from] HubError),
    #[error(transparent)]
    Embedder(#[from] EmbedderError),
}

/// Takes work from the hub until it is told to stop.
pub struct Worker {
    hub: Hub,
    embedder: Embedder,
    prompts: Prompts,
}

impl RoundError {
    /// How long to wait after a number of failures in a row.
    fn pause(&self, failures: u32) -> Duration {
        match self {
            Self::Hub(HubError::TokenRefused(_) | HubError::OtherModel) => REFUSED_PAUSE,
            _ => FIRST_PAUSE.saturating_mul(2u32.saturating_pow(failures - 1)).min(LONGEST_PAUSE),
        }
    }
}

impl Worker {
    pub fn new(config: &Config) -> Result<Self, StartError> {
        // A redirect would take the token and the memos to another address.
        let client = Client::builder()
            .user_agent(concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(CONNECT_TIMEOUT)
            .redirect(Policy::none())
            .build()?;
        Ok(Self {
            hub: Hub::new(client.clone(), config)?,
            embedder: Embedder::new(client, config)?,
            prompts: config.prompts.clone(),
        })
    }

    /// Works for as long as it is polled. Whatever is lost when it stops, the hub gives out again.
    pub async fn run(&self) {
        let mut failures = 0;
        loop {
            match self.round().await {
                Ok(()) if failures > 0 => {
                    tracing::info!("working again");
                    failures = 0;
                }
                Ok(()) => {}
                Err(error) => {
                    failures += 1;
                    let pause = error.pause(failures);
                    tracing::warn!(%error, failures, pause_seconds = pause.as_secs(), "a round has failed");
                    sleep(pause).await;
                }
            }
        }
    }

    /// Asks for work once and does it. Questions go first, because somebody waits for the answer.
    async fn round(&self) -> Result<(), RoundError> {
        let work = self.hub.work().await?;
        if work.is_empty() {
            return Ok(());
        }
        let Work { questions, chunks } = work;
        if !questions.is_empty() {
            self.answer(questions).await?;
        }
        if !chunks.is_empty() {
            self.index(chunks).await?;
        }
        Ok(())
    }

    async fn answer(&self, questions: Vec<Question>) -> Result<(), RoundError> {
        let texts = with_prompt(&self.prompts.question, questions.iter().map(|question| &question.text));
        let vectors = self.embedder.embed(&texts).await?;
        let questions = questions.into_iter().zip(vectors);
        let results = Results {
            questions: questions
                .map(|(Question { id, .. }, vector)| QuestionVector { id, vector })
                .collect(),
            ..Results::default()
        };
        self.hub.store(&results).await?;
        Ok(())
    }

    async fn index(&self, chunks: Vec<Chunk>) -> Result<(), RoundError> {
        let texts = with_prompt(&self.prompts.passage, chunks.iter().map(|chunk| &chunk.text));
        let vectors = match self.embedder.embed(&texts).await {
            Ok(vectors) => vectors.into_iter().map(Some).collect(),
            Err(error) if error.is_about_texts() => self.embed_each(&texts).await?,
            Err(error) => return Err(error.into()),
        };
        let mut results = Results::default();
        for (Chunk { id, content_hash, .. }, vector) in chunks.into_iter().zip(vectors) {
            match vector {
                Some(vector) => results.chunks.push(ChunkVector { id, content_hash, vector }),
                None => results.failed.push(FailedChunk { id, content_hash }),
            }
        }
        let receipt = self.hub.store(&results).await?;
        tracing::info!(
            stored = receipt.stored,
            stale = receipt.stale,
            failed = results.failed.len(),
            "indexed some memos"
        );
        Ok(())
    }

    /// Finds the texts that the model cannot take, so that they do not hold up the others.
    async fn embed_each(&self, texts: &[String]) -> Result<Vec<Option<String>>, EmbedderError> {
        let mut vectors = Vec::with_capacity(texts.len());
        for text in texts {
            match self.embedder.embed(slice::from_ref(text)).await {
                Ok(embedded) => vectors.extend(embedded.into_iter().map(Some)),
                Err(error) if error.is_about_texts() => vectors.push(None),
                Err(error) => return Err(error),
            }
        }
        Ok(vectors)
    }
}

fn with_prompt<'a>(prompt: &str, texts: impl Iterator<Item = &'a String>) -> Vec<String> {
    texts.map(|text| format!("{prompt}{text}")).collect()
}

#[cfg(test)]
mod tests {
    use reqwest::StatusCode;

    use super::*;

    #[test]
    fn asks_less_often_the_longer_something_fails() {
        let error = RoundError::Hub(HubError::Refused(StatusCode::BAD_GATEWAY));
        let pauses: Vec<_> = [1, 2, 3, 7, 1000].map(|failures| error.pause(failures).as_secs()).into();
        assert_eq!(pauses, [1, 2, 4, 60, 60]);
        let refused = RoundError::Hub(HubError::TokenRefused(StatusCode::UNAUTHORIZED));
        assert_eq!(refused.pause(1), REFUSED_PAUSE);
    }
}
