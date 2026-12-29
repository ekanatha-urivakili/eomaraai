// Answers like Ollama, without a model. What the message says decides how the reply goes.
import { createServer } from 'node:http';

// A clip of 12 equal frames, as the video engine writes it for a GIF.
const JPEG = Buffer.from('/9j/4AAQSkZJRgABAQAASABIAAD/4QBMRXhpZgAATU0AKgAAAAgAAYdpAAQAAAABAAAAGgAAAAAAA6ABAAMAAAABAAEAAKACAAQAAAABAAAAEKADAAQAAAABAAAAEAAAAAD/7QA4UGhvdG9zaG9wIDMuMAA4QklNBAQAAAAAAAA4QklNBCUAAAAAABDUHYzZjwCyBOmACZjs+EJ+/8AAEQgAEAAQAwEiAAIRAQMRAf/EAB8AAAEFAQEBAQEBAAAAAAAAAAABAgMEBQYHCAkKC//EALUQAAIBAwMCBAMFBQQEAAABfQECAwAEEQUSITFBBhNRYQcicRQygZGhCCNCscEVUtHwJDNicoIJChYXGBkaJSYnKCkqNDU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6g4SFhoeIiYqSk5SVlpeYmZqio6Slpqeoqaqys7S1tre4ubrCw8TFxsfIycrS09TV1tfY2drh4uPk5ebn6Onq8fLz9PX29/j5+v/EAB8BAAMBAQEBAQEBAQEAAAAAAAABAgMEBQYHCAkKC//EALURAAIBAgQEAwQHBQQEAAECdwABAgMRBAUhMQYSQVEHYXETIjKBCBRCkaGxwQkjM1LwFWJy0QoWJDThJfEXGBkaJicoKSo1Njc4OTpDREVGR0hJSlNUVVZXWFlaY2RlZmdoaWpzdHV2d3h5eoKDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uLj5OXm5+jp6vLz9PX29/j5+v/bAEMAAgICAgICAwICAwUDAwMFBgUFBQUGCAYGBgYGCAoICAgICAgKCgoKCgoKCgwMDAwMDA4ODg4ODw8PDw8PDw8PD//bAEMBAgICBAQEBwQEBxALCQsQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEP/dAAQAAf/aAAwDAQACEQMRAD8A/Syiiiv5XP4rP//Z', 'base64');
const size = Buffer.alloc(4); size.writeUInt32LE(JPEG.length);
const AVI = Buffer.concat([Buffer.from('RIFF0000AVI LISTmovi'), ...Array(12).fill(Buffer.concat([Buffer.from('00dc'), size, JPEG, Buffer.alloc(JPEG.length % 2)]))]);
const pause = (ms) => new Promise((done) => setTimeout(done, ms));
// Buffer, as far as this app uses it. Its consent page agrees at once, and a post is only counted.
function buffer(req, res, raw, json) {
  const url = new URL(req.url, `http://${req.headers.host}`);
  if (url.pathname === '/buffer/reg') return json({ client_id: 'c1' });
  if (url.pathname === '/buffer/auth') { res.writeHead(302, { location: `${url.searchParams.get('redirect_uri')}?code=good&state=${encodeURIComponent(url.searchParams.get('state'))}` }); return res.end(); }
  if (url.pathname === '/buffer/token') return json({ access_token: 'a', refresh_token: 'r', token_type: 'Bearer', expires_in: 3600 });
  if (url.pathname !== '/buffer/mcp') return json({});
  const ask = JSON.parse(raw);
  const tool = { get_account: { organizations: [{ organizationId: 'o1', name: 'Mine' }] }, list_channels: [{ id: 'ig', name: 'me', displayName: 'My Instagram', service: 'instagram', type: 'business' }],
    upload_asset: { id: 'p1', upload: { url: `${url.origin}/buffer/up` } }, list_assets: { assets: [{ id: 'p1', status: 'ready' }] }, create_post: { id: 'post' } }[ask.params?.name];
  return json({ jsonrpc: '2.0', id: ask.id, result: tool ? { content: [{ type: 'text', text: JSON.stringify(tool) }] } : {} });
}
/** A tool server on the web that wants a sign-in. */
function tools(req, res, raw, json) {
  const url = new URL(req.url, `http://${req.headers.host}`), at = url.origin + '/tools';
  if (url.pathname.startsWith('/.well-known/oauth-protected-resource')) return json({ resource: at, authorization_servers: [url.origin] });
  if (url.pathname.startsWith('/.well-known/')) return json({ issuer: url.origin, authorization_endpoint: at + '/page', token_endpoint: at + '/token', registration_endpoint: at + '/reg', code_challenge_methods_supported: ['S256'] });
  if (url.pathname === '/tools/reg') return json({ client_id: 'c2' });
  if (url.pathname === '/tools/page') { res.writeHead(302, { location: `${url.searchParams.get('redirect_uri')}?code=good&state=${encodeURIComponent(url.searchParams.get('state'))}` }); return res.end(); }
  if (url.pathname === '/tools/token') return json({ access_token: 'tools-1', token_type: 'Bearer' });
  if (req.headers.authorization !== 'Bearer tools-1') { res.writeHead(401); return res.end(); }
  const ask = JSON.parse(raw || '{}');
  if (ask.id === undefined) { res.writeHead(202); return res.end(); }
  json({ jsonrpc: '2.0', id: ask.id, result: ask.method === 'initialize' ? { protocolVersion: ask.params.protocolVersion, capabilities: { tools: {} }, serverInfo: { name: 'web', version: '1' } } : { tools: [{ name: 'look_up', inputSchema: { type: 'object' } }] } });
}

