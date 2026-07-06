use crate::error::{AgentCtlError, Result};
use crate::models::*;
use chrono::Utc;
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use uuid::Uuid;

/// SQLite-backed persistence for all agentctl resources.
pub struct Store {
    conn: Mutex<Connection>,
    path: PathBuf,
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(&path)?;
        let store = Self {
            conn: Mutex::new(conn),
            path,
        };
        store.migrate()?;
        store.seed_builtin_tools()?;
        Ok(store)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn migrate(&self) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS agents (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                provider TEXT NOT NULL,
                model TEXT NOT NULL,
                system_prompt TEXT NOT NULL,
                temperature REAL NOT NULL DEFAULT 0.7,
                max_tokens INTEGER,
                tool_ids TEXT NOT NULL DEFAULT '[]',
                memory_enabled INTEGER NOT NULL DEFAULT 1,
                rag_collection_id TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS tools (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL UNIQUE,
                description TEXT NOT NULL,
                parameters_schema TEXT NOT NULL DEFAULT '{}',
                builtin TEXT,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS chains (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                steps TEXT NOT NULL DEFAULT '[]',
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS prompts (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                template TEXT NOT NULL,
                variables TEXT NOT NULL DEFAULT '[]',
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS conversations (
                id TEXT PRIMARY KEY,
                agent_id TEXT NOT NULL,
                title TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS messages (
                id TEXT PRIMARY KEY,
                conversation_id TEXT NOT NULL,
                role TEXT NOT NULL,
                content TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS collections (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                embedding_provider TEXT NOT NULL,
                embedding_model TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS documents (
                id TEXT PRIMARY KEY,
                collection_id TEXT NOT NULL,
                source TEXT NOT NULL,
                content TEXT NOT NULL,
                metadata TEXT NOT NULL DEFAULT '{}',
                embedding BLOB,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS providers (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                kind TEXT NOT NULL,
                base_url TEXT,
                api_key_enc TEXT,
                default_model TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            ",
        )?;
        // Migrations for existing databases
        let _ = conn.execute("ALTER TABLE agents ADD COLUMN provider_id TEXT", []);
        Ok(())
    }

    fn seed_builtin_tools(&self) -> Result<()> {
        let builtins = [
            (
                "calculator",
                "Evaluate mathematical expressions",
                r#"{"type":"object","properties":{"expression":{"type":"string"}},"required":["expression"]}"#,
            ),
            (
                "datetime",
                "Get current date and time in a timezone",
                r#"{"type":"object","properties":{"timezone":{"type":"string"}}}"#,
            ),
            (
                "echo",
                "Echo back the input text",
                r#"{"type":"object","properties":{"text":{"type":"string"}},"required":["text"]}"#,
            ),
        ];
        for (name, desc, schema) in builtins {
            let conn = self
                .conn
                .lock()
                .map_err(|e| AgentCtlError::Other(e.to_string()))?;
            let exists: bool = conn.query_row(
                "SELECT COUNT(*) > 0 FROM tools WHERE name = ?1",
                params![name],
                |row| row.get(0),
            )?;
            if !exists {
                let tool = ToolDefinition {
                    id: Uuid::new_v4(),
                    name: name.into(),
                    description: desc.into(),
                    parameters_schema: serde_json::from_str(schema)?,
                    builtin: Some(name.into()),
                    created_at: Utc::now(),
                };
                self.insert_tool_inner(&conn, &tool)?;
            }
        }
        Ok(())
    }

    // --- Agents ---

    pub fn create_agent(&self, req: CreateAgentRequest) -> Result<AgentConfig> {
        let now = Utc::now();
        let provider = req.provider.unwrap_or_default();
        if req.provider_id.is_none() && req.provider.is_none() {
            return Err(AgentCtlError::Validation(
                "either provider_id or provider must be set".into(),
            ));
        }
        let agent = AgentConfig {
            id: Uuid::new_v4(),
            name: req.name,
            description: req.description.unwrap_or_default(),
            provider_id: req.provider_id,
            provider,
            model: req.model,
            system_prompt: req
                .system_prompt
                .unwrap_or_else(|| "You are a helpful AI assistant.".into()),
            temperature: req.temperature.unwrap_or(0.7),
            max_tokens: req.max_tokens,
            tool_ids: req.tool_ids.unwrap_or_default(),
            memory_enabled: req.memory_enabled.unwrap_or(true),
            rag_collection_id: req.rag_collection_id,
            created_at: now,
            updated_at: now,
        };
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        self.insert_agent_inner(&conn, &agent)?;
        Ok(agent)
    }

    fn insert_agent_inner(&self, conn: &Connection, agent: &AgentConfig) -> Result<()> {
        conn.execute(
            "INSERT INTO agents (id, name, description, provider_id, provider, model, system_prompt, temperature, max_tokens, tool_ids, memory_enabled, rag_collection_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                agent.id.to_string(),
                agent.name,
                agent.description,
                agent.provider_id.map(|id| id.to_string()),
                agent.provider.as_str(),
                agent.model,
                agent.system_prompt,
                agent.temperature,
                agent.max_tokens,
                serde_json::to_string(&agent.tool_ids)?,
                agent.memory_enabled as i32,
                agent.rag_collection_id.map(|id| id.to_string()),
                agent.created_at.to_rfc3339(),
                agent.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn list_agents(&self) -> Result<Vec<AgentConfig>> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        let mut stmt = conn.prepare("SELECT id, name, description, provider_id, provider, model, system_prompt, temperature, max_tokens, tool_ids, memory_enabled, rag_collection_id, created_at, updated_at FROM agents ORDER BY created_at DESC")?;
        let agents = stmt
            .query_map([], |row| self.row_to_agent(row))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(agents)
    }

    pub fn get_agent(&self, id: Uuid) -> Result<AgentConfig> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        let mut stmt = conn.prepare("SELECT id, name, description, provider_id, provider, model, system_prompt, temperature, max_tokens, tool_ids, memory_enabled, rag_collection_id, created_at, updated_at FROM agents WHERE id = ?1")?;
        stmt.query_row(params![id.to_string()], |row| self.row_to_agent(row))
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => {
                    AgentCtlError::NotFound(format!("agent {id}"))
                }
                other => AgentCtlError::Database(other),
            })
    }

    pub fn update_agent(&self, id: Uuid, req: UpdateAgentRequest) -> Result<AgentConfig> {
        let mut agent = self.get_agent(id)?;
        if let Some(name) = req.name {
            agent.name = name;
        }
        if let Some(desc) = req.description {
            agent.description = desc;
        }
        if let Some(pid) = req.provider_id {
            agent.provider_id = Some(pid);
        }
        if let Some(provider) = req.provider {
            agent.provider = provider;
        }
        if let Some(model) = req.model {
            agent.model = model;
        }
        if let Some(prompt) = req.system_prompt {
            agent.system_prompt = prompt;
        }
        if let Some(temp) = req.temperature {
            agent.temperature = temp;
        }
        if let Some(max) = req.max_tokens {
            agent.max_tokens = Some(max);
        }
        if let Some(tools) = req.tool_ids {
            agent.tool_ids = tools;
        }
        if let Some(mem) = req.memory_enabled {
            agent.memory_enabled = mem;
        }
        if let Some(rag) = req.rag_collection_id {
            agent.rag_collection_id = Some(rag);
        }
        agent.updated_at = Utc::now();
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.execute(
            "UPDATE agents SET name=?2, description=?3, provider_id=?4, provider=?5, model=?6, system_prompt=?7, temperature=?8, max_tokens=?9, tool_ids=?10, memory_enabled=?11, rag_collection_id=?12, updated_at=?13 WHERE id=?1",
            params![
                id.to_string(),
                agent.name,
                agent.description,
                agent.provider_id.map(|i| i.to_string()),
                agent.provider.as_str(),
                agent.model,
                agent.system_prompt,
                agent.temperature,
                agent.max_tokens,
                serde_json::to_string(&agent.tool_ids)?,
                agent.memory_enabled as i32,
                agent.rag_collection_id.map(|i| i.to_string()),
                agent.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(agent)
    }

    pub fn delete_agent(&self, id: Uuid) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        let n = conn.execute("DELETE FROM agents WHERE id = ?1", params![id.to_string()])?;
        if n == 0 {
            return Err(AgentCtlError::NotFound(format!("agent {id}")));
        }
        Ok(())
    }

    fn row_to_agent(&self, row: &rusqlite::Row<'_>) -> rusqlite::Result<AgentConfig> {
        let provider_str: String = row.get(4)?;
        Ok(AgentConfig {
            id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
            name: row.get(1)?,
            description: row.get(2)?,
            provider_id: row
                .get::<_, Option<String>>(3)?
                .and_then(|s| Uuid::parse_str(&s).ok()),
            provider: ProviderKind::parse_kind(&provider_str).unwrap_or_default(),
            model: row.get(5)?,
            system_prompt: row.get(6)?,
            temperature: row.get(7)?,
            max_tokens: row.get(8)?,
            tool_ids: serde_json::from_str(&row.get::<_, String>(9)?).unwrap_or_default(),
            memory_enabled: row.get::<_, i32>(10)? != 0,
            rag_collection_id: row
                .get::<_, Option<String>>(11)?
                .and_then(|s| Uuid::parse_str(&s).ok()),
            created_at: row
                .get::<_, String>(12)?
                .parse()
                .unwrap_or_else(|_| Utc::now()),
            updated_at: row
                .get::<_, String>(13)?
                .parse()
                .unwrap_or_else(|_| Utc::now()),
        })
    }

    // --- Providers ---

    pub fn create_provider(&self, req: CreateProviderRequest) -> Result<ProviderInstance> {
        let now = Utc::now();
        let id = Uuid::new_v4();
        let api_key_enc = req
            .api_key
            .as_ref()
            .map(|k| crate::secrets::encode_secret(k));
        let provider = ProviderInstance {
            id,
            name: req.name,
            kind: req.kind,
            base_url: req.base_url,
            api_key: req.api_key,
            has_api_key: api_key_enc.is_some(),
            default_model: req.default_model,
            enabled: req.enabled.unwrap_or(true),
            created_at: now,
            updated_at: now,
        };
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.execute(
            "INSERT INTO providers (id, name, kind, base_url, api_key_enc, default_model, enabled, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                provider.id.to_string(),
                provider.name,
                provider.kind.as_str(),
                provider.base_url,
                api_key_enc,
                provider.default_model,
                provider.enabled as i32,
                provider.created_at.to_rfc3339(),
                provider.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(provider.redact())
    }

    pub fn list_providers(&self) -> Result<Vec<ProviderInstance>> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT id, name, kind, base_url, api_key_enc, default_model, enabled, created_at, updated_at FROM providers ORDER BY name",
        )?;
        let providers = stmt
            .query_map([], |row| self.row_to_provider(row, false))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(providers)
    }

    pub fn get_provider(&self, id: Uuid) -> Result<ProviderInstance> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.query_row(
            "SELECT id, name, kind, base_url, api_key_enc, default_model, enabled, created_at, updated_at FROM providers WHERE id = ?1",
            params![id.to_string()],
            |row| self.row_to_provider(row, false),
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                AgentCtlError::NotFound(format!("provider {id}"))
            }
            other => AgentCtlError::Database(other),
        })
    }

    pub fn get_provider_with_key(&self, id: Uuid) -> Result<ProviderInstance> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.query_row(
            "SELECT id, name, kind, base_url, api_key_enc, default_model, enabled, created_at, updated_at FROM providers WHERE id = ?1",
            params![id.to_string()],
            |row| self.row_to_provider(row, true),
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                AgentCtlError::NotFound(format!("provider {id}"))
            }
            other => AgentCtlError::Database(other),
        })
    }

    pub fn update_provider(
        &self,
        id: Uuid,
        req: UpdateProviderRequest,
    ) -> Result<ProviderInstance> {
        let mut provider = self.get_provider_with_key(id)?;
        if let Some(name) = req.name {
            provider.name = name;
        }
        if let Some(kind) = req.kind {
            provider.kind = kind;
        }
        if let Some(url) = req.base_url {
            provider.base_url = Some(url);
        }
        if req.clear_api_key == Some(true) {
            provider.api_key = None;
            provider.has_api_key = false;
        }
        if let Some(key) = req.api_key {
            provider.api_key = Some(key);
            provider.has_api_key = true;
        }
        if let Some(model) = req.default_model {
            provider.default_model = model;
        }
        if let Some(enabled) = req.enabled {
            provider.enabled = enabled;
        }
        provider.updated_at = Utc::now();
        let api_key_enc = provider
            .api_key
            .as_ref()
            .map(|k| crate::secrets::encode_secret(k));
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.execute(
            "UPDATE providers SET name=?2, kind=?3, base_url=?4, api_key_enc=?5, default_model=?6, enabled=?7, updated_at=?8 WHERE id=?1",
            params![
                id.to_string(),
                provider.name,
                provider.kind.as_str(),
                provider.base_url,
                api_key_enc,
                provider.default_model,
                provider.enabled as i32,
                provider.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(provider.redact())
    }

    pub fn delete_provider(&self, id: Uuid) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        let n = conn.execute(
            "DELETE FROM providers WHERE id = ?1",
            params![id.to_string()],
        )?;
        if n == 0 {
            return Err(AgentCtlError::NotFound(format!("provider {id}")));
        }
        Ok(())
    }

    fn row_to_provider(
        &self,
        row: &rusqlite::Row<'_>,
        include_key: bool,
    ) -> rusqlite::Result<ProviderInstance> {
        let kind_str: String = row.get(2)?;
        let api_key_enc: Option<String> = row.get(4)?;
        let api_key = if include_key {
            api_key_enc
                .as_ref()
                .and_then(|e| crate::secrets::decode_secret(e).ok())
        } else {
            None
        };
        Ok(ProviderInstance {
            id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
            name: row.get(1)?,
            kind: ProviderKind::parse_kind(&kind_str).unwrap_or_default(),
            base_url: row.get(3)?,
            api_key,
            has_api_key: api_key_enc.is_some(),
            default_model: row.get(5)?,
            enabled: row.get::<_, i32>(6)? != 0,
            created_at: row
                .get::<_, String>(7)?
                .parse()
                .unwrap_or_else(|_| Utc::now()),
            updated_at: row
                .get::<_, String>(8)?
                .parse()
                .unwrap_or_else(|_| Utc::now()),
        })
    }

    // --- Tools ---

    pub fn create_tool(&self, req: CreateToolRequest) -> Result<ToolDefinition> {
        let tool = ToolDefinition {
            id: Uuid::new_v4(),
            name: req.name,
            description: req.description,
            parameters_schema: req
                .parameters_schema
                .unwrap_or_else(|| serde_json::json!({"type": "object", "properties": {}})),
            builtin: req.builtin,
            created_at: Utc::now(),
        };
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        self.insert_tool_inner(&conn, &tool)?;
        Ok(tool)
    }

    fn insert_tool_inner(&self, conn: &Connection, tool: &ToolDefinition) -> Result<()> {
        conn.execute(
            "INSERT INTO tools (id, name, description, parameters_schema, builtin, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                tool.id.to_string(),
                tool.name,
                tool.description,
                serde_json::to_string(&tool.parameters_schema)?,
                tool.builtin,
                tool.created_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn list_tools(&self) -> Result<Vec<ToolDefinition>> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        let mut stmt = conn.prepare("SELECT id, name, description, parameters_schema, builtin, created_at FROM tools ORDER BY name")?;
        let tools = stmt
            .query_map([], |row| {
                Ok(ToolDefinition {
                    id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
                    name: row.get(1)?,
                    description: row.get(2)?,
                    parameters_schema: serde_json::from_str(&row.get::<_, String>(3)?)
                        .unwrap_or(serde_json::json!({})),
                    builtin: row.get(4)?,
                    created_at: row
                        .get::<_, String>(5)?
                        .parse()
                        .unwrap_or_else(|_| Utc::now()),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(tools)
    }

    pub fn get_tool(&self, id: Uuid) -> Result<ToolDefinition> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.query_row(
            "SELECT id, name, description, parameters_schema, builtin, created_at FROM tools WHERE id = ?1",
            params![id.to_string()],
            |row| {
                Ok(ToolDefinition {
                    id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
                    name: row.get(1)?,
                    description: row.get(2)?,
                    parameters_schema: serde_json::from_str(&row.get::<_, String>(3)?)
                        .unwrap_or(serde_json::json!({})),
                    builtin: row.get(4)?,
                    created_at: row
                        .get::<_, String>(5)?
                        .parse()
                        .unwrap_or_else(|_| Utc::now()),
                })
            },
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => AgentCtlError::NotFound(format!("tool {id}")),
            other => AgentCtlError::Database(other),
        })
    }

    pub fn delete_tool(&self, id: Uuid) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        let n = conn.execute("DELETE FROM tools WHERE id = ?1", params![id.to_string()])?;
        if n == 0 {
            return Err(AgentCtlError::NotFound(format!("tool {id}")));
        }
        Ok(())
    }

    // --- Chains ---

    pub fn create_chain(&self, req: CreateChainRequest) -> Result<ChainDefinition> {
        let now = Utc::now();
        let chain = ChainDefinition {
            id: Uuid::new_v4(),
            name: req.name,
            description: req.description.unwrap_or_default(),
            steps: req.steps,
            created_at: now,
            updated_at: now,
        };
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.execute(
            "INSERT INTO chains (id, name, description, steps, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                chain.id.to_string(),
                chain.name,
                chain.description,
                serde_json::to_string(&chain.steps)?,
                chain.created_at.to_rfc3339(),
                chain.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(chain)
    }

    pub fn list_chains(&self) -> Result<Vec<ChainDefinition>> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        let mut stmt = conn.prepare("SELECT id, name, description, steps, created_at, updated_at FROM chains ORDER BY created_at DESC")?;
        let chains = stmt
            .query_map([], |row| {
                Ok(ChainDefinition {
                    id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
                    name: row.get(1)?,
                    description: row.get(2)?,
                    steps: serde_json::from_str(&row.get::<_, String>(3)?).unwrap_or_default(),
                    created_at: row
                        .get::<_, String>(4)?
                        .parse()
                        .unwrap_or_else(|_| Utc::now()),
                    updated_at: row
                        .get::<_, String>(5)?
                        .parse()
                        .unwrap_or_else(|_| Utc::now()),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(chains)
    }

    pub fn get_chain(&self, id: Uuid) -> Result<ChainDefinition> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.query_row(
            "SELECT id, name, description, steps, created_at, updated_at FROM chains WHERE id = ?1",
            params![id.to_string()],
            |row| {
                Ok(ChainDefinition {
                    id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
                    name: row.get(1)?,
                    description: row.get(2)?,
                    steps: serde_json::from_str(&row.get::<_, String>(3)?).unwrap_or_default(),
                    created_at: row
                        .get::<_, String>(4)?
                        .parse()
                        .unwrap_or_else(|_| Utc::now()),
                    updated_at: row
                        .get::<_, String>(5)?
                        .parse()
                        .unwrap_or_else(|_| Utc::now()),
                })
            },
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => AgentCtlError::NotFound(format!("chain {id}")),
            other => AgentCtlError::Database(other),
        })
    }

    pub fn delete_chain(&self, id: Uuid) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        let n = conn.execute("DELETE FROM chains WHERE id = ?1", params![id.to_string()])?;
        if n == 0 {
            return Err(AgentCtlError::NotFound(format!("chain {id}")));
        }
        Ok(())
    }

    // --- Prompts ---

    pub fn create_prompt(&self, req: CreatePromptRequest) -> Result<PromptTemplate> {
        let prompt = PromptTemplate {
            id: Uuid::new_v4(),
            name: req.name,
            template: req.template.clone(),
            variables: req
                .variables
                .unwrap_or_else(|| extract_variables(&req.template)),
            created_at: Utc::now(),
        };
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.execute(
            "INSERT INTO prompts (id, name, template, variables, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                prompt.id.to_string(),
                prompt.name,
                prompt.template,
                serde_json::to_string(&prompt.variables)?,
                prompt.created_at.to_rfc3339(),
            ],
        )?;
        Ok(prompt)
    }

    pub fn list_prompts(&self) -> Result<Vec<PromptTemplate>> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT id, name, template, variables, created_at FROM prompts ORDER BY name",
        )?;
        let prompts = stmt
            .query_map([], |row| {
                Ok(PromptTemplate {
                    id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
                    name: row.get(1)?,
                    template: row.get(2)?,
                    variables: serde_json::from_str(&row.get::<_, String>(3)?).unwrap_or_default(),
                    created_at: row
                        .get::<_, String>(4)?
                        .parse()
                        .unwrap_or_else(|_| Utc::now()),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(prompts)
    }

    pub fn get_prompt(&self, id: Uuid) -> Result<PromptTemplate> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.query_row(
            "SELECT id, name, template, variables, created_at FROM prompts WHERE id = ?1",
            params![id.to_string()],
            |row| {
                Ok(PromptTemplate {
                    id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
                    name: row.get(1)?,
                    template: row.get(2)?,
                    variables: serde_json::from_str(&row.get::<_, String>(3)?).unwrap_or_default(),
                    created_at: row
                        .get::<_, String>(4)?
                        .parse()
                        .unwrap_or_else(|_| Utc::now()),
                })
            },
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => AgentCtlError::NotFound(format!("prompt {id}")),
            other => AgentCtlError::Database(other),
        })
    }

    pub fn delete_prompt(&self, id: Uuid) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        let n = conn.execute("DELETE FROM prompts WHERE id = ?1", params![id.to_string()])?;
        if n == 0 {
            return Err(AgentCtlError::NotFound(format!("prompt {id}")));
        }
        Ok(())
    }

    // --- Conversations ---

    pub fn create_conversation(
        &self,
        agent_id: Uuid,
        title: impl Into<String>,
    ) -> Result<Conversation> {
        let now = Utc::now();
        let conv = Conversation {
            id: Uuid::new_v4(),
            agent_id,
            title: title.into(),
            created_at: now,
            updated_at: now,
        };
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.execute(
            "INSERT INTO conversations (id, agent_id, title, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                conv.id.to_string(),
                conv.agent_id.to_string(),
                conv.title,
                conv.created_at.to_rfc3339(),
                conv.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(conv)
    }

    pub fn list_conversations(&self, agent_id: Option<Uuid>) -> Result<Vec<Conversation>> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        let (sql, param): (&str, Option<String>) = match agent_id {
            Some(id) => (
                "SELECT id, agent_id, title, created_at, updated_at FROM conversations WHERE agent_id = ?1 ORDER BY updated_at DESC",
                Some(id.to_string()),
            ),
            None => (
                "SELECT id, agent_id, title, created_at, updated_at FROM conversations ORDER BY updated_at DESC",
                None,
            ),
        };
        let mut stmt = conn.prepare(sql)?;
        let map_row = |row: &rusqlite::Row<'_>| {
            Ok(Conversation {
                id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
                agent_id: Uuid::parse_str(&row.get::<_, String>(1)?).unwrap_or_default(),
                title: row.get(2)?,
                created_at: row
                    .get::<_, String>(3)?
                    .parse()
                    .unwrap_or_else(|_| Utc::now()),
                updated_at: row
                    .get::<_, String>(4)?
                    .parse()
                    .unwrap_or_else(|_| Utc::now()),
            })
        };
        let convs = if let Some(p) = param {
            stmt.query_map(params![p], map_row)?
                .collect::<std::result::Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], map_row)?
                .collect::<std::result::Result<Vec<_>, _>>()?
        };
        Ok(convs)
    }

    pub fn get_conversation(&self, id: Uuid) -> Result<Conversation> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.query_row(
            "SELECT id, agent_id, title, created_at, updated_at FROM conversations WHERE id = ?1",
            params![id.to_string()],
            |row| {
                Ok(Conversation {
                    id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
                    agent_id: Uuid::parse_str(&row.get::<_, String>(1)?).unwrap_or_default(),
                    title: row.get(2)?,
                    created_at: row
                        .get::<_, String>(3)?
                        .parse()
                        .unwrap_or_else(|_| Utc::now()),
                    updated_at: row
                        .get::<_, String>(4)?
                        .parse()
                        .unwrap_or_else(|_| Utc::now()),
                })
            },
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                AgentCtlError::NotFound(format!("conversation {id}"))
            }
            other => AgentCtlError::Database(other),
        })
    }

    pub fn delete_conversation(&self, id: Uuid) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.execute(
            "DELETE FROM messages WHERE conversation_id = ?1",
            params![id.to_string()],
        )?;
        let n = conn.execute(
            "DELETE FROM conversations WHERE id = ?1",
            params![id.to_string()],
        )?;
        if n == 0 {
            return Err(AgentCtlError::NotFound(format!("conversation {id}")));
        }
        Ok(())
    }

    pub fn add_message(&self, msg: &Message) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.execute(
            "INSERT INTO messages (id, conversation_id, role, content, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                msg.id.to_string(),
                msg.conversation_id.to_string(),
                role_to_str(msg.role),
                msg.content,
                msg.created_at.to_rfc3339(),
            ],
        )?;
        conn.execute(
            "UPDATE conversations SET updated_at = ?2 WHERE id = ?1",
            params![msg.conversation_id.to_string(), Utc::now().to_rfc3339()],
        )?;
        Ok(())
    }

    pub fn list_messages(&self, conversation_id: Uuid) -> Result<Vec<Message>> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT id, conversation_id, role, content, created_at FROM messages WHERE conversation_id = ?1 ORDER BY created_at ASC",
        )?;
        let msgs = stmt
            .query_map(params![conversation_id.to_string()], |row| {
                Ok(Message {
                    id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
                    conversation_id: Uuid::parse_str(&row.get::<_, String>(1)?).unwrap_or_default(),
                    role: str_to_role(&row.get::<_, String>(2)?),
                    content: row.get(3)?,
                    created_at: row
                        .get::<_, String>(4)?
                        .parse()
                        .unwrap_or_else(|_| Utc::now()),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(msgs)
    }

    // --- RAG Collections ---

    pub fn create_collection(&self, req: CreateCollectionRequest) -> Result<DocumentCollection> {
        let coll = DocumentCollection {
            id: Uuid::new_v4(),
            name: req.name,
            description: req.description.unwrap_or_default(),
            embedding_provider: req.embedding_provider.unwrap_or_default(),
            embedding_model: req
                .embedding_model
                .unwrap_or_else(|| "text-embedding-3-small".into()),
            document_count: 0,
            created_at: Utc::now(),
        };
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.execute(
            "INSERT INTO collections (id, name, description, embedding_provider, embedding_model, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                coll.id.to_string(),
                coll.name,
                coll.description,
                coll.embedding_provider.as_str(),
                coll.embedding_model,
                coll.created_at.to_rfc3339(),
            ],
        )?;
        Ok(coll)
    }

    pub fn list_collections(&self) -> Result<Vec<DocumentCollection>> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT c.id, c.name, c.description, c.embedding_provider, c.embedding_model, c.created_at,
                    (SELECT COUNT(*) FROM documents d WHERE d.collection_id = c.id) as doc_count
             FROM collections c ORDER BY c.created_at DESC",
        )?;
        let colls = stmt
            .query_map([], |row| {
                Ok(DocumentCollection {
                    id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
                    name: row.get(1)?,
                    description: row.get(2)?,
                    embedding_provider: ProviderKind::parse_kind(&row.get::<_, String>(3)?)
                        .unwrap_or_default(),
                    embedding_model: row.get(4)?,
                    document_count: row.get(5)?,
                    created_at: row
                        .get::<_, String>(6)?
                        .parse()
                        .unwrap_or_else(|_| Utc::now()),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(colls)
    }

    pub fn get_collection(&self, id: Uuid) -> Result<DocumentCollection> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.query_row(
            "SELECT c.id, c.name, c.description, c.embedding_provider, c.embedding_model, c.created_at,
                    (SELECT COUNT(*) FROM documents d WHERE d.collection_id = c.id)
             FROM collections c WHERE c.id = ?1",
            params![id.to_string()],
            |row| {
                Ok(DocumentCollection {
                    id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
                    name: row.get(1)?,
                    description: row.get(2)?,
                    embedding_provider: ProviderKind::parse_kind(&row.get::<_, String>(3)?)
                        .unwrap_or_default(),
                    embedding_model: row.get(4)?,
                    document_count: row.get(5)?,
                    created_at: row
                        .get::<_, String>(6)?
                        .parse()
                        .unwrap_or_else(|_| Utc::now()),
                })
            },
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                AgentCtlError::NotFound(format!("collection {id}"))
            }
            other => AgentCtlError::Database(other),
        })
    }

    pub fn delete_collection(&self, id: Uuid) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.execute(
            "DELETE FROM documents WHERE collection_id = ?1",
            params![id.to_string()],
        )?;
        let n = conn.execute(
            "DELETE FROM collections WHERE id = ?1",
            params![id.to_string()],
        )?;
        if n == 0 {
            return Err(AgentCtlError::NotFound(format!("collection {id}")));
        }
        Ok(())
    }

    pub fn add_document(
        &self,
        collection_id: Uuid,
        req: AddDocumentRequest,
        embedding: Option<Vec<f32>>,
    ) -> Result<Document> {
        self.get_collection(collection_id)?;
        let doc = Document {
            id: Uuid::new_v4(),
            collection_id,
            source: req.source,
            content: req.content,
            metadata: req.metadata.unwrap_or(serde_json::json!({})),
            created_at: Utc::now(),
        };
        let embedding_bytes = embedding.map(|e| embedding_to_bytes(&e));
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.execute(
            "INSERT INTO documents (id, collection_id, source, content, metadata, embedding, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                doc.id.to_string(),
                doc.collection_id.to_string(),
                doc.source,
                doc.content,
                serde_json::to_string(&doc.metadata)?,
                embedding_bytes,
                doc.created_at.to_rfc3339(),
            ],
        )?;
        Ok(doc)
    }

    pub fn list_documents(&self, collection_id: Uuid) -> Result<Vec<Document>> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT id, collection_id, source, content, metadata, created_at FROM documents WHERE collection_id = ?1 ORDER BY created_at DESC",
        )?;
        let docs = stmt
            .query_map(params![collection_id.to_string()], |row| {
                Ok(Document {
                    id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
                    collection_id: Uuid::parse_str(&row.get::<_, String>(1)?).unwrap_or_default(),
                    source: row.get(2)?,
                    content: row.get(3)?,
                    metadata: serde_json::from_str(&row.get::<_, String>(4)?)
                        .unwrap_or(serde_json::json!({})),
                    created_at: row
                        .get::<_, String>(5)?
                        .parse()
                        .unwrap_or_else(|_| Utc::now()),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(docs)
    }

    pub fn get_document_embeddings(
        &self,
        collection_id: Uuid,
    ) -> Result<Vec<(Uuid, String, Vec<f32>)>> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT id, content, embedding FROM documents WHERE collection_id = ?1 AND embedding IS NOT NULL",
        )?;
        let rows = stmt
            .query_map(params![collection_id.to_string()], |row| {
                let id = Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default();
                let content: String = row.get(1)?;
                let bytes: Vec<u8> = row.get(2)?;
                Ok((id, content, bytes_to_embedding(&bytes)))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn get_documents_without_embeddings(
        &self,
        collection_id: Uuid,
    ) -> Result<Vec<(Uuid, String)>> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT id, content FROM documents WHERE collection_id = ?1 AND embedding IS NULL",
        )?;
        let rows = stmt
            .query_map(params![collection_id.to_string()], |row| {
                Ok((
                    Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
                    row.get::<_, String>(1)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn update_document_embedding(&self, doc_id: Uuid, embedding: Vec<f32>) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.execute(
            "UPDATE documents SET embedding = ?2 WHERE id = ?1",
            params![doc_id.to_string(), embedding_to_bytes(&embedding)],
        )?;
        Ok(())
    }

    pub fn get_document_by_id(&self, doc_id: Uuid) -> Result<Document> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| AgentCtlError::Other(e.to_string()))?;
        conn.query_row(
            "SELECT id, collection_id, source, content, metadata, created_at FROM documents WHERE id = ?1",
            params![doc_id.to_string()],
            |row| {
                Ok(Document {
                    id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
                    collection_id: Uuid::parse_str(&row.get::<_, String>(1)?)
                        .unwrap_or_default(),
                    source: row.get(2)?,
                    content: row.get(3)?,
                    metadata: serde_json::from_str(&row.get::<_, String>(4)?)
                        .unwrap_or(serde_json::json!({})),
                    created_at: row
                        .get::<_, String>(5)?
                        .parse()
                        .unwrap_or_else(|_| Utc::now()),
                })
            },
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                AgentCtlError::NotFound(format!("document {doc_id}"))
            }
            other => AgentCtlError::Database(other),
        })
    }
}

fn role_to_str(role: MessageRole) -> &'static str {
    match role {
        MessageRole::System => "system",
        MessageRole::User => "user",
        MessageRole::Assistant => "assistant",
        MessageRole::Tool => "tool",
    }
}

