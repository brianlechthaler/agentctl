<script>
  import { api } from '../lib/api.js';

  let text = $state('John Doe is 30 years old and works as an engineer.');
  let schema = $state('{"type":"object","properties":{"name":{"type":"string"},"age":{"type":"number"},"job":{"type":"string"}}}');
  let result = $state(null);
  let error = $state('');

  async function run() {
    error = '';
    try {
      result = await api.extract({
        text,
        schema: JSON.parse(schema),
        provider: 'openai',
        model: 'gpt-4o',
      });
    } catch (e) {
      error = e.message;
    }
  }
</script>

<div class="card">
  <h2>Structured Extraction</h2>
  {#if error}<p class="error">{error}</p>{/if}
  <textarea bind:value={text} rows="4" placeholder="Text to extract from"></textarea>
  <textarea bind:value={schema} rows="6" placeholder="JSON schema"></textarea>
  <button class="primary" onclick={run}>Extract</button>
  {#if result}<pre>{JSON.stringify(result, null, 2)}</pre>{/if}
</div>
