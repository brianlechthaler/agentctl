use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Supported LLM providers (mirrors rig provider integrations).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    #[default]
    Openai,
    Anthropic,
    Ollama,
    OpenaiCompatible,
}

impl ProviderKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Openai => "openai",
            Self::Anthropic => "anthropic",
            Self::Ollama => "ollama",
            Self::OpenaiCompatible => "openai_compatible",
        }
    }

    pub fn parse_kind(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "openai" => Some(Self::Openai),
            "anthropic" => Some(Self::Anthropic),
            "ollama" => Some(Self::Ollama),
            "openai_compatible" | "openai-compatible" => Some(Self::OpenaiCompatible),
            _ => None,
        }
    }
}

/// Persisted LLM provider / endpoint configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderInstance {
    pub id: Uuid,
    pub name: String,
    pub kind: ProviderKind,
    pub base_url: Option<String>,
    /// API key is never serialized in API responses (use `has_api_key`).
    #[serde(skip_serializing)]
    pub api_key: Option<String>,
    pub has_api_key: bool,
    pub default_model: String,
    pub enabled: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateProviderRequest {
    pub name: String,
    pub kind: ProviderKind,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub default_model: String,
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdateProviderRequest {
    pub name: Option<String>,
    pub kind: Option<ProviderKind>,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub clear_api_key: Option<bool>,
    pub default_model: Option<String>,
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderTestResult {
    pub success: bool,
    pub message: String,
    pub models: Vec<String>,
    pub latency_ms: u64,
}

impl ProviderInstance {
    /// Return a copy with api_key stripped (for API responses).
    pub fn redact(self) -> Self {
        Self {
            api_key: None,
            ..self
        }
    }
}

/// Agent configuration — LangChain-style agent definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentConfig {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    /// Configured provider instance (preferred).
    pub provider_id: Option<Uuid>,
    /// Inline provider when no provider_id is set.
    pub provider: ProviderKind,
    pub model: String,
    pub system_prompt: String,
    pub temperature: f32,
    pub max_tokens: Option<u64>,
    pub tool_ids: Vec<Uuid>,
    pub memory_enabled: bool,
    pub rag_collection_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl AgentConfig {
    pub fn new(name: impl Into<String>, provider: ProviderKind, model: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            description: String::new(),
            provider_id: None,
            provider,
            model: model.into(),
            system_prompt: "You are a helpful AI assistant.".into(),
            temperature: 0.7,
            max_tokens: None,
            tool_ids: vec![],
            memory_enabled: true,
            rag_collection_id: None,
            created_at: now,
            updated_at: now,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateAgentRequest {
    pub name: String,
    pub description: Option<String>,
    pub provider_id: Option<Uuid>,
    pub provider: Option<ProviderKind>,
    pub model: String,
    pub system_prompt: Option<String>,
    pub temperature: Option<f32>,
    pub max_tokens: Option<u64>,
    pub tool_ids: Option<Vec<Uuid>>,
    pub memory_enabled: Option<bool>,
    pub rag_collection_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdateAgentRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub provider_id: Option<Uuid>,
    pub provider: Option<ProviderKind>,
    pub model: Option<String>,
    pub system_prompt: Option<String>,
    pub temperature: Option<f32>,
    pub max_tokens: Option<u64>,
    pub tool_ids: Option<Vec<Uuid>>,
    pub memory_enabled: Option<bool>,
    pub rag_collection_id: Option<Uuid>,
}

/// Custom tool definition (stored; built-ins resolved at runtime).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    /// JSON Schema for tool parameters.
    pub parameters_schema: serde_json::Value,
    /// Built-in tool kind, if any (`calculator`, `web_search`, etc.).
    pub builtin: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateToolRequest {
    pub name: String,
    pub description: String,
    pub parameters_schema: Option<serde_json::Value>,
    pub builtin: Option<String>,
}

/// Chain step — sequential pipeline node (LangChain LCEL-style).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChainStep {
    Prompt {
        template_id: Uuid,
    },
    Agent {
        agent_id: Uuid,
    },
    Llm {
        provider: ProviderKind,
        model: String,
        prompt: String,
    },
    Transform {
        expression: String,
    },
    Retrieve {
        collection_id: Uuid,
        top_k: usize,
    },
}

/// Chain definition — composable workflow.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainDefinition {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub steps: Vec<ChainStep>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateChainRequest {
    pub name: String,
    pub description: Option<String>,
    pub steps: Vec<ChainStep>,
}

/// Prompt template with `{variable}` placeholders.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptTemplate {
    pub id: Uuid,
    pub name: String,
    pub template: String,
    pub variables: Vec<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatePromptRequest {
    pub name: String,
    pub template: String,
    pub variables: Option<Vec<String>>,
}

/// Conversation thread for an agent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conversation {
    pub id: Uuid,
    pub agent_id: Uuid,
    pub title: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub role: MessageRole,
    pub content: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MessageRole {
    System,
    User,
    Assistant,
    Tool,
}

/// Document collection for RAG.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentCollection {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub embedding_provider: ProviderKind,
    pub embedding_model: String,
    pub document_count: usize,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Document {
    pub id: Uuid,
    pub collection_id: Uuid,
    pub source: String,
    pub content: String,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateCollectionRequest {
    pub name: String,
    pub description: Option<String>,
    pub embedding_provider: Option<ProviderKind>,
    pub embedding_model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddDocumentRequest {
    pub source: String,
    pub content: String,
    pub metadata: Option<serde_json::Value>,
}

/// Chat / run request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    pub message: String,
    pub conversation_id: Option<Uuid>,
    pub stream: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatResponse {
    pub conversation_id: Uuid,
    pub message: Message,
    pub usage: Option<TokenUsage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenUsage {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_tokens: u64,
}

/// Structured extraction request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractRequest {
    pub agent_id: Option<Uuid>,
    pub provider_id: Option<Uuid>,
    pub provider: Option<ProviderKind>,
    pub model: Option<String>,
    pub text: String,
    pub schema: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractResponse {
    pub data: serde_json::Value,
}

/// Chain execution request/response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunChainRequest {
    pub input: String,
    pub variables: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunChainResponse {
    pub output: String,
    pub steps_executed: usize,
}

/// RAG query request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RagQueryRequest {
    pub query: String,
    pub top_k: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RagQueryResponse {
    pub results: Vec<RagResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RagResult {
    pub document_id: Uuid,
    pub source: String,
    pub content: String,
    pub score: f32,
}