fn str_to_role(s: &str) -> MessageRole {
    match s {
        "system" => MessageRole::System,
        "assistant" => MessageRole::Assistant,
        "tool" => MessageRole::Tool,
        _ => MessageRole::User,
    }
}

pub fn extract_variables(template: &str) -> Vec<String> {
    let mut vars = Vec::new();
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '{' {
            let mut var = String::new();
            for ch in chars.by_ref() {
                if ch == '}' {
                    if !var.is_empty() && !vars.contains(&var) {
                        vars.push(var);
                    }
                    break;
                }
                var.push(ch);
            }
        }
    }
    vars
}

fn embedding_to_bytes(embedding: &[f32]) -> Vec<u8> {
    embedding.iter().flat_map(|f| f.to_le_bytes()).collect()
}

fn bytes_to_embedding(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_variables_finds_placeholders() {
        let vars = extract_variables("Hello {name}, your {role} is ready.");
        assert_eq!(vars, vec!["name", "role"]);
    }

    #[test]
    fn agent_crud_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("test.db")).unwrap();
        let agent = store
            .create_agent(CreateAgentRequest {
                name: "test".into(),
                description: Some("desc".into()),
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
        let listed = store.list_agents().unwrap();
        assert_eq!(listed.len(), 1);
        let fetched = store.get_agent(agent.id).unwrap();
        assert_eq!(fetched.name, "test");
        store.delete_agent(agent.id).unwrap();
        assert!(store.list_agents().unwrap().is_empty());
    }

    #[test]
    fn builtin_tools_seeded() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("test.db")).unwrap();
        let tools = store.list_tools().unwrap();
        assert!(tools.iter().any(|t| t.name == "calculator"));
        assert!(tools.iter().any(|t| t.name == "datetime"));
        assert!(tools.iter().any(|t| t.name == "echo"));
    }

    #[test]
    fn provider_crud_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("test.db")).unwrap();
        let p = store
            .create_provider(CreateProviderRequest {
                name: "vLLM".into(),
                kind: ProviderKind::OpenaiCompatible,
                base_url: Some("http://localhost:8000/v1".into()),
                api_key: Some("sk-test".into()),
                default_model: "llama3".into(),
                enabled: Some(true),
            })
            .unwrap();
        assert!(p.has_api_key);
        let with_key = store.get_provider_with_key(p.id).unwrap();
        assert_eq!(with_key.api_key.as_deref(), Some("sk-test"));
        store.delete_provider(p.id).unwrap();
    }
}
