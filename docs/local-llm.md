# Local LLM Quickstarts

agentctl supports **openai**, **anthropic**, **ollama**, and **openai_compatible** providers. Configure endpoints via CLI or the web UI **Providers** page.

## vLLM (Docker)

```bash
docker run --gpus all -p 8000:8000 vllm/vllm-openai:latest \
  --model meta-llama/Llama-3.1-8B-Instruct --host 0.0.0.0 --port 8000
```

```bash
agentctl provider create "Local vLLM" \
  --kind openai_compatible \
  --base-url http://localhost:8000/v1 \
  --model meta-llama/Llama-3.1-8B-Instruct

agentctl provider test <provider-id>
```

Or use `docker compose --profile vllm up` (uncomment the vllm service in `compose.yaml`).

## llama.cpp server

```bash
llama-server -m /path/to/model.gguf --port 8080
```

```bash
agentctl provider create "llama.cpp" \
  --kind openai_compatible \
  --base-url http://localhost:8080/v1 \
  --model local-model
```

## Ollama

```bash
ollama serve
ollama pull llama3
```

```bash
agentctl provider create "Ollama" \
  --kind ollama \
  --base-url http://localhost:11434 \
  --model llama3
```

## LocalAI (Docker)

```bash
docker run -p 8080:8080 -v $PWD/models:/models localai/localai:latest
```

```bash
agentctl provider create "LocalAI" \
  --kind openai_compatible \
  --base-url http://localhost:8080/v1 \
  --model your-model-name
```

## Using a provider with an agent

```bash
agentctl agent create my-bot --provider-id <uuid> --model llama3
agentctl agent chat <agent-id> "Hello!"
```

## Environment overrides

| Variable | Purpose |
|----------|---------|
| `OPENAI_API_KEY` | Cloud OpenAI (also fallback for openai_compatible) |
| `ANTHROPIC_API_KEY` | Anthropic Claude |
| `OLLAMA_HOST` | Ollama base URL |
| `AGENTCTL_DATA` | SQLite database path (default `~/.agentctl/data.db`) |

API keys stored in provider configs are obfuscated at rest and never logged.
