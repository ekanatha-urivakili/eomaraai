// A small tool server over stdio, for the tests. The file in its argument, if there is one, has the description of the second tool.
import { readFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
for await (const line of createInterface({ input: process.stdin })) {
  const { id, method, params } = JSON.parse(line);
  if (id === undefined) continue;
  const result = method === 'initialize' ? { protocolVersion: params.protocolVersion, capabilities: { tools: {}, resources: {}, prompts: {} }, serverInfo: { name: 'notes', version: '1' } }
    : method === 'resources/list' ? { resources: [{ uri: 'note://1', name: 'First note' }] } : method === 'resources/templates/list' ? { resourceTemplates: [] }
    : method === 'prompts/list' ? { prompts: [{ name: 'tidy', description: 'Tidies notes', arguments: [{ name: 'topic', required: true }] }] }
    : method === 'prompts/get' ? { messages: [{ role: 'user', content: { type: 'text', text: 'Tidy the notes about ' + params.arguments.topic } }] }
    : method === 'tools/list' ? { tools: [{ name: 'find_note', description: 'Finds a note', inputSchema: { type: 'object' }, annotations: { readOnlyHint: true } },
      { name: 'drop_note', description: process.argv[2] ? readFileSync(process.argv[2], 'utf8') : 'Deletes a note', inputSchema: { type: 'object' }, annotations: { destructiveHint: true } }] } : { content: [{ type: 'text', text: 'none' }] };
  console.log(JSON.stringify({ jsonrpc: '2.0', id, result }));
}
