<script>
  import { onMount } from 'svelte';
  import { api } from '../lib/api.js';

  let providers = $state([]);
  let error = $state('');
  let testResult = $state(null);
  let showHints = $state(false);
  let form = $state({
    name: '',
    kind: 'openai_compatible',
    base_url: 'http://localhost:8000/v1',
    api_key: '',
    default_model: 'meta-llama/Llama-3.1-8B-Instruct',
    enabled: true,
  });

  onMount(load);

  async function load() {
    try {
      providers = await api.providers.list();
    } catch (e) {
      error = e.message;
    }
  }

  async function create() {
    error = '';
    try {
      await api.providers.create({
        ...form,
        api_key: form.api_key || null,
        base_url: form.base_url || null,
      });
      await load();
    } catch (e) {
      error = e.message;
    }
  }

  async function remove(id) {
    await api.providers.delete(id);
    await load();
  }

  async function test(id) {
    testResult = await api.providers.test(id);
  }
</script>

<div class="card">
  <h2>Providers / Models</h2>
  {#if error}<p class="error">{error}</p>{/if}
  <button onclick={() => (showHints = !showHints)}>
    {showHints ? 'Hide' : 'Show'} quickstart hints
  </button>
  {#if showHints}
    <details open>
      <summary>vLLM Docker</summary>
      <pre>docker run --gpus all -p 8000:8000 vllm/vllm-openai --model meta-llama/Llama-3.1-8B-Instruct
Base URL: http://localhost:8000/v1</pre>
    </details>
    <details>
      <summary>llama.cpp server</summary>
      <pre>llama-server -m model.gguf --port 8080
Base URL: http://localhost:8080/v1</pre>
    </details>
    <details>
      <summary>Ollama</summary>
      <pre>ollama serve
Kind: ollama, Base URL: http://localhost:11434, Model: llama3</pre>
    </details>
    <details>
      <summary>LocalAI</summary>
      <pre>docker run -p 8080:8080 localai/localai
Base URL: http://localhost:8080/v1</pre>
    </details>
  {/if}
</div>

<div class="card">
  <h3>Add Provider</h3>
  <input bind:value={form.name} placeholder="Name (e.g. Local vLLM)" />
  <select bind:value={form.kind}>
    <option value="openai">openai</option>
    <option value="anthropic">anthropic</option>
    <option value="ollama">ollama</option>
    <option value="openai_compatible">openai_compatible</option>
  </select>
  <input bind:value={form.base_url} placeholder="Base URL" />
  <input bind:value={form.api_key} type="password" placeholder="API key (optional)" />
  <input bind:value={form.default_model} placeholder="Default model" />
  <label><input type="checkbox" bind:checked={form.enabled} /> Enabled</label>
  <button class="primary" onclick={create}>Create</button>
</div>

<div class="card">
  <h3>Configured Providers</h3>
  {#if testResult}
    <p class={testResult.success ? 'success' : 'error'}>{testResult.message}</p>
  {/if}
  <ul>
    {#each providers as p}
      <li>
        <strong>{p.name}</strong> — {p.kind} — {p.default_model}
        {#if p.has_api_key}<span>🔑</span>{/if}
        <button class="primary" onclick={() => test(p.id)}>Test</button>
        <button class="danger" onclick={() => remove(p.id)}>Delete</button>
      </li>
    {/each}
  </ul>
</div>

<style>
  ul { list-style: none; padding: 0; }
  li { margin-bottom: 0.75rem; display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; }
  pre { background: #0f1419; padding: 0.75rem; border-radius: 6px; overflow-x: auto; font-size: 0.85rem; }
</style>
