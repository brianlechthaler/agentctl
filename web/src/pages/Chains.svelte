<script>
  import { onMount } from 'svelte';
  import { api } from '../lib/api.js';

  let chains = $state([]);
  let name = $state('');
  let stepsJson = $state('[{"type":"transform","expression":"uppercase"}]');
  let runInput = $state('hello');
  let runOutput = $state('');

  onMount(async () => {
    chains = await api.chains.list();
  });

  async function create() {
    await api.chains.create({ name, steps: JSON.parse(stepsJson) });
    chains = await api.chains.list();
  }

  async function remove(id) {
    await api.chains.delete(id);
    chains = await api.chains.list();
  }

  async function run(id) {
    runOutput = JSON.stringify(await api.chains.run(id, { input: runInput }), null, 2);
  }
</script>

<div class="card">
  <h2>Chains</h2>
  <input bind:value={name} placeholder="Chain name" />
  <textarea bind:value={stepsJson} rows="4" placeholder="Steps JSON"></textarea>
  <button class="primary" onclick={create}>Create</button>
</div>

<div class="card">
  <h3>Run Chain</h3>
  <input bind:value={runInput} placeholder="Input" />
  {#if runOutput}<pre>{runOutput}</pre>{/if}
</div>

<ul>
  {#each chains as c}
    <li class="card">
      <strong>{c.name}</strong> — {c.steps.length} step(s)
      <button class="primary" onclick={() => run(c.id)}>Run</button>
      <button class="danger" onclick={() => remove(c.id)}>Delete</button>
    </li>
  {/each}
</ul>

<style>
  ul { list-style: none; padding: 0; }
</style>
