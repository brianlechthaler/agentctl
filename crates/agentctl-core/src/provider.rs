use crate::error::{AgentCtlError, Result};
use crate::models::{Message, MessageRole, ProviderInstance, ProviderKind, ProviderTestResult};
use rig_core::client::{CompletionClient, EmbeddingsClient, ProviderClient};
use rig_core::completion::Prompt;
use rig_core::embeddings::EmbeddingModel;
use rig_core::providers::{anthropic, ollama, openai};
use std::time::Instant;

/// Resolved provider settings for completion calls.
#[derive(Debug, Clone)]
pub struct ResolvedProvider {
    pub kind: ProviderKind,
    pub model: String,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
}

impl ResolvedProvider {
    pub fn from_instance(
        instance: &ProviderInstance,
        model_override: Option<&str>,
    ) -> Result<Self> {
        if !instance.enabled {
            return Err(AgentCtlError::Validation(format!(
                "provider '{}' is disabled",
                instance.name
            )));
        }
        Ok(Self {
            kind: instance.kind,
            model: model_override
                .map(|s| s.to_string())
                .unwrap_or_else(|| instance.default_model.clone()),
            base_url: instance.base_url.clone(),
            api_key: instance.api_key.clone(),
        })
    }

    pub fn from_inline(kind: ProviderKind, model: &str) -> Self {
        Self {
            kind,
            model: model.to_string(),
            base_url: None,
            api_key: None,
        }
    }
}

/// Build OpenAI-compatible base URL for rig client.
pub fn openai_compatible_base_url(base_url: &str) -> String {
    let url = base_url.trim_end_matches('/');
    if url.ends_with("/v1") {
        url.to_string()
    } else {
        format!("{url}/v1")
    }
}

pub async fn complete(
    resolved: &ResolvedProvider,
    system_prompt: &str,
    user_message: &str,
    history: &[(String, String)],
) -> Result<String> {
    let prompt = build_prompt_with_history(user_message, history);
    match resolved.kind {
        ProviderKind::Openai => {
            let client =
                build_openai_client(resolved.base_url.as_deref(), resolved.api_key.as_deref())?;
            let agent = client
                .agent(&resolved.model)
                .preamble(system_prompt)
                .build();
            agent
                .prompt(&prompt)
                .await
                .map_err(|e| AgentCtlError::Provider(e.to_string()))
        }
        ProviderKind::OpenaiCompatible => {
            let base = resolved.base_url.as_deref().ok_or_else(|| {
                AgentCtlError::Validation("openai_compatible requires base_url".into())
            })?;
            let client = build_openai_client(
                Some(&openai_compatible_base_url(base)),
                resolved.api_key.as_deref(),
            )?;
            let agent = client
                .agent(&resolved.model)
                .preamble(system_prompt)
                .build();
            agent
                .prompt(&prompt)
                .await
                .map_err(|e| AgentCtlError::Provider(e.to_string()))
        }
        ProviderKind::Anthropic => {
            let client = build_anthropic_client(resolved.api_key.as_deref())?;
            let agent = client
                .agent(&resolved.model)
                .preamble(system_prompt)
                .build();
            agent
                .prompt(&prompt)
                .await
                .map_err(|e| AgentCtlError::Provider(e.to_string()))
        }
        ProviderKind::Ollama => {
            let client = build_ollama_client(resolved.base_url.as_deref())?;
            let agent = client
                .agent(&resolved.model)
                .preamble(system_prompt)
                .build();
            agent
                .prompt(&prompt)
                .await
                .map_err(|e| AgentCtlError::Provider(e.to_string()))
        }
    }
}

pub async fn embed(
    resolved: &ResolvedProvider,
    embedding_model: &str,
    texts: &[String],
) -> Result<Vec<Vec<f32>>> {
    match resolved.kind {
        ProviderKind::Openai | ProviderKind::OpenaiCompatible => {
            let base = resolved.base_url.as_deref();
            let client = build_openai_client(base, resolved.api_key.as_deref())?;
            let embedding_model = client.embedding_model(embedding_model);
            let mut results = Vec::with_capacity(texts.len());
            for text in texts {
                let emb = embedding_model
                    .embed_text(text)
                    .await
                    .map_err(|e| AgentCtlError::Provider(e.to_string()))?;
                results.push(emb.vec.iter().map(|v| *v as f32).collect());
            }
            Ok(results)
        }
        ProviderKind::Anthropic | ProviderKind::Ollama => Ok(texts
            .iter()
            .map(|t| simple_hash_embedding(t, 128))
            .collect()),
    }
}

pub async fn test_provider(instance: &ProviderInstance) -> ProviderTestResult {
    let start = Instant::now();
    let resolved = match ResolvedProvider::from_instance(instance, None) {
        Ok(r) => r,
        Err(e) => {
            return ProviderTestResult {
                success: false,
                message: e.to_string(),
                models: vec![],
                latency_ms: start.elapsed().as_millis() as u64,
            };
        }
    };

    // Try listing models via HTTP for OpenAI-compatible endpoints
    if matches!(
        resolved.kind,
        ProviderKind::Openai | ProviderKind::OpenaiCompatible
    ) {
        match list_openai_models(&resolved).await {
            Ok(models) => {
                return ProviderTestResult {
                    success: true,
                    message: format!("Connected; {} model(s) available", models.len()),
                    models,
                    latency_ms: start.elapsed().as_millis() as u64,
                };
            }
            Err(e) => {
                // Fall through to simple completion test
                tracing::debug!("model list failed: {e}");
            }
        }
    }

    match complete(
        &resolved,
        "You are a test assistant.",
        "Reply with exactly: ok",
        &[],
    )
    .await
    {
        Ok(response) => ProviderTestResult {
            success: true,
            message: format!(
                "Completion test succeeded: {}",
                response.chars().take(80).collect::<String>()
            ),
            models: vec![resolved.model.clone()],
            latency_ms: start.elapsed().as_millis() as u64,
        },
        Err(e) => ProviderTestResult {
            success: false,
            message: e.to_string(),
            models: vec![],
            latency_ms: start.elapsed().as_millis() as u64,
        },
    }
}

