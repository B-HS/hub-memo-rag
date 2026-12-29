use std::{fs, num::NonZero};

use url::Url;

use crate::{embedder::Prompts, secret::Secret};

const DEFAULT_DIMENSIONS: usize = 1024;
/// What most servers for embeddings take at once.
const DEFAULT_BATCH: usize = 32;
/// The hub stores no longer vectors.
const MAX_DIMENSIONS: usize = 1024;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{0} is not set")]
    Missing(&'static str),
    #[error("{name} is not usable: {reason}")]
    Invalid { name: &'static str, reason: String },
}

/// What this server was told in the environment.
#[derive(Clone, Debug)]
pub struct Config {
    pub hub_url: Url,
    pub hub_token: Secret,
    /// The server that runs the model. It is asked at `/v1/embeddings` below this address.
    pub embeddings_url: Url,
    pub embeddings_key: Option<Secret>,
    /// The name of the model that the hub knows. Vectors of different models cannot be compared, so both have to mean the same.
    pub model: String,
    /// What the server for embeddings calls the model, if that is something else.
    pub served_model: String,
    pub prompts: Prompts,
    pub dimensions: usize,
    /// How many texts the server for embeddings gets at once.
    pub batch: usize,
}

impl Config {
    /// Reads the settings by name. Empty ones count as missing.
    pub fn read(variable: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let variable = |name: &str| variable(name).filter(|value| !value.trim().is_empty());
        let required = |name: &'static str| variable(name).ok_or(ConfigError::Missing(name));
        let model = required("RAG_MODEL")?;
        Ok(Self {
            hub_url: address("HUB_URL", &required("HUB_URL")?, true)?,
            hub_token: secret(&variable, "HUB_TOKEN", "HUB_TOKEN_FILE")?.ok_or(ConfigError::Missing("HUB_TOKEN"))?,
            embeddings_url: address("EMBEDDINGS_URL", &required("EMBEDDINGS_URL")?, false)?,
            embeddings_key: secret(&variable, "EMBEDDINGS_KEY", "EMBEDDINGS_KEY_FILE")?,
            served_model: variable("EMBEDDINGS_MODEL").unwrap_or_else(|| model.clone()),
            model,
            // The spaces at the end of these belong to them.
            prompts: Prompts {
                question: variable("QUESTION_PREFIX").unwrap_or_default(),
                passage: variable("PASSAGE_PREFIX").unwrap_or_default(),
            },
            dimensions: number(&variable, "RAG_DIMENSIONS", DEFAULT_DIMENSIONS, MAX_DIMENSIONS)?,
            batch: number(&variable, "EMBEDDINGS_BATCH", DEFAULT_BATCH, DEFAULT_BATCH)?,
        })
    }
}

/// Reads a secret from the environment, or from a file that the environment names.
fn secret(variable: &impl Fn(&str) -> Option<String>, name: &'static str, file_name: &'static str) -> Result<Option<Secret>, ConfigError> {
    if let Some(value) = variable(name) {
        return Ok(Some(Secret::new(value.trim())));
    }
    let Some(path) = variable(file_name) else {
        return Ok(None);
    };
    match fs::read_to_string(path) {
        Ok(value) => Ok(Some(Secret::new(value.trim()))),
        Err(error) => Err(ConfigError::Invalid {
            name: file_name,
            reason: error.to_string(),
        }),
    }
}

/// The token and the memos must not travel in the open, except to this computer itself.
fn address(name: &'static str, value: &str, needs_encryption: bool) -> Result<Url, ConfigError> {
    let invalid = |reason: &str| ConfigError::Invalid {
        name,
        reason: reason.to_owned(),
    };
    let mut url = Url::parse(value.trim()).map_err(|error| invalid(&error.to_string()))?;
    let is_local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    match url.scheme() {
        "https" => {}
        "http" if is_local || !needs_encryption => {}
        _ => return Err(invalid("the address has to begin with https://")),
    }
    // Without the slash, joining a path would replace the last part of this one.
    if !url.path().ends_with('/') {
        let path = format!("{}/", url.path());
        url.set_path(&path);
    }
    Ok(url)
}

fn number(variable: &impl Fn(&str) -> Option<String>, name: &'static str, default: usize, max: usize) -> Result<usize, ConfigError> {
    let Some(value) = variable(name) else {
        return Ok(default);
    };
    value
        .trim()
        .parse::<NonZero<usize>>()
        .ok()
        .map(NonZero::get)
        .filter(|number| *number <= max)
        .ok_or_else(|| ConfigError::Invalid {
            name,
            reason: format!("a number from 1 to {max} is needed"),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMPLETE: [(&str, &str); 4] = [
        ("HUB_URL", "https://api.example.test"),
        ("HUB_TOKEN", "hub_secret"),
        ("EMBEDDINGS_URL", "http://localhost:8000"),
        ("RAG_MODEL", "nlpai-lab/KURE-v1"),
    ];

    fn read(changes: &[(&str, &str)]) -> Result<Config, ConfigError> {
        Config::read(|name| {
            let mut settings = changes.iter().chain(&COMPLETE);
            settings.find(|(known, _)| *known == name).map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn needs_only_a_few_settings() {
        let config = read(&[]).unwrap();
        assert_eq!(config.served_model, "nlpai-lab/KURE-v1");
        assert_eq!((config.dimensions, config.batch), (1024, 32));
        assert!(config.embeddings_key.is_none());
        assert_eq!(config.prompts, Prompts::default());
        for (name, _) in COMPLETE {
            assert!(
                matches!(read(&[(name, " ")]), Err(ConfigError::Missing(missing)) if missing == name),
                "{name}"
            );
        }
    }

    #[test]
    fn keeps_the_space_after_a_prefix() {
        assert_eq!(read(&[("QUESTION_PREFIX", "query: ")]).unwrap().prompts.question, "query: ");
    }

    #[test]
    fn sends_nothing_in_the_open() {
        assert!(read(&[("HUB_URL", "http://api.example.test")]).is_err());
        assert!(read(&[("HUB_URL", "http://127.0.0.1:9999")]).is_ok());
        assert!(
            read(&[("EMBEDDINGS_URL", "http://embeddings:80")]).is_ok(),
            "both may be containers of one computer"
        );
        assert!(read(&[("HUB_URL", "file:///etc/passwd")]).is_err());
    }

    #[test]
    fn refuses_numbers_that_cannot_work() {
        for value in ["0", "-1", "many", "1025"] {
            assert!(read(&[("RAG_DIMENSIONS", value)]).is_err(), "{value}");
        }
        assert!(read(&[("EMBEDDINGS_BATCH", "33")]).is_err());
    }

    #[test]
    fn does_not_show_secrets() {
        let config = read(&[("EMBEDDINGS_KEY", "another_secret")]).unwrap();
        assert!(!format!("{config:?}").contains("_secret"));
    }
}