createServer(async (req, res) => {
  let raw = '';
  for await (const part of req) raw += part;
  const json = (v) => { res.setHeader('Content-Type', 'application/json'); res.end(JSON.stringify(v)); };
  if (req.url.startsWith('/buffer/')) return buffer(req, res, raw, json);
  if (req.url.startsWith('/tools') || req.url.startsWith('/.well-known/')) return tools(req, res, raw, json);
  if (req.url === '/api/version') return json({ version: '0.0.0-fake' });
  if (req.url === '/api/tags') return json({ models: [{ name: 'fake:1b', capabilities: ['completion', 'thinking', 'vision', 'tools'] }, { name: 'other:1b', capabilities: ['completion'] }] });
  if (req.url === '/api/pull') { // half of it, a moment, the rest
    res.write('{"status":"pulling a","digest":"a","total":1000000000,"completed":500000000}\n'); await pause(1500);
    return res.end('{"status":"pulling a","digest":"a","total":1000000000,"completed":1000000000}\n{"status":"success"}\n');
  }
  if (req.url === '/api/ps') return json({ models: [{ name: 'fake:1b', context_length: 8192 }] });
  if (req.url === '/api/show') return json({ capabilities: /other:1b/.test(raw) ? ['completion'] : ['completion', 'thinking', 'vision', 'tools'], model_info: {} });
  // The picture engine: every picture is this one, and a prompt with "slow" takes a while, and "endless" longer than a test.
  const PNG = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==';
  if (req.url === '/sdcpp/v1/img_gen') return json({ id: `${/endless/.test(raw) ? Date.now() + 60000 : /slow/.test(raw) ? Date.now() + 2500 : 0}`, status: 'generating', progress: {} });
  if (req.url === '/sdcpp/v1/vid_gen') return json({ id: JSON.parse(raw).output_format, status: 'generating', progress: {} });
  if (/jobs\/(avi|webm)$/.test(req.url)) return json({ status: 'completed', result: { b64_json: (req.url.endsWith('avi') ? AVI : Buffer.from('1a45dfa300', 'hex')).toString('base64') } });
  if (req.url.startsWith('/sdcpp/v1/jobs/')) {
    return json(Date.now() < Number(req.url.split('/')[4]) ? { id: req.url.split('/')[4], status: 'generating', progress: { stage: 'sampling', pass: 1, completed: 1, total: 4 } }
      : { id: '0', status: 'completed', result: { images: [{ b64_json: PNG }] } });
  }
  if (req.url === '/v1/models') return json({ data: [{ id: 'gpt-fake' }] });
  if (req.url !== '/api/chat') return json({});
  const body = JSON.parse(raw);
  const asked = body.messages?.at(-1)?.content ?? '';
  const line = (message, more = {}) => res.write(JSON.stringify({ model: body.model, message: { role: 'assistant', content: '', ...message }, done: false, ...more }) + '\n');
  if (body.format?.properties?.pictures) { line({ content: JSON.stringify({ content: 'Eat well', style: 'Ink', description: 'Three ideas. #food', pictures: [1, 2].map((n) => ({ title: `Idea ${n}`, scene: `A bowl ${n}`, words: '', caption: `Point ${n}` })) }) }); line({}, { done: true, done_reason: 'stop' }); return res.end(); } // a new set
  if (body.format?.properties?.pages) { line({ content: JSON.stringify({ pages: Array.from({ length: Number(asked.match(/exactly (\d+)/)[1]) }, (_, i) => ({ title: `Slide idea ${i + 1}`, lines: ['One line', 'Two'] })) }) }); line({}, { done: true, done_reason: 'stop' }); return res.end(); } // a carousel
  if (body.format?.properties?.facts) { line({ content: JSON.stringify({ facts: [] }) }); line({}, { done: true, done_reason: 'stop' }); return res.end(); } // what to remember
  if (body.format?.properties?.phases) { // the plan of a document
    line({ content: JSON.stringify({ title: 'Shop platform', summary: 'Small services around one order log.', clients: [{ name: 'Web app', purpose: 'Shows the shop', technology: 'React' }], services: [{ name: 'Order API', purpose: 'Takes orders', technology: 'Rust' }], data: [{ name: 'Orders', purpose: 'Keeps orders', technology: 'PostgreSQL' }],
      flows: [{ name: 'Checkout', about: 'Buy a cart' }], phases: [{ name: 'Base', goal: 'It runs', weeks: 2 }, { name: 'Launch', goal: 'It sells', weeks: 3 }] }) });
    line({}, { done: true, done_reason: 'stop' }); return res.end();
  }
  if (body.format?.properties?.links) { // how the parts of the plan are connected
    line({ content: JSON.stringify({ links: [{ from: 'Web app', to: 'Order API', label: 'orders' }, { from: 'Order API', to: 'Orders', label: 'SQL' }] }) });
    line({}, { done: true, done_reason: 'stop' }); return res.end();
  }
  if (body.format?.properties?.relations) { // the tables of the data model
    const id = 'id uuid primary';
    line({ content: JSON.stringify({ tables: [{ name: 'Customer', columns: [id] }, { name: 'Order', columns: [id, 'customer_id uuid foreign'] }], relations: [{ from: 'Customer', to: 'Order', kind: 'one to many', label: 'places' }] }) });
    line({}, { done: true, done_reason: 'stop' }); return res.end();
  }
  const say = (v) => { line({ content: JSON.stringify(v) }); line({}, { done: true, done_reason: 'stop', eval_count: 5 }); return res.end(); };
  if (body.format?.properties?.steps) return say({ steps: [{ n: 1, kind: 'agent', title: 'Draft inspection', role: 'explorer', needs: [] }] });
  if (body.format?.properties?.tasks) return say({ goal_points: ['Both files are there'], tasks: ['one', 'two'].map((n, i) => ({ title: `write ${n}.txt: ${n}`, detail: `write ${n}.txt: ${n}`, role: 'engineer', needs: i ? [1] : [], paths: [`${n}.txt`], points: [`${n}.txt is there`], trouble: '' })) }); // the plan of a team
  if (body.format?.properties?.cases) return say({ points: Array.from({ length: body.format.properties.points.minItems }, (_, i) => ({ number: i + 1, state: /not good/.test(raw) ? 'unclear' : 'met', place: 'one.txt:1', why: 'It is there.', repair: '' })), cases: [] }); // the second look
  if (body.format?.properties?.findings?.items?.properties?.quote && /missing or weak tests/.test(raw) && /teh end/.test(raw)) { line({ content: 'No test covers <b>line 2</b>.' }); line({}, { done: true, done_reason: 'stop' }); return res.end(); } // a pass that answers in the wrong form
  if (body.format?.properties?.findings?.items?.properties?.quote) return say({ findings: /one question only: wrong logic/.test(raw) ? [{ path: 'notes.txt', line: 2, quote: 'teh end', severity: 'medium', title: 'Wrong word', claim: 'It says teh.', remedy: 'Write the.' }] : [] }); // a pass of a review
  if (body.format) { line({ content: JSON.stringify({ findings: [{ line: 2, end_line: 2, severity: 'medium', category: 'correctness', title: 'Wrong word', explanation: 'It says teh.', original: 'teh end', replacement: 'the end' }] }) }); line({}, { done: true, done_reason: 'stop' }); return res.end(); } // a code review
  if (!body.stream) return json({ model: body.model, message: { role: 'assistant', content: 'Fake title' }, done: true });
  const part = JSON.stringify(body.messages).match(/write only (?:the part \\"([^"\\]+)|about the flow \\"([^"\\]+))/i);
  const slow = /slow/.test(asked);
  const text = part ? (/Checkout/.test(part[0]) ? '```mermaid\nsequenceDiagram\n  actor U as Customer\n  participant A as Order API\n  U->>A: POST /orders\n  A-->>U: 201\n```\n\nStep 1 creates the order.' : `About ${part[1]}.`)
    : /Passages from the person/.test(raw) ? 'Refunds are paid within 14 days [1].\n\nThey cost 99 euros [1].'
    : /what do you know/.test(asked) ? 'All I got: ' + body.messages.map((m) => m.content + (m.images ? ` (${m.images.length} picture)` : '')).join(' / ').replace(/[<>*`]/g, '')
    : /sketch/.test(asked) ? '```mermaid\nflowchart TB\n  api[API] --> db[(Orders)]\n```'
    : /drawing/.test(asked) ? 'Here:\n\n```mermaid\nflowchart TB\n  subgraph data["Data"]\n    db[("Orders")]\n  end\n  api["API (v2)"] -->|"SQL"| db\n  x["<img src=x onerror=alert(1)>"] --> api\n```\n\nAnd:\n\n```mermaid\nnothing known\n```\n\nDone.'
    : /markup/.test(asked) ? 'Before <img src=x onerror="document.title=\'hacked\'"> and [link](javascript:alert`1`) after'
    : /long|slow/.test(asked) ? Array.from({ length: 60 }, (_, i) => `Line ${i + 1} of the reply.`).join('\n\n') : `Reply from **${body.model}** with \`code\`.`;
  if (body.tools?.some((t) => t.function.name === 'open_app')) { // Pilot on the practice computer: writes a note and sends a mail
    const all = body.messages.map((m) => m.content).join('\n');
    if (/Think about it/.test(all)) { // slow, so that somebody can say more meanwhile
      const blue = /in blue/.test(all);
      for (const word of (blue ? 'It is blue now.' : 'I am still thinking about what to do here.').split(/(?<= )/)) { line({ content: word }); await pause(blue ? 20 : 300); if (res.destroyed) return; }
      line({}, { done: true, done_reason: 'stop', eval_count: 5 });
      return res.end();
    }
    const mail = /mail/i.test(body.messages.find((m) => /^(Write|Send)/.test(m.content))?.content ?? '');
    const steps = mail ? [['open_app', { name: 'Mail' }], ['type_text', { element: 1, text: 'ann@example.org' }], ['press', { element: 4 }]] : [['open_app', { name: 'Notes' }], ['type_text', { element: 3, text: 'Buy milk' }], ['press', { element: 4 }]];
    const next = steps[body.messages.filter((m) => m.role === 'tool').length];
    line(next ? { tool_calls: [{ function: { name: next[0], arguments: next[1] } }] } : { content: mail ? 'The mail is not sent, because you said no.' : 'The note is written and saved.' });
    line({}, { done: true, done_reason: 'stop', eval_count: 5 });
    return res.end();
  }
  if (body.tools) { // an agent: its goal says what to do, and its answer repeats what the tool said
    const all = body.messages.map((m) => m.content).join('\n');
    if (/greeting in the right language/.test(all)) { // plans, asks, takes a correction, and suggests a note
      const n = body.messages.filter((m) => m.role === 'tool').length, words = all.match(/The person answers: (.+)/)?.[1] ?? 'none';
      const plan = (a, b) => ({ name: 'update_plan', arguments: { steps: [{ text: 'Find out the language', state: a }, { text: 'Write the greeting', state: b }] } });
      const file = (path) => ({ name: 'write_file', arguments: { path, content: `Hello in ${words}\n` } });
      const next = [plan('doing', 'todo'), { name: 'ask_person', arguments: { question: 'Which language should it be?', options: ['English', 'Telugu'] } }, file('wrong.txt'), file('greeting.txt'), { name: 'remember', arguments: { text: `Greetings in this project are in ${words}` } }, plan('done', 'done')][n];
      if (n === 5) await pause(1500); // so that somebody can say something meanwhile
      if (n >= 6 || !next) line({ content: `The greeting is written. You also said: ${all.match(/something else:\n(.+)/)?.[1] ?? 'nothing'}` });
      else line({ tool_calls: [{ function: next }] });
      line({}, { done: true, done_reason: 'stop', eval_count: 5, prompt_eval_count: 1000 });
      return res.end();
    }
    const goal = all.match(/(read|write|publish) (\S+\.txt)(?:: (.*))?/);
    const done = body.messages.filter((m) => m.role === 'tool').length;
    if (goal?.[1] === 'publish' && done < 4) line({ content: `Part ${done + 1} of 4.`, tool_calls: [{ function: [ // to a branch and a pull request
      { name: 'write_file', arguments: { path: goal[2], content: goal[3] + '\n' } }, { name: 'git_commit', arguments: { message: 'docs: add ' + goal[2], paths: [goal[2]], branch: 'add-notes' } },
      { name: 'git_push', arguments: {} }, { name: 'github_open_pr', arguments: { title: 'Add ' + goal[2], body: 'What it is for.' } }][done] }] });
    else if (body.messages.at(-1).role === 'tool' || !goal) line({ content: 'The tool said: ' + asked });
    else line({ tool_calls: [{ function: goal[1] === 'read' ? { name: 'read_file', arguments: { path: goal[2] } } : { name: 'write_file', arguments: { path: goal[2], content: goal[3] + '\nsecond line' } } }] });
    line({}, { done: true, done_reason: 'stop', eval_count: 5 });
    return res.end();
  }
  if (body.think) line({ thinking: 'Let me think.' });
  for (const word of text.split(/(?<= |\n)/)) { line({ content: word }); if (slow) await pause(40); if (res.destroyed) return; }
  line({}, { done: true, done_reason: 'stop', eval_count: 12, total_duration: 5e8 });
  res.end();
}).listen(Number(process.argv[2] ?? 11434), '127.0.0.1');
