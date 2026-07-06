use agentctl_core::AgentCtlService;
use axum::{
    extract::{Path, State, WebSocketUpgrade},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};
use uuid::Uuid;

type AppState = Arc<AgentCtlService>;

pub async fn run_server(
    service: AgentCtlService,
    port: u16,
    web_dir: Option<PathBuf>,
) -> anyhow::Result<()> {
    let state: AppState = Arc::new(service);
    let api = Router::new()
        // Providers
        .route("/providers", get(list_providers).post(create_provider))
        .route(
            "/providers/{id}",
            get(get_provider)
                .put(update_provider)
                .delete(delete_provider),
        )
        .route("/providers/{id}/test", post(test_provider))
        // Agents
        .route("/agents", get(list_agents).post(create_agent))
        .route(
            "/agents/{id}",
            get(get_agent).put(update_agent).delete(delete_agent),
        )
        .route("/agents/{id}/chat", post(chat_agent))
        .route("/agents/{id}/chat/ws", get(chat_ws))
        // Tools
        .route("/tools", get(list_tools).post(create_tool))
        .route("/tools/{id}", delete(delete_tool))
        .route("/tools/{id}/run", post(run_tool))
        // Chains
        .route("/chains", get(list_chains).post(create_chain))
        .route("/chains/{id}", get(get_chain).delete(delete_chain))
        .route("/chains/{id}/run", post(run_chain))
        // Prompts
        .route("/prompts", get(list_prompts).post(create_prompt))
        .route("/prompts/{id}", get(get_prompt).delete(delete_prompt))
        .route("/prompts/{id}/render", post(render_prompt))
        // Conversations
        .route("/conversations", get(list_conversations))
        .route(
            "/conversations/{id}",
            get(get_conversation).delete(delete_conversation),
        )
        .route("/conversations/{id}/messages", get(list_messages))
        // RAG
        .route(
            "/collections",
            get(list_collections).post(create_collection),
        )
        .route("/collections/{id}", delete(delete_collection))
        .route(
            "/collections/{id}/documents",
            get(list_documents).post(add_document),
        )
        .route("/collections/{id}/index", post(index_collection))
        .route("/collections/{id}/query", post(query_collection))
        // Extract
        .route("/extract", post(extract))
        .with_state(state.clone());

    let mut app = Router::new().nest("/api/v1", api);

    let web = web_dir.unwrap_or_else(|| PathBuf::from("web/dist"));
    if web.exists() {
        let index = web.join("index.html");
        app = app
            .nest_service("/assets", ServeDir::new(web.join("assets")))
            .fallback_service(ServeFile::new(index));
    }

    app = app.layer(
        CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any),
    );

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("listening on http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

fn api_error(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(ErrorBody { error: msg.into() })).into_response()
}

// --- Providers ---

