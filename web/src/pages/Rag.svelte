<script>
  import { onMount } from 'svelte';
  import { api } from '../lib/api.js';

  let collections = $state([]);
  let name = $state('');
  let selected = $state(null);
  let documents = $state([]);
  let docSource = $state('');
  let docContent = $state('');
  let query = $state('');
  let queryResults = $state(null);

  onMount(async () => {
    collections = await api.collections.list();
  });

  async function create() {
    await api.collections.create({ name });
    collections = await api.collections.list();
  }

  async function remove(id) {
    await api.collections.delete(id);
    collections = await api.collections.list();
  }

  async function select(id) {
    selected = id;
    documents = await api.collections.documents(id);
  }

  async function addDoc() {
    await api.collections.addDocument(selected, {
      source: docSource,
      content: docContent,
    });
    documents = await api.collections.documents(selected);
  }

  async function index() {
    await api.collections.index(selected);
    collections = await api.collections.list();
  }

  async function search() {
    queryResults = await api.collections.query(selected, { query, top_k: 5 });
  }
</script>

<div class="card">
  <h2>RAG Collections</h2>
  <input bind:value={name} placeholder="Collection name" />
  <button class="primary" onclick={create}>Create</button>
  <ul>
    {#each collections as c}
      <li>
        <button onclick={() => select(c.id)}>{c.name}</button> ({c.document_count} docs)
        <button class="danger" onclick={() => remove(c.id)}>Delete</button>
      </li>
    {/each}
  </ul>
</div>

{#if selected}
  <div class="card">
    <h3>Documents</h3>
    <input bind:value={docSource} placeholder="Source" />
    <textarea bind:value={docContent} rows="4" placeholder="Content"></textarea>
    <button class="primary" onclick={addDoc}>Add Document</button>
    <button class="primary" onclick={index}>Index (embed)</button>
    <ul>
      {#each documents as d}
        <li><strong>{d.source}</strong>: {d.content.slice(0, 80)}...</li>
      {/each}
    </ul>
  </div>
  <div class="card">
    <h3>Query</h3>
    <input bind:value={query} placeholder="Query" />
    <button class="primary" onclick={search}>Search</button>
    {#if queryResults}
      <pre>{JSON.stringify(queryResults, null, 2)}</pre>
    {/if}
  </div>
{/if}

<style>
  ul { list-style: none; padding: 0; }
  li { margin-bottom: 0.5rem; }
</style>
