use crate::agent::{self, ChatStream};
use crate::chain;
use crate::error::Result;
use crate::extractor;
use crate::models::*;
use crate::provider::{self, ResolvedProvider};
use crate::rag;
use crate::store::Store;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use uuid::Uuid;

/// Default data directory: `~/.agentctl/data.db`
pub fn default_data_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".agentctl").join("data.db")
}

pub struct AgentCtlService {
    store: Arc<Store>,
}

impl AgentCtlService {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let store = Arc::new(Store::open(path)?);
        Ok(Self { store })
    }

    pub fn open_default() -> Result<Self> {
        Self::open(default_data_path())
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    fn resolve_for_agent(&self, agent: &AgentConfig) -> Result<ResolvedProvider> {
        if let Some(pid) = agent.provider_id {
            let instance = self.store.get_provider_with_key(pid)?;
            ResolvedProvider::from_instance(&instance, Some(&agent.model))
        } else {
            Ok(ResolvedProvider::from_inline(agent.provider, &agent.model))
        }
    }

    // --- Providers ---

    pub fn create_provider(&self, req: CreateProviderRequest) -> Result<ProviderInstance> {
        self.store.create_provider(req)
    }

    pub fn list_providers(&self) -> Result<Vec<ProviderInstance>> {
        self.store.list_providers()
    }

    pub fn get_provider(&self, id: Uuid) -> Result<ProviderInstance> {
        self.store.get_provider(id)
    }

    pub fn update_provider(
        &self,
        id: Uuid,
        req: UpdateProviderRequest,
    ) -> Result<ProviderInstance> {
        self.store.update_provider(id, req)
    }

    pub fn delete_provider(&self, id: Uuid) -> Result<()> {
        self.store.delete_provider(id)
    }

    pub async fn test_provider(&self, id: Uuid) -> Result<ProviderTestResult> {
        let instance = self.store.get_provider_with_key(id)?;
        Ok(provider::test_provider(&instance).await)
    }

    // --- Agents ---

    pub fn create_agent(&self, req: CreateAgentRequest) -> Result<AgentConfig> {
        if let Some(pid) = req.provider_id {
            self.store.get_provider(pid)?;
        }
        self.store.create_agent(req)
    }

    pub fn list_agents(&self) -> Result<Vec<AgentConfig>> {
        self.store.list_agents()
    }

    pub fn get_agent(&self, id: Uuid) -> Result<AgentConfig> {
        self.store.get_agent(id)
    }

    pub fn update_agent(&self, id: Uuid, req: UpdateAgentRequest) -> Result<AgentConfig> {
        if let Some(pid) = req.provider_id {
            self.store.get_provider(pid)?;
        }
        self.store.update_agent(id, req)
    }

    pub fn delete_agent(&self, id: Uuid) -> Result<()> {
        self.store.delete_agent(id)
    }

    pub async fn chat(&self, agent_id: Uuid, req: ChatRequest) -> Result<ChatResponse> {
        let agent = self.store.get_agent(agent_id)?;
        let resolved = self.resolve_for_agent(&agent)?;
        let message = agent::augment_with_tools(&self.store, &agent, &req.message)?;
        let mut req = req;
        req.message = message;
        agent::chat(&self.store, &agent, &resolved, req).await
    }

    pub async fn chat_stream(
        &self,
        agent_id: Uuid,
        req: ChatRequest,
    ) -> Result<(Uuid, ChatStream)> {
        let response = self.chat(agent_id, req.clone()).await?;
        let agent = self.store.get_agent(agent_id)?;
        let resolved = self.resolve_for_agent(&agent)?;
        let stream = agent::chat_stream(
            Arc::clone(&self.store),
            agent,
            resolved,
            req,
            response.message.content.clone(),
            response.conversation_id,
        );
        Ok((response.conversation_id, stream))
    }

    // --- Tools ---

    pub fn list_tools(&self) -> Result<Vec<ToolDefinition>> {
        self.store.list_tools()
    }

    pub fn create_tool(&self, req: CreateToolRequest) -> Result<ToolDefinition> {
        self.store.create_tool(req)
    }

    pub fn delete_tool(&self, id: Uuid) -> Result<()> {
        self.store.delete_tool(id)
    }

    pub fn run_tool(&self, id: Uuid, args: serde_json::Value) -> Result<String> {
        let tool = self.store.get_tool(id)?;
        crate::tools::execute_tool(&tool, &args)
    }

    // --- Chains ---

    pub fn create_chain(&self, req: CreateChainRequest) -> Result<ChainDefinition> {
        self.store.create_chain(req)
    }

    pub fn list_chains(&self) -> Result<Vec<ChainDefinition>> {
        self.store.list_chains()
    }

    pub fn get_chain(&self, id: Uuid) -> Result<ChainDefinition> {
        self.store.get_chain(id)
    }

    pub fn delete_chain(&self, id: Uuid) -> Result<()> {
        self.store.delete_chain(id)
    }

    pub async fn run_chain(&self, id: Uuid, req: RunChainRequest) -> Result<RunChainResponse> {
        let chain = self.store.get_chain(id)?;
        let default = ResolvedProvider::from_inline(ProviderKind::Openai, "gpt-4o");
        chain::run_chain(&self.store, &chain, req, &default).await
    }

    // --- Prompts ---

    pub fn create_prompt(&self, req: CreatePromptRequest) -> Result<PromptTemplate> {
        self.store.create_prompt(req)
    }

    pub fn list_prompts(&self) -> Result<Vec<PromptTemplate>> {
        self.store.list_prompts()
    }

    pub fn get_prompt(&self, id: Uuid) -> Result<PromptTemplate> {
        self.store.get_prompt(id)
    }

    pub fn delete_prompt(&self, id: Uuid) -> Result<()> {
        self.store.delete_prompt(id)
    }

    pub fn render_prompt(&self, id: Uuid, variables: serde_json::Value) -> Result<String> {
        let template = self.store.get_prompt(id)?;
        crate::prompt::render_template(&template.template, &variables)
    }

    // --- Conversations ---

    pub fn list_conversations(&self, agent_id: Option<Uuid>) -> Result<Vec<Conversation>> {
        self.store.list_conversations(agent_id)
    }

    pub fn get_conversation(&self, id: Uuid) -> Result<Conversation> {
        self.store.get_conversation(id)
    }

    pub fn delete_conversation(&self, id: Uuid) -> Result<()> {
        self.store.delete_conversation(id)
    }

    pub fn list_messages(&self, conversation_id: Uuid) -> Result<Vec<Message>> {
        self.store.list_messages(conversation_id)
    }

    // --- RAG ---

    pub fn create_collection(&self, req: CreateCollectionRequest) -> Result<DocumentCollection> {
        self.store.create_collection(req)
    }

    pub fn list_collections(&self) -> Result<Vec<DocumentCollection>> {
        self.store.list_collections()
    }

    pub fn get_collection(&self, id: Uuid) -> Result<DocumentCollection> {
        self.store.get_collection(id)
    }

    pub fn delete_collection(&self, id: Uuid) -> Result<()> {
        self.store.delete_collection(id)
    }

    pub fn add_document(&self, collection_id: Uuid, req: AddDocumentRequest) -> Result<Document> {
        self.store.add_document(collection_id, req, None)
    }

    pub fn list_documents(&self, collection_id: Uuid) -> Result<Vec<Document>> {
        self.store.list_documents(collection_id)
    }

    pub async fn index_collection(&self, collection_id: Uuid) -> Result<usize> {
        let coll = self.store.get_collection(collection_id)?;
        let resolved =
            ResolvedProvider::from_inline(coll.embedding_provider, "text-embedding-3-small");
        rag::index_collection(&self.store, collection_id, &resolved, &coll.embedding_model).await
    }

    pub async fn query_collection(
        &self,
        collection_id: Uuid,
        req: RagQueryRequest,
    ) -> Result<RagQueryResponse> {
        let coll = self.store.get_collection(collection_id)?;
        let resolved =
            ResolvedProvider::from_inline(coll.embedding_provider, &coll.embedding_model);
        rag::query_collection(
            &self.store,
            collection_id,
            req,
            &resolved,
            &coll.embedding_model,
        )
        .await
    }

    // --- Extract ---

    pub async fn extract(&self, req: ExtractRequest) -> Result<ExtractResponse> {
        let default = ResolvedProvider::from_inline(ProviderKind::Openai, "gpt-4o");
        extractor::extract(&self.store, req, &default).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_opens_in_temp_dir() {
        let dir = tempfile::tempdir().unwrap();
        let svc = AgentCtlService::open(dir.path().join("data.db")).unwrap();
        let tools = svc.list_tools().unwrap();
        assert!(!tools.is_empty());
    }

    #[test]
    fn provider_crud() {
        let dir = tempfile::tempdir().unwrap();
        let svc = AgentCtlService::open(dir.path().join("data.db")).unwrap();
        let p = svc
            .create_provider(CreateProviderRequest {
                name: "Local vLLM".into(),
                kind: ProviderKind::OpenaiCompatible,
                base_url: Some("http://localhost:8000/v1".into()),
                api_key: Some("test-key".into()),
                default_model: "llama3".into(),
                enabled: Some(true),
            })
            .unwrap();
        assert!(p.has_api_key);
        assert!(p.api_key.is_none()); // redacted
        let listed = svc.list_providers().unwrap();
        assert_eq!(listed.len(), 1);
        svc.delete_provider(p.id).unwrap();
    }

    #[test]
    fn agent_with_provider_id() {
        let dir = tempfile::tempdir().unwrap();
        let svc = AgentCtlService::open(dir.path().join("data.db")).unwrap();
        let p = svc
            .create_provider(CreateProviderRequest {
                name: "Ollama".into(),
                kind: ProviderKind::Ollama,
                base_url: Some("http://localhost:11434".into()),
                api_key: None,
                default_model: "llama3".into(),
                enabled: Some(true),
            })
            .unwrap();
        let agent = svc
            .create_agent(CreateAgentRequest {
                name: "bot".into(),
                description: None,
                provider_id: Some(p.id),
                provider: None,
                model: "llama3".into(),
                system_prompt: None,
                temperature: None,
                max_tokens: None,
                tool_ids: None,
                memory_enabled: None,
                rag_collection_id: None,
            })
            .unwrap();
        assert_eq!(agent.provider_id, Some(p.id));
    }
}
