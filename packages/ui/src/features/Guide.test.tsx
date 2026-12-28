import { describe, expect, it, vi } from 'vitest';
import samples from '../api/samples.json';
import { AGENT_EXAMPLES, CATEGORIES, FAQ_ITEMS, GUIDE_ITEMS } from './guideData';

describe('Guide & FAQs coverage', () => {
  it('documents every built-in slash skill and all 13 agent roles with examples', () => {
    const allText = GUIDE_ITEMS.flatMap((g) => [g.title, g.summary, ...g.steps, ...g.examples.map((e) => e.text)]).join('\n');
    for (const { id } of samples.skills.skills) { // the list of the engine
      expect(allText, `missing skill ${id}`).toContain('/' + id + ' ');
    }
    for (const agent of ['engineer', 'github-engineer', 'code-reviewer', 'security-auditor', 'debugger', 'test-writer', 'refactorer', 'architect', 'explorer', 'doc-writer', 'sql-reviewer', 'devops-reviewer', 'researcher']) {
      expect(AGENT_EXAMPLES[agent], `missing example for ${agent}`).toBeTruthy();
      expect(GUIDE_ITEMS.some((g) => g.examples.some((e) => e.agent === agent)), `missing guide example for ${agent}`).toBe(true);
    }
  });

  it('covers Ollama, OpenAI, Claude, and key PWA/security FAQs', () => {
    expect(CATEGORIES.length).toBeGreaterThanOrEqual(8);
    expect(FAQ_ITEMS.length).toBeGreaterThanOrEqual(15);
    const faqText = FAQ_ITEMS.map((f) => `${f.q} ${f.a}`).join('\n').toLowerCase();
    for (const topic of ['ollama', 'openai', 'claude', 'tainted', 'approval', 'offline']) {
      expect(faqText, `missing FAQ topic ${topic}`).toContain(topic);
    }
  });

  it('explains project folders, and names nothing that this version does not have', () => {
    expect(new Set(FAQ_ITEMS.map((f) => f.id)).size).toBe(FAQ_ITEMS.length);
    for (const id of ['agents-folder', 'github-access', 'folder-macos-permission', 'folder-safety', 'password-reset']) expect(FAQ_ITEMS.find((f) => f.id === id), id).toBeTruthy();
    const steps = JSON.stringify([FAQ_ITEMS, GUIDE_ITEMS.map(({ steps, where, note }) => [steps, where, note])]).toLowerCase();
    for (const word of ['docker', 'host/', '.start.sh ', ':5210', 'cmd/', 'internal/', 'mailpit']) expect(steps, word).not.toContain(word);
  });

  it('answers what people look for first: voice commands, and pages that stay closed', () => {
    const find = (id: string) => FAQ_ITEMS.find((f) => f.id === id)!;
    expect(find('voice-control').q).toMatch(/voice commands/);
    expect(find('voice-control').steps!.join(' ')).toMatch(/Practise first.*microphone.*Keep listening.*Accessibility/s);
    expect(find('only-here').q).toContain('This works only on the computer where Eomara AI runs'); // the words of the engine
    expect(find('only-here').code).toBe('http://localhost:5310/app/');
  });

  it('gives every sidebar category content and clean ready-to-send chat prompts', () => {
    for (const cat of CATEGORIES) {
      if (cat.id === 'all' || cat.id === 'faq') continue;
      expect(GUIDE_ITEMS.some((item) => item.category === cat.id), `empty category ${cat.id}`).toBe(true);
    }
    const chatExamples = GUIDE_ITEMS.flatMap((g) => g.examples).filter((e) => e.kind === 'chat');
    expect(chatExamples.length).toBeGreaterThanOrEqual(15);
    for (const ex of chatExamples) {
      const sent = ex.prompt ?? ex.text;
      expect(sent.trim().length).toBeGreaterThan(0);
      expect(sent).not.toMatch(/^Attach\s+\S+,\s+then ask:/i);
    }
  });
});

describe('Model provider grouping and routing', () => {
  it('groups local Ollama models first, followed by sorted cloud providers, and routes /app/guide', async () => {
    const noop = () => {};
    vi.stubGlobal('location', { pathname: '/app/' });
    vi.stubGlobal('window', { addEventListener: noop, setTimeout, clearTimeout });
    vi.stubGlobal('localStorage', { getItem: () => null, setItem: noop });
    vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: noop }));

    const { groupModels, routeOf } = await import('../state/app');
    const models = {
      default: 'qwen3.5:4b',
      models: ['qwen3.5:4b', 'openai/gpt-6.2-sol', 'anthropic/claude-opus-5-6', 'llama3:8b'],
      installed: [
        { name: 'qwen3.5:4b', capabilities: ['completion', 'vision', 'thinking'] },
        { name: 'llama3:8b', capabilities: ['completion'] },
        { name: 'openai/gpt-6.2-sol', provider: 'OpenAI' },
        { name: 'anthropic/claude-opus-5-6', provider: 'Anthropic', capabilities: ['completion', 'vision', 'thinking'] },
      ],
      voice: false, images: false, video: false, image_models: [], style_match: '',
      photo_edit: { match: '', except: '' },
    };
    expect(groupModels(models)).toEqual([
      { provider: 'Local (Ollama)', models: ['qwen3.5:4b', 'llama3:8b'] },
      { provider: 'Anthropic', models: ['anthropic/claude-opus-5-6'] },
      { provider: 'OpenAI', models: ['openai/gpt-6.2-sol'] },
    ]);
    expect(routeOf('/app/guide')).toEqual({ tab: 'chats', page: 'guide' });
    expect(routeOf('/app/agents')).toEqual({ tab: 'code', page: 'agents' });
    vi.unstubAllGlobals();
  });
});
