<script>
  import { onMount } from 'svelte';
  import { api } from '../lib/api.js';

  let conversations = $state([]);
  let agents = $state([]);
  let agentFilter = $state('');
  let messages = $state([]);
  let selectedConv = $state(null);

  onMount(async () => {
    agents = await api.agents.list();
    await loadConvs();
  });

  async function loadConvs() {
    conversations = await api.conversations.list(agentFilter || null);
  }

  async function viewMessages(id) {
    selectedConv = id;
    messages = await api.conversations.messages(id);
  }

  async function remove(id) {
    await api.conversations.delete(id);
    selectedConv = null;
    await loadConvs();
  }
</script>

<div class="card">
  <h2>Conversations</h2>
  <select bind:value={agentFilter} onchange={loadConvs}>
    <option value="">All agents</option>
    {#each agents as a}
      <option value={a.id}>{a.name}</option>
    {/each}
  </select>
  <ul>
    {#each conversations as c}
      <li>
        <button onclick={() => viewMessages(c.id)}>{c.title}</button>
        <button class="danger" onclick={() => remove(c.id)}>Delete</button>
      </li>
    {/each}
  </ul>
</div>

{#if selectedConv}
  <div class="card">
    <h3>Messages</h3>
    {#each messages as m}
      <p><strong>{m.role}:</strong> {m.content}</p>
    {/each}
  </div>
{/if}

<style>
  ul { list-style: none; padding: 0; }
  li { margin-bottom: 0.5rem; display: flex; gap: 0.5rem; }
</style>
