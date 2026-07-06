use crate::agent;
use crate::error::Result;
use crate::models::{ChainDefinition, ChainStep, RunChainRequest, RunChainResponse};
use crate::prompt::render_template;
use crate::provider::{self, ResolvedProvider};
use crate::rag;
use crate::store::Store;

pub async fn run_chain(
    store: &Store,
    chain: &ChainDefinition,
    req: RunChainRequest,
    default_resolved: &ResolvedProvider,
) -> Result<RunChainResponse> {
    let mut output = req.input.clone();
    let variables = req.variables.unwrap_or(serde_json::json!({}));
    let mut steps_executed = 0usize;

    for step in &chain.steps {
        output = match step {
            ChainStep::Prompt { template_id } => {
                let template = store.get_prompt(*template_id)?;
                let mut vars = variables.clone();
                if let Some(obj) = vars.as_object_mut() {
                    obj.insert("input".into(), serde_json::json!(output));
                }
                render_template(&template.template, &vars)?
            }
            ChainStep::Agent { agent_id } => {
                let agent_cfg = store.get_agent(*agent_id)?;
                let resolved = resolve_agent_provider(store, &agent_cfg, default_resolved)?;
                let resp = agent::chat(
                    store,
                    &agent_cfg,
                    &resolved,
                    crate::models::ChatRequest {
                        message: output,
                        conversation_id: None,
                        stream: false,
                    },
                )
                .await?;
                resp.message.content
            }
            ChainStep::Llm {
                provider,
                model,
                prompt,
            } => {
                let resolved = ResolvedProvider::from_inline(*provider, model);
                let rendered = render_template(prompt, &serde_json::json!({"input": output}))?;
                provider::complete(&resolved, "You are a helpful assistant.", &rendered, &[])
                    .await?
            }
            ChainStep::Transform { expression } => {
                if expression == "uppercase" {
                    output.to_uppercase()
                } else if expression == "lowercase" {
                    output.to_lowercase()
                } else if expression == "trim" {
                    output.trim().to_string()
                } else {
                    output
                }
            }
            ChainStep::Retrieve {
                collection_id,
                top_k,
            } => {
                let coll = store.get_collection(*collection_id)?;
                let results = rag::query_collection(
                    store,
                    *collection_id,
                    crate::models::RagQueryRequest {
                        query: output.clone(),
                        top_k: Some(*top_k),
                    },
                    default_resolved,
                    &coll.embedding_model,
                )
                .await?;
                results
                    .results
                    .iter()
                    .map(|r| r.content.clone())
                    .collect::<Vec<_>>()
                    .join("\n---\n")
            }
        };
        steps_executed += 1;
    }

    Ok(RunChainResponse {
        output,
        steps_executed,
    })
}

fn resolve_agent_provider(
    store: &Store,
    agent: &crate::models::AgentConfig,
    _fallback: &ResolvedProvider,
) -> Result<ResolvedProvider> {
    if let Some(pid) = agent.provider_id {
        let instance = store.get_provider_with_key(pid)?;
        ResolvedProvider::from_instance(&instance, Some(&agent.model))
    } else {
        Ok(ResolvedProvider::from_inline(agent.provider, &agent.model))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{CreateChainRequest, CreatePromptRequest, ProviderKind};

    #[tokio::test]
    async fn transform_step_uppercase() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("t.db")).unwrap();
        let chain = store
            .create_chain(CreateChainRequest {
                name: "t".into(),
                description: None,
                steps: vec![ChainStep::Transform {
                    expression: "uppercase".into(),
                }],
            })
            .unwrap();
        let resolved = ResolvedProvider::from_inline(ProviderKind::Openai, "gpt-4o");
        let out = run_chain(
            &store,
            &chain,
            RunChainRequest {
                input: "hello".into(),
                variables: None,
            },
            &resolved,
        )
        .await
        .unwrap();
        assert_eq!(out.output, "HELLO");
        assert_eq!(out.steps_executed, 1);
    }

    #[tokio::test]
    async fn prompt_step_renders() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("t.db")).unwrap();
        let prompt = store
            .create_prompt(CreatePromptRequest {
                name: "greet".into(),
                template: "Say hello to {name}".into(),
                variables: None,
            })
            .unwrap();
        let chain = store
            .create_chain(CreateChainRequest {
                name: "p".into(),
                description: None,
                steps: vec![ChainStep::Prompt {
                    template_id: prompt.id,
                }],
            })
            .unwrap();
        let resolved = ResolvedProvider::from_inline(ProviderKind::Openai, "gpt-4o");
        let out = run_chain(
            &store,
            &chain,
            RunChainRequest {
                input: "x".into(),
                variables: Some(serde_json::json!({"name": "World"})),
            },
            &resolved,
        )
        .await
        .unwrap();
        assert_eq!(out.output, "Say hello to World");
    }
}
