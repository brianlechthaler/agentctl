<script>
  import { onMount } from 'svelte';
  import { api } from '../lib/api.js';

  let tools = $state([]);
  let error = $state('');
  let name = $state('');
  let description = $state('');

  onMount(async () => {
    try {
      tools = await api.tools.list();
    } catch (e) {
      error = e.message;
    }
  });

  async function create() {
    await api.tools.create({ name, description });
    name = '';
    description = '';
    tools = await api.tools.list();
  }

  async function remove(id) {
    await api.tools.delete(id);
    tools = await api.tools.list();
  }
</script>

<div class="card">
  <h2>Tools</h2>
  {#if error}<p class="error">{error}</p>{/if}
  <input bind:value={name} placeholder="Name" />
  <input bind:value={description} placeholder="Description" />
  <button class="primary" onclick={create}>Create</button>
  <ul>
    {#each tools as t}
      <li>
        <strong>{t.name}</strong> — {t.description}
        {#if t.builtin}<em>(builtin: {t.builtin})</em>{/if}
        {#if !t.builtin}<button class="danger" onclick={() => remove(t.id)}>Delete</button>{/if}
      </li>
    {/each}
  </ul>
</div>

<style>
  ul { list-style: none; padding: 0; }
  li { margin-bottom: 0.5rem; }
</style>
