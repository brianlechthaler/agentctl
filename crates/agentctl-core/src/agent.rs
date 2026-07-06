use crate::error::Result;
use crate::memory::format_history;
use crate::models::{AgentConfig, ChatRequest, ChatResponse, Message, MessageRole};
use crate::provider::{self, ResolvedProvider};
use crate::rag;
use crate::store::Store;
use crate::tools;
use chrono::Utc;
use futures::Stream;
use std::pin::Pin;
use std::task::{Context, Poll};
use uuid::Uuid;

pub struct ChatStream {
    chunks: Vec<String>,
    index: usize,
    conversation_id: Uuid,
    content: String,
    store: std::sync::Arc<Store>,
    done: bool,
}

impl Stream for ChatStream {
    type Item = Result<String>;

    fn poll_next(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if self.index < self.chunks.len() {
            let chunk = self.chunks[self.index].clone();
            self.index += 1;
            return Poll::Ready(Some(Ok(chunk)));
        }
        if !self.done {
            self.done = true;
            let msg = Message {
                id: Uuid::new_v4(),
                conversation_id: self.conversation_id,
                role: MessageRole::Assistant,
                content: self.content.clone(),
                created_at: Utc::now(),
            };
            let _ = self.store.add_message(&msg);
            return Poll::Ready(None);
        }
        Poll::Ready(None)
    }
}

pub async fn chat(
    store: &Store,
    agent: &AgentConfig,
    resolved: &ResolvedProvider,
    req: ChatRequest,
) -> Result<ChatResponse> {
    let conversation_id = match req.conversation_id {
        Some(id) => id,
        None => {
            let title: String = req.message.chars().take(50).collect();
            store.create_conversation(agent.id, title)?.id
        }
    };

    let user_msg = Message {
        id: Uuid::new_v4(),
        conversation_id,
        role: MessageRole::User,
        content: req.message.clone(),
        created_at: Utc::now(),
    };
    store.add_message(&user_msg)?;

    let mut system = agent.system_prompt.clone();
    if let Some(coll_id) = agent.rag_collection_id {
        let coll = store.get_collection(coll_id)?;
        let rag_resolved = resolved.clone();
        let results = rag::query_collection(
            store,
            coll_id,
            crate::models::RagQueryRequest {
                query: req.message.clone(),
                top_k: Some(3),
            },
            &rag_resolved,
            &coll.embedding_model,
        )
        .await?;
        if !results.results.is_empty() {
            system.push_str("\n\nRelevant context:\n");
            for r in &results.results {
                system.push_str(&format!("- {}\n", r.content));
            }
        }
    }

    let history = if agent.memory_enabled {
        let msgs = store.list_messages(conversation_id)?;
        format_history(&msgs, 20)
    } else {
        vec![]
    };

    let response_text = provider::complete(resolved, &system, &req.message, &history).await?;

    let assistant_msg = Message {
        id: Uuid::new_v4(),
        conversation_id,
        role: MessageRole::Assistant,
        content: response_text.clone(),
        created_at: Utc::now(),
    };
    store.add_message(&assistant_msg)?;

    Ok(ChatResponse {
        conversation_id,
        message: assistant_msg,
        usage: None,
    })
}

pub fn chat_stream(
    store: std::sync::Arc<Store>,
    _agent: AgentConfig,
    _resolved: ResolvedProvider,
    _req: ChatRequest,
    full_response: String,
    conversation_id: Uuid,
) -> ChatStream {
    // Simulate streaming by chunking words (rig streaming wired when API keys present)
    let words: Vec<String> = full_response
        .split_whitespace()
        .map(|w| format!("{w} "))
        .collect();
    ChatStream {
        chunks: words,
        index: 0,
        conversation_id,
        content: full_response,
        store,
        done: false,
    }
}

/// Run built-in tools referenced by agent config before LLM call (tool-augmented prompt).
pub fn augment_with_tools(store: &Store, agent: &AgentConfig, message: &str) -> Result<String> {
    if agent.tool_ids.is_empty() {
        return Ok(message.to_string());
    }
    let mut extra = String::new();
    for tool_id in &agent.tool_ids {
        let tool = store.get_tool(*tool_id)?;
        if let Some(ref builtin) = tool.builtin {
            if builtin == "calculator" {
                // Extract simple math from message
                for word in message.split_whitespace() {
                    if word.chars().any(|c| "+-*/".contains(c)) {
                        if let Ok(result) = tools::execute_builtin(
                            "calculator",
                            &serde_json::json!({"expression": word}),
                        ) {
                            extra.push_str(&format!("\n[calculator: {word} = {result}]"));
                        }
                    }
                }
            }
        }
    }
    Ok(format!("{message}{extra}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{CreateAgentRequest, ProviderKind};

    #[test]
    fn augment_with_tools_no_tools() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("t.db")).unwrap();
        let agent = store
            .create_agent(CreateAgentRequest {
                name: "a".into(),
                description: None,
                provider_id: None,
                provider: Some(ProviderKind::Openai),
                model: "gpt-4o".into(),
                system_prompt: None,
                temperature: None,
                max_tokens: None,
                tool_ids: None,
                memory_enabled: None,
                rag_collection_id: None,
            })
            .unwrap();
        let out = augment_with_tools(&store, &agent, "hello").unwrap();
        assert_eq!(out, "hello");
    }
}