async fn list_openai_models(resolved: &ResolvedProvider) -> Result<Vec<String>> {
    let base = match resolved.kind {
        ProviderKind::Openai => resolved
            .base_url
            .clone()
            .unwrap_or_else(|| "https://api.openai.com/v1".into()),
        ProviderKind::OpenaiCompatible => resolved
            .base_url
            .as_ref()
            .map(|u| openai_compatible_base_url(u))
            .ok_or_else(|| AgentCtlError::Validation("base_url required".into()))?,
        _ => return Err(AgentCtlError::Validation("not openai compatible".into())),
    };
    let api_key = resolved
        .api_key
        .clone()
        .or_else(|| std::env::var("OPENAI_API_KEY").ok())
        .unwrap_or_else(|| "no-key".into());

    let client = reqwest::Client::new();
    let resp = client
        .get(format!("{}/models", base.trim_end_matches('/')))
        .header("Authorization", format!("Bearer {api_key}"))
        .send()
        .await
        .map_err(|e| AgentCtlError::Provider(e.to_string()))?;

    if !resp.status().is_success() {
        return Err(AgentCtlError::Provider(format!(
            "models endpoint returned {}",
            resp.status()
        )));
    }

    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| AgentCtlError::Provider(e.to_string()))?;
    let models = body
        .get("data")
        .and_then(|d| d.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|m| m.get("id").and_then(|id| id.as_str().map(String::from)))
                .collect()
        })
        .unwrap_or_default();
    Ok(models)
}

fn build_openai_client(base_url: Option<&str>, api_key: Option<&str>) -> Result<openai::Client> {
    let key = api_key
        .map(|s| s.to_string())
        .or_else(|| std::env::var("OPENAI_API_KEY").ok())
        .ok_or_else(|| AgentCtlError::Provider("OPENAI_API_KEY not set".into()))?;
    let mut builder = openai::Client::builder().api_key(&key);
    if let Some(base) = base_url {
        let url = openai_compatible_base_url(base);
        builder = builder.base_url(url);
    }
    builder
        .build()
        .map_err(|e| AgentCtlError::Provider(e.to_string()))
}

fn build_anthropic_client(api_key: Option<&str>) -> Result<anthropic::Client> {
    if let Some(key) = api_key {
        anthropic::Client::builder()
            .api_key(key)
            .build()
            .map_err(|e| AgentCtlError::Provider(e.to_string()))
    } else {
        anthropic::Client::from_env().map_err(|e| AgentCtlError::Provider(e.to_string()))
    }
}

fn build_ollama_client(base_url: Option<&str>) -> Result<ollama::Client> {
    if let Some(url) = base_url {
        // rig reads OLLAMA_HOST from env for local Ollama instances
        std::env::set_var("OLLAMA_HOST", url.trim_end_matches('/'));
    }
    ollama::Client::from_env().map_err(|e| AgentCtlError::Provider(e.to_string()))
}

fn build_prompt_with_history(user_message: &str, history: &[(String, String)]) -> String {
    if history.is_empty() {
        return user_message.to_string();
    }
    let mut prompt = String::from("Previous conversation:\n");
    for (role, content) in history {
        prompt.push_str(&format!("{role}: {content}\n"));
    }
    prompt.push_str(&format!("User: {user_message}"));
    prompt
}

/// Deterministic pseudo-embedding for offline / non-OpenAI providers.
pub fn simple_hash_embedding(text: &str, dims: usize) -> Vec<f32> {
    let dims = dims.max(64);
    let mut vec = vec![0.0f32; dims];
    for (i, word) in text.split_whitespace().enumerate() {
        let hash = word
            .bytes()
            .fold(0u64, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u64));
        let idx = (hash as usize + i) % dims;
        vec[idx] += 1.0;
    }
    let norm: f32 = vec.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        for v in &mut vec {
            *v /= norm;
        }
    }
    vec
}

pub fn messages_to_history(messages: &[Message]) -> Vec<(String, String)> {
    messages
        .iter()
        .filter(|m| m.role != MessageRole::System)
        .map(|m| {
            let role = match m.role {
                MessageRole::User => "User",
                MessageRole::Assistant => "Assistant",
                MessageRole::Tool => "Tool",
                MessageRole::System => "System",
            };
            (role.to_string(), m.content.clone())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openai_compatible_base_url_appends_v1() {
        assert_eq!(
            openai_compatible_base_url("http://localhost:8000"),
            "http://localhost:8000/v1"
        );
        assert_eq!(
            openai_compatible_base_url("http://localhost:8080/v1"),
            "http://localhost:8080/v1"
        );
    }

    #[test]
    fn hash_embedding_is_normalized() {
        let emb = simple_hash_embedding("test embedding normalization", 128);
        let norm: f32 = emb.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 0.001 || norm == 0.0);
    }

    #[test]
    fn resolved_from_disabled_provider_fails() {
        let instance = ProviderInstance {
            id: uuid::Uuid::new_v4(),
            name: "x".into(),
            kind: ProviderKind::Ollama,
            base_url: None,
            api_key: None,
            has_api_key: false,
            default_model: "llama3".into(),
            enabled: false,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        };
        assert!(ResolvedProvider::from_instance(&instance, None).is_err());
    }
}
