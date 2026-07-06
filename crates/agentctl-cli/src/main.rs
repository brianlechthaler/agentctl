use agentctl_core::{
    models::{
        AddDocumentRequest, ChainStep, CreateAgentRequest, CreateChainRequest,
        CreateCollectionRequest, CreatePromptRequest, CreateProviderRequest, CreateToolRequest,
        ProviderKind, UpdateAgentRequest, UpdateProviderRequest,
    },
    AgentCtlService,
};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Parser)]
#[command(
    name = "agentctl",
    about = "Create, manage, and interact with AI agents"
)]
struct Cli {
    #[arg(long, env = "AGENTCTL_DATA", default_value = "")]
    data: String,

    #[command(subcommand)]
    command: Commands,
}

fn data_path(data: &str) -> PathBuf {
    if data.is_empty() {
        AgentCtlService::open_default()
            .map(|_| agentctl_core::default_data_path())
            .unwrap_or_else(|_| PathBuf::from(".agentctl/data.db"))
    } else {
        PathBuf::from(data)
    }
}

#[derive(Subcommand)]
enum Commands {
    /// Manage LLM provider endpoints
    Provider {
        #[command(subcommand)]
        cmd: ProviderCmd,
    },
    /// Manage agents
    Agent {
        #[command(subcommand)]
        cmd: AgentCmd,
    },
    /// Manage tools
    Tool {
        #[command(subcommand)]
        cmd: ToolCmd,
    },
    /// Manage chains
    Chain {
        #[command(subcommand)]
        cmd: ChainCmd,
    },
    /// Manage prompt templates
    Prompt {
        #[command(subcommand)]
        cmd: PromptCmd,
    },
    /// Manage conversations
    Conversation {
        #[command(subcommand)]
        cmd: ConversationCmd,
    },
    /// RAG document collections
    Rag {
        #[command(subcommand)]
        cmd: RagCmd,
    },
    /// Structured JSON extraction
    Extract {
        #[arg(long)]
        agent_id: Option<Uuid>,
        #[arg(long)]
        provider_id: Option<Uuid>,
        #[arg(long)]
        provider: Option<String>,
        #[arg(long)]
        model: Option<String>,
        #[arg(long)]
        text: String,
        #[arg(long)]
        schema: String,
    },
    /// Start the API server
    Serve {
        #[arg(long, default_value = "3000")]
        port: u16,
        #[arg(long)]
        web_dir: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum ProviderCmd {
    Create {
        name: String,
        #[arg(long)]
        kind: String,
        #[arg(long)]
        base_url: Option<String>,
        #[arg(long)]
        api_key: Option<String>,
        #[arg(long)]
        model: String,
        #[arg(long, default_value_t = true)]
        enabled: bool,
    },
    List,
    Get {
        id: Uuid,
    },
    Update {
        id: Uuid,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        kind: Option<String>,
        #[arg(long)]
        base_url: Option<String>,
        #[arg(long)]
        api_key: Option<String>,
        #[arg(long)]
        clear_api_key: bool,
        #[arg(long)]
        model: Option<String>,
        #[arg(long)]
        enabled: Option<bool>,
    },
    Delete {
        id: Uuid,
    },
    Test {
        id: Uuid,
    },
}

#[derive(Subcommand)]
enum AgentCmd {
    Create {
        name: String,
        #[arg(long)]
        provider_id: Option<Uuid>,
        #[arg(long)]
        provider: Option<String>,
        #[arg(long, default_value = "gpt-4o")]
        model: String,
        #[arg(long)]
        system_prompt: Option<String>,
        #[arg(long)]
        description: Option<String>,
    },
    List,
    Get {
        id: Uuid,
    },
    Update {
        id: Uuid,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        provider_id: Option<Uuid>,
        #[arg(long)]
        model: Option<String>,
        #[arg(long)]
        system_prompt: Option<String>,
    },
    Delete {
        id: Uuid,
    },
    Chat {
        id: Uuid,
        message: String,
        #[arg(long)]
        conversation_id: Option<Uuid>,
        #[arg(long)]
        stream: bool,
    },
}

#[derive(Subcommand)]
enum ToolCmd {
    List,
    Create {
        name: String,
        description: String,
    },
    Delete {
        id: Uuid,
    },
    Run {
        id: Uuid,
        #[arg(long)]
        args: String,
    },
}

#[derive(Subcommand)]
enum ChainCmd {
    Create {
        name: String,
        #[arg(long)]
        steps: String,
    },
    List,
    Get {
        id: Uuid,
    },
    Delete {
        id: Uuid,
    },
    Run {
        id: Uuid,
        input: String,
        #[arg(long)]
        variables: Option<String>,
    },
}

#[derive(Subcommand)]
enum PromptCmd {
    Create {
        name: String,
        template: String,
    },
    List,
    Get {
        id: Uuid,
    },
    Delete {
        id: Uuid,
    },
    Render {
        id: Uuid,
        #[arg(long)]
        vars: String,
    },
}

#[derive(Subcommand)]
enum ConversationCmd {
    List {
        #[arg(long)]
        agent_id: Option<Uuid>,
    },
    Get {
        id: Uuid,
    },
    Delete {
        id: Uuid,
    },
    Messages {
        id: Uuid,
    },
}

#[derive(Subcommand)]
enum RagCmd {
    Collection {
        #[command(subcommand)]
        cmd: CollectionCmd,
    },
    Document {
        #[command(subcommand)]
        cmd: DocumentCmd,
    },
    Index {
        collection_id: Uuid,
    },
    Query {
        collection_id: Uuid,
        query: String,
        #[arg(long, default_value_t = 5)]
        top_k: usize,
    },
}

#[derive(Subcommand)]
enum CollectionCmd {
    Create {
        name: String,
        #[arg(long)]
        description: Option<String>,
    },
    List,
    Delete {
        id: Uuid,
    },
}

#[derive(Subcommand)]
enum DocumentCmd {
    Add {
        collection_id: Uuid,
        source: String,
        #[arg(long)]
        content: Option<String>,
        #[arg(long)]
        file: Option<PathBuf>,
    },
    List {
        collection_id: Uuid,
    },
}

fn parse_provider_kind(s: &str) -> anyhow::Result<ProviderKind> {
    ProviderKind::parse_kind(s).ok_or_else(|| anyhow::anyhow!("unknown provider kind: {s}"))
}

fn print_json<T: serde::Serialize>(v: &T) -> anyhow::Result<()> {
    println!("{}", serde_json::to_string_pretty(v)?);
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let cli = Cli::parse();
    let svc = AgentCtlService::open(data_path(&cli.data))?;

    match cli.command {
        Commands::Provider { cmd } => match cmd {
            ProviderCmd::Create {
                name,
                kind,
                base_url,
                api_key,
                model,
                enabled,
            } => {
                let p = svc.create_provider(CreateProviderRequest {
                    name,
                    kind: parse_provider_kind(&kind)?,
                    base_url,
                    api_key,
                    default_model: model,
                    enabled: Some(enabled),
                })?;
                print_json(&p)?;
            }
            ProviderCmd::List => print_json(&svc.list_providers()?)?,
            ProviderCmd::Get { id } => print_json(&svc.get_provider(id)?)?,
            ProviderCmd::Update {
                id,
                name,
                kind,
                base_url,
                api_key,
                clear_api_key,
                model,
                enabled,
            } => {
                let p = svc.update_provider(
                    id,
                    UpdateProviderRequest {
                        name,
                        kind: kind.map(|k| parse_provider_kind(&k)).transpose()?,
                        base_url,
                        api_key,
                        clear_api_key: Some(clear_api_key).filter(|_| clear_api_key),
                        default_model: model,
                        enabled,
                    },
                )?;
                print_json(&p)?;
            }
            ProviderCmd::Delete { id } => {
                svc.delete_provider(id)?;
                println!("deleted provider {id}");
            }
            ProviderCmd::Test { id } => {
                let result = svc.test_provider(id).await?;
                print_json(&result)?;
                if !result.success {
                    std::process::exit(1);
                }
            }
        },
        Commands::Agent { cmd } => match cmd {
            AgentCmd::Create {
                name,
                provider_id,
                provider,
                model,
                system_prompt,
                description,
            } => {
                let agent = svc.create_agent(CreateAgentRequest {
                    name,
                    description,
                    provider_id,
                    provider: provider.map(|p| parse_provider_kind(&p)).transpose()?,
                    model,
                    system_prompt,
                    temperature: None,
                    max_tokens: None,
                    tool_ids: None,
                    memory_enabled: None,
                    rag_collection_id: None,
                })?;
                print_json(&agent)?;
            }
            AgentCmd::List => print_json(&svc.list_agents()?)?,
            AgentCmd::Get { id } => print_json(&svc.get_agent(id)?)?,
            AgentCmd::Update {
                id,
                name,
                provider_id,
                model,
                system_prompt,
            } => {
                let agent = svc.update_agent(
                    id,
                    UpdateAgentRequest {
                        name,
                        description: None,
                        provider_id,
                        provider: None,
                        model,
                        system_prompt,
                        temperature: None,
                        max_tokens: None,
                        tool_ids: None,
                        memory_enabled: None,
                        rag_collection_id: None,
                    },
                )?;
                print_json(&agent)?;
            }
            AgentCmd::Delete { id } => {
                svc.delete_agent(id)?;
                println!("deleted agent {id}");
            }
            AgentCmd::Chat {
                id,
                message,
                conversation_id,
                stream,
            } => {
                let req = agentctl_core::models::ChatRequest {
                    message,
                    conversation_id,
                    stream,
                };
                if stream {
                    let (conv_id, mut stream) = svc.chat_stream(id, req).await?;
                    use futures::StreamExt;
                    while let Some(chunk) = stream.next().await {
                        print!("{}", chunk?);
                    }
                    println!("\n[conversation: {conv_id}]");
                } else {
                    print_json(&svc.chat(id, req).await?)?;
                }
            }
        },
        Commands::Tool { cmd } => match cmd {
            ToolCmd::List => print_json(&svc.list_tools()?)?,
            ToolCmd::Create { name, description } => {
                print_json(&svc.create_tool(CreateToolRequest {
                    name,
                    description,
                    parameters_schema: None,
                    builtin: None,
                })?)?;
            }
            ToolCmd::Delete { id } => {
                svc.delete_tool(id)?;
                println!("deleted tool {id}");
            }
            ToolCmd::Run { id, args } => {
                let args: serde_json::Value = serde_json::from_str(&args)?;
                println!("{}", svc.run_tool(id, args)?);
            }
        },
        Commands::Chain { cmd } => match cmd {
            ChainCmd::Create { name, steps } => {
                let steps: Vec<ChainStep> = serde_json::from_str(&steps)?;
                print_json(&svc.create_chain(CreateChainRequest {
                    name,
                    description: None,
                    steps,
                })?)?;
            }
            ChainCmd::List => print_json(&svc.list_chains()?)?,
            ChainCmd::Get { id } => print_json(&svc.get_chain(id)?)?,
            ChainCmd::Delete { id } => {
                svc.delete_chain(id)?;
                println!("deleted chain {id}");
            }
            ChainCmd::Run {
                id,
                input,
                variables,
            } => {
                let vars = variables.map(|v| serde_json::from_str(&v)).transpose()?;
                print_json(
                    &svc.run_chain(
                        id,
                        agentctl_core::models::RunChainRequest {
                            input,
                            variables: vars,
                        },
                    )
                    .await?,
                )?;
            }
        },
        Commands::Prompt { cmd } => match cmd {
            PromptCmd::Create { name, template } => {
                print_json(&svc.create_prompt(CreatePromptRequest {
                    name,
                    template,
                    variables: None,
                })?)?;
            }
            PromptCmd::List => print_json(&svc.list_prompts()?)?,
            PromptCmd::Get { id } => print_json(&svc.get_prompt(id)?)?,
            PromptCmd::Delete { id } => {
                svc.delete_prompt(id)?;
                println!("deleted prompt {id}");
            }
            PromptCmd::Render { id, vars } => {
                let vars: serde_json::Value = serde_json::from_str(&vars)?;
                println!("{}", svc.render_prompt(id, vars)?);
            }
        },
        Commands::Conversation { cmd } => match cmd {
            ConversationCmd::List { agent_id } => {
                print_json(&svc.list_conversations(agent_id)?)?;
            }
            ConversationCmd::Get { id } => print_json(&svc.get_conversation(id)?)?,
            ConversationCmd::Delete { id } => {
                svc.delete_conversation(id)?;
                println!("deleted conversation {id}");
            }
            ConversationCmd::Messages { id } => print_json(&svc.list_messages(id)?)?,
        },
        Commands::Rag { cmd } => match cmd {
            RagCmd::Collection { cmd } => match cmd {
                CollectionCmd::Create { name, description } => {
                    print_json(&svc.create_collection(CreateCollectionRequest {
                        name,
                        description,
                        embedding_provider: None,
                        embedding_model: None,
                    })?)?;
                }
                CollectionCmd::List => print_json(&svc.list_collections()?)?,
                CollectionCmd::Delete { id } => {
                    svc.delete_collection(id)?;
                    println!("deleted collection {id}");
                }
            },
            RagCmd::Document { cmd } => match cmd {
                DocumentCmd::Add {
                    collection_id,
                    source,
                    content,
                    file,
                } => {
                    let content = if let Some(f) = file {
                        std::fs::read_to_string(f)?
                    } else {
                        content.ok_or_else(|| anyhow::anyhow!("--content or --file required"))?
                    };
                    print_json(&svc.add_document(
                        collection_id,
                        AddDocumentRequest {
                            source,
                            content,
                            metadata: None,
                        },
                    )?)?;
                }
                DocumentCmd::List { collection_id } => {
                    print_json(&svc.list_documents(collection_id)?)?;
                }
            },
            RagCmd::Index { collection_id } => {
                let n = svc.index_collection(collection_id).await?;
                println!("indexed {n} document(s)");
            }
            RagCmd::Query {
                collection_id,
                query,
                top_k,
            } => {
                print_json(
                    &svc.query_collection(
                        collection_id,
                        agentctl_core::models::RagQueryRequest {
                            query,
                            top_k: Some(top_k),
                        },
                    )
                    .await?,
                )?;
            }
        },
        Commands::Extract {
            agent_id,
            provider_id,
            provider,
            model,
            text,
            schema,
        } => {
            let schema: serde_json::Value = serde_json::from_str(&schema)?;
            print_json(
                &svc.extract(agentctl_core::models::ExtractRequest {
                    agent_id,
                    provider_id,
                    provider: provider.map(|p| parse_provider_kind(&p)).transpose()?,
                    model,
                    text,
                    schema,
                })
                .await?,
            )?;
        }
        Commands::Serve { port, web_dir } => {
            println!("Starting server on port {port}...");
            agentctl_server::run_server(svc, port, web_dir).await?;
        }
    }

    Ok(())
}
