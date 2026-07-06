# agentctl

Rust CLI and web UI for creating, managing, and interacting with AI agents — LangChain-style feature parity powered by [rig](https://rig.rs).

## Features

- **Agents** — CRUD, chat with memory, tools, and RAG context
- **Providers** — OpenAI, Anthropic, Ollama, and OpenAI-compatible endpoints (vLLM, llama.cpp, LocalAI)
- **Tools** — Built-in calculator, datetime, echo; custom tool definitions
- **Chains** — Sequential pipelines (prompt → agent → LLM → transform → retrieve)
- **Prompts** — Template rendering with `{variables}`
- **Conversations** — Thread history and message management
- **RAG** — Document collections, embedding index, semantic/keyword query
- **Extract** — Structured JSON extraction from text
- **Web UI** — Svelte frontend with full feature parity
- **API** — REST + WebSocket streaming at `/api/v1/*`

## Quick start

### Docker (recommended)

```bash
cp .env.example .env
# Set OPENAI_API_KEY or configure a local provider after startup

docker compose build agentctl
docker compose up agentctl
```

Open http://localhost:3000

### Local development

Requires Docker for builds/tests (see [Makefile](Makefile)):

```bash
make docker-test
make docker-lint
make docker-build
```

### CLI

```bash
# After building via Docker or cargo build --release
agentctl provider create "Ollama" --kind ollama --base-url http://localhost:11434 --model llama3
agentctl agent create my-agent --provider-id <id> --model llama3
agentctl agent chat <agent-id> "Hello!"
agentctl serve --port 3000
```

## Local LLM setup

See [docs/local-llm.md](docs/local-llm.md) for vLLM, llama.cpp, Ollama, and LocalAI quickstarts.

## Environment

| Variable | Description |
|----------|-------------|
| `OPENAI_API_KEY` | OpenAI API key |
| `ANTHROPIC_API_KEY` | Anthropic API key |
| `AGENTCTL_DATA` | Database path (default `~/.agentctl/data.db`) |

## API

All endpoints under `/api/v1/`:

- `GET/POST /providers`, `POST /providers/:id/test`
- `GET/POST /agents`, `POST /agents/:id/chat`, WebSocket `/agents/:id/chat/ws`
- `GET/POST /tools`, `GET/POST /chains`, `GET/POST /prompts`
- `GET /conversations`, `GET/POST /collections`, `POST /extract`

## License

MIT
