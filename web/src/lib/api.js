const API = '/api/v1';

async function request(path, options = {}) {
  const res = await fetch(`${API}${path}`, {
    headers: { 'Content-Type': 'application/json', ...options.headers },
    ...options,
  });
  if (res.status === 204) return null;
  const data = await res.json();
  if (!res.ok) throw new Error(data.error || res.statusText);
  return data;
}

export const api = {
  providers: {
    list: () => request('/providers'),
    create: (body) => request('/providers', { method: 'POST', body: JSON.stringify(body) }),
    get: (id) => request(`/providers/${id}`),
    update: (id, body) => request(`/providers/${id}`, { method: 'PUT', body: JSON.stringify(body) }),
    delete: (id) => request(`/providers/${id}`, { method: 'DELETE' }),
    test: (id) => request(`/providers/${id}/test`, { method: 'POST' }),
  },
  agents: {
    list: () => request('/agents'),
    create: (body) => request('/agents', { method: 'POST', body: JSON.stringify(body) }),
    get: (id) => request(`/agents/${id}`),
    update: (id, body) => request(`/agents/${id}`, { method: 'PUT', body: JSON.stringify(body) }),
    delete: (id) => request(`/agents/${id}`, { method: 'DELETE' }),
    chat: (id, body) => request(`/agents/${id}/chat`, { method: 'POST', body: JSON.stringify(body) }),
    chatWs: (id, message, conversationId, onChunk, onDone, onError) => {
      const proto = location.protocol === 'https:' ? 'wss' : 'ws';
      const ws = new WebSocket(`${proto}://${location.host}/api/v1/agents/${id}/chat/ws`);
      ws.onopen = () => ws.send(JSON.stringify({ message, conversation_id: conversationId, stream: true }));
      ws.onmessage = (e) => {
        const data = JSON.parse(e.data);
        if (data.error) onError(data.error);
        else if (data.chunk) onChunk(data.chunk);
        else if (data.conversation_id) onDone?.(data.conversation_id, null);
        else if (data.done) onDone?.(null, true);
      };
      ws.onerror = () => onError('WebSocket error');
      return ws;
    },
  },
  tools: {
    list: () => request('/tools'),
    create: (body) => request('/tools', { method: 'POST', body: JSON.stringify(body) }),
    delete: (id) => request(`/tools/${id}`, { method: 'DELETE' }),
    run: (id, args) => request(`/tools/${id}/run`, { method: 'POST', body: JSON.stringify({ args }) }),
  },
  chains: {
    list: () => request('/chains'),
    create: (body) => request('/chains', { method: 'POST', body: JSON.stringify(body) }),
    get: (id) => request(`/chains/${id}`),
    delete: (id) => request(`/chains/${id}`, { method: 'DELETE' }),
    run: (id, body) => request(`/chains/${id}/run`, { method: 'POST', body: JSON.stringify(body) }),
  },
  prompts: {
    list: () => request('/prompts'),
    create: (body) => request('/prompts', { method: 'POST', body: JSON.stringify(body) }),
    get: (id) => request(`/prompts/${id}`),
    delete: (id) => request(`/prompts/${id}`, { method: 'DELETE' }),
    render: (id, variables) => request(`/prompts/${id}/render`, { method: 'POST', body: JSON.stringify({ variables }) }),
  },
  conversations: {
    list: (agentId) => request(`/conversations${agentId ? `?agent_id=${agentId}` : ''}`),
    get: (id) => request(`/conversations/${id}`),
    delete: (id) => request(`/conversations/${id}`, { method: 'DELETE' }),
    messages: (id) => request(`/conversations/${id}/messages`),
  },
  collections: {
    list: () => request('/collections'),
    create: (body) => request('/collections', { method: 'POST', body: JSON.stringify(body) }),
    delete: (id) => request(`/collections/${id}`, { method: 'DELETE' }),
    documents: (id) => request(`/collections/${id}/documents`),
    addDocument: (id, body) => request(`/collections/${id}/documents`, { method: 'POST', body: JSON.stringify(body) }),
    index: (id) => request(`/collections/${id}/index`, { method: 'POST' }),
    query: (id, body) => request(`/collections/${id}/query`, { method: 'POST', body: JSON.stringify(body) }),
  },
  extract: (body) => request('/extract', { method: 'POST', body: JSON.stringify(body) }),
};