async fn list_providers(State(s): State<AppState>) -> impl IntoResponse {
    match s.list_providers() {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn create_provider(
    State(s): State<AppState>,
    Json(req): Json<agentctl_core::models::CreateProviderRequest>,
) -> impl IntoResponse {
    match s.create_provider(req) {
        Ok(v) => (StatusCode::CREATED, Json(v)).into_response(),
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn get_provider(State(s): State<AppState>, Path(id): Path<Uuid>) -> impl IntoResponse {
    match s.get_provider(id) {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::NOT_FOUND, e.to_string()),
    }
}

async fn update_provider(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<agentctl_core::models::UpdateProviderRequest>,
) -> impl IntoResponse {
    match s.update_provider(id, req) {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn delete_provider(State(s): State<AppState>, Path(id): Path<Uuid>) -> impl IntoResponse {
    match s.delete_provider(id) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => api_error(StatusCode::NOT_FOUND, e.to_string()),
    }
}

async fn test_provider(State(s): State<AppState>, Path(id): Path<Uuid>) -> impl IntoResponse {
    match s.test_provider(id).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

// --- Agents ---

async fn list_agents(State(s): State<AppState>) -> impl IntoResponse {
    match s.list_agents() {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn create_agent(
    State(s): State<AppState>,
    Json(req): Json<agentctl_core::models::CreateAgentRequest>,
) -> impl IntoResponse {
    match s.create_agent(req) {
        Ok(v) => (StatusCode::CREATED, Json(v)).into_response(),
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn get_agent(State(s): State<AppState>, Path(id): Path<Uuid>) -> impl IntoResponse {
    match s.get_agent(id) {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::NOT_FOUND, e.to_string()),
    }
}

async fn update_agent(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<agentctl_core::models::UpdateAgentRequest>,
) -> impl IntoResponse {
    match s.update_agent(id, req) {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn delete_agent(State(s): State<AppState>, Path(id): Path<Uuid>) -> impl IntoResponse {
    match s.delete_agent(id) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => api_error(StatusCode::NOT_FOUND, e.to_string()),
    }
}

async fn chat_agent(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<agentctl_core::models::ChatRequest>,
) -> impl IntoResponse {
    match s.chat(id, req).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn chat_ws(
    ws: WebSocketUpgrade,
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_chat_ws(socket, s, id))
}

async fn handle_chat_ws(mut socket: axum::extract::ws::WebSocket, s: AppState, agent_id: Uuid) {
    while let Some(msg) = socket.next().await {
        let msg = match msg {
            Ok(m) => m,
            Err(_) => break,
        };
        if let axum::extract::ws::Message::Text(text) = msg {
            let req: agentctl_core::models::ChatRequest = match serde_json::from_str(&text) {
                Ok(r) => r,
                Err(e) => {
                    let _ = socket
                        .send(axum::extract::ws::Message::Text(
                            serde_json::json!({"error": e.to_string()})
                                .to_string()
                                .into(),
                        ))
                        .await;
                    continue;
                }
            };
            match s.chat_stream(agent_id, req).await {
                Ok((conv_id, mut stream)) => {
                    let _ = socket
                        .send(axum::extract::ws::Message::Text(
                            serde_json::json!({"conversation_id": conv_id})
                                .to_string()
                                .into(),
                        ))
                        .await;
                    while let Some(chunk) = stream.next().await {
                        match chunk {
                            Ok(c) => {
                                let _ = socket
                                    .send(axum::extract::ws::Message::Text(
                                        serde_json::json!({"chunk": c}).to_string().into(),
                                    ))
                                    .await;
                            }
                            Err(e) => {
                                let _ = socket
                                    .send(axum::extract::ws::Message::Text(
                                        serde_json::json!({"error": e.to_string()})
                                            .to_string()
                                            .into(),
                                    ))
                                    .await;
                                break;
                            }
                        }
                    }
                    let _ = socket
                        .send(axum::extract::ws::Message::Text(
                            serde_json::json!({"done": true}).to_string().into(),
                        ))
                        .await;
                }
                Err(e) => {
                    let _ = socket
                        .send(axum::extract::ws::Message::Text(
                            serde_json::json!({"error": e.to_string()})
                                .to_string()
                                .into(),
                        ))
                        .await;
                }
            }
        }
    }
}

// --- Tools ---

async fn list_tools(State(s): State<AppState>) -> impl IntoResponse {
    match s.list_tools() {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn create_tool(
    State(s): State<AppState>,
    Json(req): Json<agentctl_core::models::CreateToolRequest>,
) -> impl IntoResponse {
    match s.create_tool(req) {
        Ok(v) => (StatusCode::CREATED, Json(v)).into_response(),
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn delete_tool(State(s): State<AppState>, Path(id): Path<Uuid>) -> impl IntoResponse {
    match s.delete_tool(id) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => api_error(StatusCode::NOT_FOUND, e.to_string()),
    }
}

#[derive(Deserialize)]
struct RunToolBody {
    args: serde_json::Value,
}

async fn run_tool(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(body): Json<RunToolBody>,
) -> impl IntoResponse {
    match s.run_tool(id, body.args) {
        Ok(v) => Json(serde_json::json!({"result": v})).into_response(),
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

// --- Chains ---

async fn list_chains(State(s): State<AppState>) -> impl IntoResponse {
    match s.list_chains() {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn create_chain(
    State(s): State<AppState>,
    Json(req): Json<agentctl_core::models::CreateChainRequest>,
) -> impl IntoResponse {
    match s.create_chain(req) {
        Ok(v) => (StatusCode::CREATED, Json(v)).into_response(),
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn get_chain(State(s): State<AppState>, Path(id): Path<Uuid>) -> impl IntoResponse {
    match s.get_chain(id) {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::NOT_FOUND, e.to_string()),
    }
}

async fn delete_chain(State(s): State<AppState>, Path(id): Path<Uuid>) -> impl IntoResponse {
    match s.delete_chain(id) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => api_error(StatusCode::NOT_FOUND, e.to_string()),
    }
}

async fn run_chain(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<agentctl_core::models::RunChainRequest>,
) -> impl IntoResponse {
    match s.run_chain(id, req).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

// --- Prompts ---

async fn list_prompts(State(s): State<AppState>) -> impl IntoResponse {
    match s.list_prompts() {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn create_prompt(
    State(s): State<AppState>,
    Json(req): Json<agentctl_core::models::CreatePromptRequest>,
) -> impl IntoResponse {
    match s.create_prompt(req) {
        Ok(v) => (StatusCode::CREATED, Json(v)).into_response(),
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn get_prompt(State(s): State<AppState>, Path(id): Path<Uuid>) -> impl IntoResponse {
    match s.get_prompt(id) {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::NOT_FOUND, e.to_string()),
    }
}

async fn delete_prompt(State(s): State<AppState>, Path(id): Path<Uuid>) -> impl IntoResponse {
    match s.delete_prompt(id) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => api_error(StatusCode::NOT_FOUND, e.to_string()),
    }
}

#[derive(Deserialize)]
struct RenderBody {
    variables: serde_json::Value,
}

async fn render_prompt(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(body): Json<RenderBody>,
) -> impl IntoResponse {
    match s.render_prompt(id, body.variables) {
        Ok(v) => Json(serde_json::json!({"rendered": v})).into_response(),
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

// --- Conversations ---

#[derive(Deserialize)]
struct ConvQuery {
    agent_id: Option<Uuid>,
}

async fn list_conversations(
    State(s): State<AppState>,
    axum::extract::Query(q): axum::extract::Query<ConvQuery>,
) -> impl IntoResponse {
    match s.list_conversations(q.agent_id) {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn get_conversation(State(s): State<AppState>, Path(id): Path<Uuid>) -> impl IntoResponse {
    match s.get_conversation(id) {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::NOT_FOUND, e.to_string()),
    }
}

async fn delete_conversation(State(s): State<AppState>, Path(id): Path<Uuid>) -> impl IntoResponse {
    match s.delete_conversation(id) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => api_error(StatusCode::NOT_FOUND, e.to_string()),
    }
}

async fn list_messages(State(s): State<AppState>, Path(id): Path<Uuid>) -> impl IntoResponse {
    match s.list_messages(id) {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::NOT_FOUND, e.to_string()),
    }
}

// --- RAG ---

async fn list_collections(State(s): State<AppState>) -> impl IntoResponse {
    match s.list_collections() {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn create_collection(
    State(s): State<AppState>,
    Json(req): Json<agentctl_core::models::CreateCollectionRequest>,
) -> impl IntoResponse {
    match s.create_collection(req) {
        Ok(v) => (StatusCode::CREATED, Json(v)).into_response(),
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn delete_collection(State(s): State<AppState>, Path(id): Path<Uuid>) -> impl IntoResponse {
    match s.delete_collection(id) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => api_error(StatusCode::NOT_FOUND, e.to_string()),
    }
}

async fn list_documents(State(s): State<AppState>, Path(id): Path<Uuid>) -> impl IntoResponse {
    match s.list_documents(id) {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::NOT_FOUND, e.to_string()),
    }
}

async fn add_document(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<agentctl_core::models::AddDocumentRequest>,
) -> impl IntoResponse {
    match s.add_document(id, req) {
        Ok(v) => (StatusCode::CREATED, Json(v)).into_response(),
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn index_collection(State(s): State<AppState>, Path(id): Path<Uuid>) -> impl IntoResponse {
    match s.index_collection(id).await {
        Ok(n) => Json(serde_json::json!({"indexed": n})).into_response(),
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn query_collection(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<agentctl_core::models::RagQueryRequest>,
) -> impl IntoResponse {
    match s.query_collection(id, req).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

// --- Extract ---

async fn extract(
    State(s): State<AppState>,
    Json(req): Json<agentctl_core::models::ExtractRequest>,
) -> impl IntoResponse {
    match s.extract(req).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => api_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}
