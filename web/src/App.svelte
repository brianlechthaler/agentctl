<script>
  import { onMount } from 'svelte';
  import { api } from './lib/api.js';
  import Agents from './pages/Agents.svelte';
  import Tools from './pages/Tools.svelte';
  import Chains from './pages/Chains.svelte';
  import Prompts from './pages/Prompts.svelte';
  import Conversations from './pages/Conversations.svelte';
  import Rag from './pages/Rag.svelte';
  import Providers from './pages/Providers.svelte';
  import Extract from './pages/Extract.svelte';

  let page = $state('agents');
  const pages = [
    { id: 'agents', label: 'Agents' },
    { id: 'providers', label: 'Providers' },
    { id: 'tools', label: 'Tools' },
    { id: 'chains', label: 'Chains' },
    { id: 'prompts', label: 'Prompts' },
    { id: 'conversations', label: 'Conversations' },
    { id: 'rag', label: 'RAG' },
    { id: 'extract', label: 'Extract' },
  ];
</script>

<div class="app">
  <header>
    <h1>agentctl</h1>
    <nav>
      {#each pages as p}
        <button class:active={page === p.id} onclick={() => (page = p.id)}>{p.label}</button>
      {/each}
    </nav>
  </header>
  <main>
    {#if page === 'agents'}<Agents />{/if}
    {#if page === 'providers'}<Providers />{/if}
    {#if page === 'tools'}<Tools />{/if}
    {#if page === 'chains'}<Chains />{/if}
    {#if page === 'prompts'}<Prompts />{/if}
    {#if page === 'conversations'}<Conversations />{/if}
    {#if page === 'rag'}<Rag />{/if}
    {#if page === 'extract'}<Extract />{/if}
  </main>
</div>

<style>
  :global(*) { box-sizing: border-box; }
  :global(body) {
    margin: 0;
    font-family: system-ui, -apple-system, sans-serif;
    background: #0f1419;
    color: #e7e9ea;
  }
  .app { min-height: 100vh; }
  header {
    display: flex;
    align-items: center;
    gap: 2rem;
    padding: 1rem 1.5rem;
    border-bottom: 1px solid #2f3336;
    background: #16181c;
  }
  h1 { margin: 0; font-size: 1.25rem; color: #1d9bf0; }
  nav { display: flex; flex-wrap: wrap; gap: 0.5rem; }
  nav button {
    background: transparent;
    border: 1px solid #2f3336;
    color: #e7e9ea;
    padding: 0.4rem 0.75rem;
    border-radius: 6px;
    cursor: pointer;
  }
  nav button.active, nav button:hover {
    background: #1d9bf0;
    border-color: #1d9bf0;
    color: #fff;
  }
  main { padding: 1.5rem; max-width: 1200px; margin: 0 auto; }
  :global(.card) {
    background: #16181c;
    border: 1px solid #2f3336;
    border-radius: 8px;
    padding: 1rem;
    margin-bottom: 1rem;
  }
  :global(input), :global(textarea), :global(select) {
    background: #0f1419;
    border: 1px solid #2f3336;
    color: #e7e9ea;
    padding: 0.5rem;
    border-radius: 6px;
    width: 100%;
    margin-bottom: 0.5rem;
  }
  :global(button.primary) {
    background: #1d9bf0;
    color: #fff;
    border: none;
    padding: 0.5rem 1rem;
    border-radius: 6px;
    cursor: pointer;
  }
  :global(button.danger) {
    background: #f4212e;
    color: #fff;
    border: none;
    padding: 0.35rem 0.75rem;
    border-radius: 6px;
    cursor: pointer;
  }
  :global(.error) { color: #f4212e; }
  :global(.success) { color: #00ba7c; }
</style>
