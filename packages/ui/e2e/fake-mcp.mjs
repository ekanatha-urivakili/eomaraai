// A small tool server over stdio, for the tests.
import { createInterface } from 'node:readline';
for await (const line of createInterface({ input: process.stdin })) {
  const { id, method, params } = JSON.parse(line);
  if (id === undefined) continue;
  const result = method === 'initialize' ? { protocolVersion: params.protocolVersion, capabilities: { tools: {}, resources: {}, prompts: {} }, serverInfo: { name: 'notes', version: '1' } }
    : method === 'resources/list' ? { resources: [{ uri: 'note://1', name: 'First note' }] } : method === 'resources/templates/list' ? { resourceTemplates: [] }
    : method === 'prompts/list' ? { prompts: [{ name: 'tidy', description: 'Tidies notes', arguments: [{ name: 'topic', required: true }] }] }
    : method === 'prompts/get' ? { messages: [{ role: 'user', content: { type: 'text', text: 'Tidy the notes about ' + params.arguments.topic } }] }
    : method === 'tools/list' ? { tools: [{ name: 'find_note', description: 'Finds a note', inputSchema: { type: 'object' }, annotations: { readOnlyHint: true } }] } : { content: [{ type: 'text', text: 'none' }] };
  console.log(JSON.stringify({ jsonrpc: '2.0', id, result }));
}
