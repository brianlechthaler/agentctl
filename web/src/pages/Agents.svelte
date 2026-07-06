<script>
  import { onMount } from 'svelte';
  import { api } from '../lib/api.js';

  let agents = $state([]);
  let providers = $state([]);
  let error = $state('');
  let name = $state('');
  let model = $state('gpt-4o');
  let providerId = $state('');
  let systemPrompt = $state('You are a helpful AI assistant.');
  let selectedId = $state(null);
  let chatMessage = $state('');
  let chatHistory = $state([]);
  let conversationId = $state(null);
  let streaming = $state(false);
  let streamText = $state('');

  onMount(load);

  async function load() {
    try {
      [agents, providers] = await Promise.all([api.agents.list(), api.providers.list()]);
    } catch (e) {
      error = e.message;
    }
  }

  async function create() {
    error = '';
    try {
      await api.agents.create({
        name,
        model,
        provider_id: providerId || null,
        provider: providerId ? null : 'openai',
        system_prompt: systemPrompt,
      });
      name = '';
      await load();
    } catch (e) {
      error = e.message;
    }
  }

  async function remove(id) {
    await api.agents.delete(id);
    if (selectedId === id) selectedId = null;
    await load();
  }

  async function select(id) {
    selectedId = id;
    chatHistory = [];
    conversationId = null;
    streamText = '';
  }

  async function sendChat(stream = false) {
    if (!selectedId || !chatMessage.trim()) return;
    error = '';
    const msg = chatMessage;
    chatMessage = '';
    chatHistory = [...chatHistory, { role: 'user', content: msg }];
    if (stream) {
      streaming = true;
      streamText = '';
      api.agents.chatWs(
        selectedId,
        msg,
        conversationId,
        (chunk) => (streamText += chunk),
        (convId, done) => {
          if (convId) conversationId = convId;
          if (done) {
            chatHistory = [...chatHistory, { role: 'assistant', content: streamText }];
            streamText = '';
            streaming = false;
          }
        },
        (e) => {
          error = e;
          streaming = false;
        }
      );
    } else {
      try {
        const res = await api.agents.chat(selectedId, {
          message: msg,
          conversation_id: conversationId,
          stream: false,
        });
        conversationId = res.conversation_id;
        chatHistory = [...chatHistory, { role: 'assistant', content: res.message.content }];
      } catch (e) {
        error = e.message;
      }
    }
  }
</script>

<div class="card">
  <h2>Create Agent</h2>
  {#if error}<p class="error">{error}</p>{/if}
  <input bind:value={name} placeholder="Name" />
  <select bind:value={providerId}>
    <option value="">Inline provider (openai)</option>
    {#each providers as p}
      <option value={p.id}>{p.name} ({p.kind})</option>
    {/each}
  </select>
  <input bind:value={model} placeholder="Model" />
  <textarea bind:value={systemPrompt} rows="2" placeholder="System prompt"></textarea>
  <button class="primary" onclick={create}>Create</button>
</div>

<div class="card">
  <h2>Agents</h2>
  <ul>
    {#each agents as a}
      <li>
        <button onclick={() => select(a.id)}>{a.name}</button>
        <small> — {a.model}</small>
        <button class="danger" onclick={() => remove(a.id)}>Delete</button>
      </li>
    {/each}
  </ul>
</div>

{#if selectedId}
  <div class="card">
    <h2>Chat</h2>
    <div class="chat">
      {#each chatHistory as m}
        <p><strong>{m.role}:</strong> {m.content}</p>
      {/each}
      {#if streaming}<p><strong>assistant:</strong> {streamText}▌</p>{/if}
    </div>
    <input bind:value={chatMessage} placeholder="Message..." onkeydown={(e) => e.key === 'Enter' && sendChat(false)} />
    <button class="primary" onclick={() => sendChat(false)}>Send</button>
    <button class="primary" onclick={() => sendChat(true)}>Stream</button>
  </div>
{/if}

<style>
  ul { list-style: none; padding: 0; }
  li { margin-bottom: 0.5rem; display: flex; gap: 0.5rem; align-items: center; }
  .chat { max-height: 300px; overflow-y: auto; margin-bottom: 1rem; }
</style>
