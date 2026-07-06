use crate::error::{AgentCtlError, Result};
use crate::models::{ExtractRequest, ExtractResponse};
use crate::provider::{self, ResolvedProvider};
use crate::store::Store;

pub async fn extract(
    store: &Store,
    req: ExtractRequest,
    default_resolved: &ResolvedProvider,
) -> Result<ExtractResponse> {
    let resolved = if let Some(agent_id) = req.agent_id {
        let agent = store.get_agent(agent_id)?;
        if let Some(pid) = agent.provider_id {
            let instance = store.get_provider_with_key(pid)?;
            ResolvedProvider::from_instance(&instance, req.model.as_deref().or(Some(&agent.model)))?
        } else {
            ResolvedProvider::from_inline(
                agent.provider,
                req.model.as_deref().unwrap_or(&agent.model),
            )
        }
    } else if let Some(pid) = req.provider_id {
        let instance = store.get_provider_with_key(pid)?;
        ResolvedProvider::from_instance(&instance, req.model.as_deref())?
    } else {
        let kind = req.provider.unwrap_or(default_resolved.kind);
        let model = req.model.unwrap_or_else(|| default_resolved.model.clone());
        ResolvedProvider::from_inline(kind, &model)
    };

    let schema_desc = serde_json::to_string_pretty(&req.schema)?;
    let prompt = format!(
        "Extract structured data from the text below as JSON matching this schema:\n{schema_desc}\n\nText:\n{}\n\nRespond with ONLY valid JSON, no markdown.",
        req.text
    );

    let response = provider::complete(
        &resolved,
        "You are a structured data extraction assistant. Output only valid JSON.",
        &prompt,
        &[],
    )
    .await?;

    let cleaned = response
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    let data: serde_json::Value = serde_json::from_str(cleaned).map_err(|e| {
        AgentCtlError::Validation(format!(
            "failed to parse extracted JSON: {e}; raw: {cleaned}"
        ))
    })?;

    Ok(ExtractResponse { data })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ProviderKind;

    #[test]
    fn extract_request_defaults() {
        let resolved = ResolvedProvider::from_inline(ProviderKind::Openai, "gpt-4o");
        assert_eq!(resolved.model, "gpt-4o");
    }
}
