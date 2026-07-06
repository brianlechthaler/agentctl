<script>
  import { onMount } from 'svelte';
  import { api } from '../lib/api.js';

  let prompts = $state([]);
  let name = $state('');
  let template = $state('Hello {name}');
  let vars = $state('{"name":"World"}');
  let rendered = $state('');

  onMount(async () => {
    prompts = await api.prompts.list();
  });

  async function create() {
    await api.prompts.create({ name, template });
    prompts = await api.prompts.list();
  }

  async function remove(id) {
    await api.prompts.delete(id);
    prompts = await api.prompts.list();
  }

  async function render(id) {
    const res = await api.prompts.render(id, JSON.parse(vars));
    rendered = res.rendered;
  }
</script>

<div class="card">
  <h2>Prompts</h2>
  <input bind:value={name} placeholder="Name" />
  <textarea bind:value={template} rows="3"></textarea>
  <button class="primary" onclick={create}>Create</button>
</div>

<div class="card">
  <h3>Render</h3>
  <textarea bind:value={vars} rows="2"></textarea>
  {#if rendered}<pre>{rendered}</pre>{/if}
</div>

<ul>
  {#each prompts as p}
    <li class="card">
      <strong>{p.name}</strong>: <code>{p.template}</code>
      <button class="primary" onclick={() => render(p.id)}>Render</button>
      <button class="danger" onclick={() => remove(p.id)}>Delete</button>
    </li>
  {/each}
</ul>

<style>
  ul { list-style: none; padding: 0; }
</style>
