export type GuideCategory = 'models' | 'chat' | 'skills' | 'agents' | 'create' | 'tools' | 'security';

export interface GuideExample {
  label: string;
  text: string;
  /** Optional ready-to-send prompt text when `text` includes extra instructions (e.g. "Attach file, then ask: ..."). */
  prompt?: string;
  kind: 'chat' | 'agent' | 'shell' | 'config';
  agent?: string;
}

export interface GuideItem {
  id: string;
  category: GuideCategory;
  title: string;
  summary: string;
  where: string;
  steps: string[];
  examples: GuideExample[];
  note?: string;
}

export interface FAQItem {
  id: string;
  q: string;
  a: string;
  /** Shown as a numbered list below the answer. */
  steps?: string[];
  /** Commands for the Mac, with a button to copy them. */
  code?: string;
  tags: string[];
}

export const AGENT_EXAMPLES: Record<string, string> = {
  engineer: 'Add a helper function to validate non-empty configuration fields and update its unit tests.',
  'github-engineer': 'Look at the working style of this repository first. Then fix the typing errors in the README on a new branch, commit, push, and open a pull request.',
  'code-reviewer': 'Review the main module for logic bugs, race conditions, or missed edge cases.',
  'security-auditor': 'Audit this project for broken access control, path traversal, SSRF, or secret leaks.',
  debugger: 'Trace how errors travel through this project and name one place where an error gets lost.',
  'test-writer': 'Write focused unit tests covering boundary and error paths, in the way the other tests here are written, and run them.',
  refactorer: 'Simplify duplicated request validation helpers without changing behavior.',
  architect: 'Explain the main parts of this project, how they depend on each other, and weigh the trade-offs.',
  explorer: 'Where are sign-in and sessions implemented? Cite exact file:line paths.',
  'doc-writer': 'Summarize every HTTP API endpoint of this project in a clean reference.',
  'sql-reviewer': 'Review migrations/ for missing indexes, unsafe locks, or cascading delete issues.',
  'devops-reviewer': 'Review the build and deployment files for missing limits and secrets.',
  researcher: 'Fetch https://ollama.com/library/qwen3.5 and summarize its context length and capabilities.',
};

export const CATEGORIES: { id: 'all' | GuideCategory | 'faq'; label: string }[] = [
  { id: 'all', label: 'All' },
  { id: 'models', label: 'Ollama & API Keys' },
  { id: 'chat', label: 'Chat & Files' },
  { id: 'skills', label: 'Slash Skills' },
  { id: 'agents', label: '13 AI Agents' },
  { id: 'create', label: 'Create' },
  { id: 'tools', label: 'Space, Tools & More' },
  { id: 'security', label: 'Security & PWA' },
  { id: 'faq', label: 'FAQs' },
];

export const GUIDE_ITEMS: GuideItem[] = [
  {
    id: 'local-ollama',
    category: 'models',
    title: 'Local models with Ollama (100% private)',
    summary: 'Run chats, document analysis, vision, and all 13 agents completely offline on your Mac with zero API cost.',
    where: 'Model menu in Chat & Agents · Default on Mac',
    steps: [
      'Install Ollama natively on macOS and pull a model (for example qwen3.5:4b, which supports chat, vision, and thinking).',
      'Start the engine with ./start.sh and open http://localhost:5310/app/.',
      'Pick any model without a provider prefix in the model menu — your prompts and files never leave your Mac.',
    ],
    examples: [
      { label: 'Pull default model & start locally', kind: 'shell', text: 'ollama pull qwen3.5:4b\n./start.sh' },
      { label: 'Test local chat', kind: 'chat', text: 'Summarize the trade-offs between PostgreSQL JSONB and normalized columns in 5 bullets.' },
    ],
  },
  {
    id: 'optional-models',
    category: 'models',
    title: 'Gemma and MedGemma as optional models, and what to do when the Mac gets slow',
    summary: 'gemma4:12b, gemma4:26b, medgemma2:e4b and medgemma2:26b appear by themselves once Ollama has them. Each can be switched off without deleting it.',
    where: 'More, Models and keys',
    steps: [
      'Pull a model with Ollama, or download it in the app. A model that is larger than your memory starts switched off.',
      'Use the switch beside a model to turn it on or off. A model that is off stays on the disk, and nothing uses it.',
      'Press Free memory to take models out of memory at once. A large model leaves by itself two minutes after its last answer.',
      'Delete a model with the button in the same list when you no longer want it.',
    ],
    examples: [
      { label: 'Switch a model off', kind: 'shell', text: 'eomara models off gemma4:12b' },
      { label: 'Free the memory now', kind: 'shell', text: 'eomara models free' },
    ],
    note: 'With 16 GB, qwen3.5:4b is the comfortable choice and gemma4:12b works when other large apps are closed. The 26b models need more memory than that. MedGemma does not replace a doctor.',
  },
  {
    id: 'cloud-keys',
    category: 'models',
    title: 'Claude (Anthropic), OpenAI and Gemini with your API keys',
    summary: 'Use cloud models beside Ollama, or without it, in chats, slash skills, agents and code reviews.',
    where: 'More → Models and keys',
    steps: [
      'Open More → Models and keys, paste the key of your provider, and press Save and check. The key is stored encrypted on this Mac and is never shown again.',
      'Or put ANTHROPIC_API_KEY, OPENAI_API_KEY or GEMINI_API_KEY into ~/.local/share/eomara/keys.env and start the engine again. A key from there wins.',
      'Pick a model that starts with anthropic/, openai/ or gemini/ in the model menu. The app shows which provider receives the request.',
      'Agents and reviews may use a cloud model in a folder only after you allow that for the folder.',
    ],
    examples: [
      { label: 'Store a key from the Terminal', kind: 'shell', text: 'pbpaste | ./target/release/eomara key anthropic' },
      { label: 'Compare a local and a cloud answer', kind: 'config', text: 'Ask a question with qwen3.5:4b, press Answer again, and choose an anthropic/ or openai/ model. Switch between both answers with < 1/2 >.' },
    ],
    note: 'A key never switches local chats to the cloud. Set a monthly spending limit in the console of your provider. Google may use what you send to Gemini without a paid plan to improve its products.',
  },
  {
    id: 'chat-streaming',
    category: 'chat',
    title: 'Streaming chat, thinking, branching & model comparison',
    summary: 'Real-time SSE streaming that survives page reloads, optional reasoning trace, message editing, version switching, and model-to-model regeneration.',
    where: 'Chats tab',
    steps: [
      'Pick an Ollama, OpenAI, or Claude model beside the message box, and High effort when the model should think first.',
      'Send your prompt. You can press Stop at any time, reload the page mid-stream, or switch tabs without losing the reply.',
      'Click Answer again on any assistant message to try another model (for example compare local qwen3.5:4b vs anthropic/claude-opus-5-6) and flip between versions with < 1/2 >.',
      'Edit any earlier user message to branch the conversation without deleting previous replies, or delete a single message cleanly.',
    ],
    examples: [
      { label: 'A hard question, with High effort', kind: 'chat', text: 'Design a rate-limiter for a multi-tenant Go HTTP gateway. Compare token bucket vs sliding window in Redis and list failure modes.' },
    ],
  },
  {
    id: 'effort',
    category: 'chat',
    title: 'Effort: how much work a model puts into an answer',
    summary: 'Low, Medium, High, Extra or Max. Higher is more thorough, and takes longer.',
    where: 'Menu beside the message box → Effort · Settings → Models and effort',
    steps: [
      'Open the menu beside the message box, press Effort, and choose a level. It stays until you change it, on all your devices.',
      'A model shows only the levels that it has. Many local models can only think or not think: there, High lets them think first.',
      'The line below an answer says which level was used. Answer again offers the next one.',
      'Settings → Models and effort sets one each for coding, reviews, thinking and design. Agents also get fewer or more steps.',
    ],
    examples: [
      { label: 'High as the default, in the Terminal', kind: 'shell', text: './target/release/eomara effort high' },
      { label: 'One hard question', kind: 'chat', text: 'Two services write to the same table. Which races can happen, and what is the smallest change that prevents each of them?' },
    ],
    note: 'With a cloud model, a higher level also costs more tokens.',
  },
  {
    id: 'attachments-vision',
    category: 'chat',
    title: 'PDF, Word (.docx), code & image attachments',
    summary: 'Attach up to 5 documents (PDF, DOCX, TXT, MD, CSV, JSON, code) and up to 4 images per message. Text is read from them on your Mac.',
    where: 'Plus (+) button, drag-and-drop, or paste in Chat',
    steps: [
      'Click + (or drag/paste) to attach PDFs (up to 10 MB), Word files, plain text/code (up to 1 MB), or PNG/JPEG/WebP photos.',
      'If a long document or chat exceeds the model context window, the app reports exactly which pages or excerpts were included rather than cutting silently.',
      'For images, pick a vision-capable model (such as local qwen3.5:4b, Claude, or OpenAI).',
    ],
    examples: [
      {
        label: 'Analyze an attached PDF or contract',
        kind: 'chat',
        text: 'Attach report.pdf, then ask: List all action items, owners, and deadlines mentioned in this document. If any deadline is missing, say so.',
        prompt: 'List all action items, owners, and deadlines mentioned in this document. If any deadline is missing, say so.',
      },
      {
        label: 'Inspect an attached UI screenshot or architecture diagram',
        kind: 'chat',
        text: 'Attach screenshot.png, then ask: Explain every component shown in this diagram and highlight potential single points of failure.',
        prompt: 'Explain every component shown in this diagram and highlight potential single points of failure.',
      },
    ],
  },
  {
    id: 'search-share-temp',
    category: 'chat',
    title: 'Full-text search, pin, archive, temporary chats & share links',
    summary: 'Find past answers across all chats, pin key threads, run off-the-record temporary chats, or freeze a read-only public share link.',
    where: 'Chats list & Chat options menu (⋯)',
    steps: [
      'Use the Search box in Chats to run a full-text search across every saved message.',
      'Open the chat menu (⋯) to Rename, Pin to top, Archive, Delete, or Share a frozen read-only snapshot link (revokable any time).',
      'Archived chats are at the end of the chat list. Open one to read it, or press Restore.',
      'In an empty new chat, press the ghost icon for a Temporary chat. It is not saved, and it is gone when you leave it. A cloud model still receives the messages.',
    ],
    examples: [
      { label: 'Search past technical decisions', kind: 'config', text: 'In the Chats search bar, type: postgres migration OR passkey' },
    ],
  },
  {
    id: 'diagrams',
    category: 'skills',
    title: 'Architecture designs and diagrams (/architecture, /diagram)',
    summary: 'Describe a system and get a draw.io diagram in the chat, with the parts, the main request, decisions and risks. Mermaid in any reply is drawn too.',
    where: 'Chat composer',
    steps: [
      'Type /architecture and describe the system: who uses it, and what it has to do.',
      'Ask for changes in plain words, such as "add a cache in front of the database". You get the complete new diagram.',
      'Press Edit above a diagram to move, rename, add and connect shapes with the drawing surface of draw.io. Save puts it back into the chat.',
      'Click the picture to enlarge it. Show text shows the source, and draw.io saves a file that draw.io can open and edit.',
      'Use /diagram for a flowchart, sequence, data model, states, classes, Gantt chart or mind map.',
    ],
    examples: [
      { label: 'Design a system', kind: 'chat', text: '/architecture a food delivery app with a web app, orders, payments and courier tracking' },
      { label: 'Draw a sequence', kind: 'chat', text: '/diagram a sequence of a login with a one-time code' },
      { label: 'Draw a data model', kind: 'chat', text: '/diagram an ER diagram for a library with books, members and loans' },
      { label: '/api-design example', kind: 'chat', text: '/api-design a booking API for meeting rooms' },
      { label: '/adr example', kind: 'chat', text: '/adr use PostgreSQL or MongoDB for orders; two developers, reports matter' },
      { label: '/threat-model example', kind: 'chat', text: '/threat-model a page where customers upload invoices as PDF' },
    ],
    note: 'Diagrams are drawn on your own machine, by the open source viewer of draw.io. A small local model can place an arrow wrongly, so read a diagram before you rely on it.',
  },
  {
    id: 'design-doc',
    category: 'skills',
    title: 'A whole architecture document: HLD, LLD, phases (/design-doc)',
    summary: 'Ask for the architecture of a system and get a document with numbered sequence diagrams, data model, APIs and phases in detail. It opens beside the chat and can be saved as .md or PDF.',
    where: 'Chat composer',
    steps: [
      'Type /design-doc and describe the system, or ask in your own words for an architecture with HLD, LLD and phases.',
      'Read along in the preview at the side. On a phone, press Preview in the card. Markdown shows the source.',
      'Press Edit above a diagram to change it. The document keeps the change.',
      'Press Save .md or Save PDF. The diagrams are pictures in the PDF.',
    ],
    examples: [
      { label: 'Design an e-commerce platform', kind: 'chat', text: 'Create the architecture for an e-commerce platform with HLD, LLD in sequence diagrams with mermaid numbering, and phasewise implementation details in depth' },
      { label: '/design-doc example', kind: 'chat', text: '/design-doc a clinic booking system with reminders and payments' },
      { label: 'In the terminal', kind: 'shell', text: 'eomara design "a clinic booking system" --save design.md' },
    ],
    note: 'With a model on this computer it is written part by part and takes some minutes. Dates and numbers in it are suggestions, so check them.',
  },
  {
    id: 'memory',
    category: 'chat',
    title: 'Memory: facts about you, and your earlier chats (/remember)',
    summary: 'Tell the app something once. It uses it in later chats, and looks into earlier chats when a question is about them.',
    where: 'More, Memory',
    steps: [
      'Type /remember and what to keep, or say "remember that ...". Things you say about yourself are kept, too.',
      'Ask about something from another chat, for example: what did we decide about the staging server? The note below the reply names the chats that were used.',
      'More, Memory lists every entry. Change or delete one there, or switch it all off.',
    ],
    examples: [
      { label: '/remember example', kind: 'chat', text: '/remember I work with Rust and PostgreSQL, and I like answers with code first' },
      { label: 'In the terminal', kind: 'shell', text: 'eomara memory list' },
    ],
    note: 'It stays on your Mac. Cloud models get nothing of it until you allow that. Temporary chats neither read nor save it.',
  },
  {
    id: 'knowledge',
    category: 'chat',
    title: 'Knowledge: answers from your own documents, with sources',
    summary: 'Put documents and folders into a collection, and let a chat answer from it. Each statement gets the number of the passage it comes from, and the app compares the answer with those passages.',
    where: 'More → Knowledge, or the book button beside the message box',
    steps: [
      'Create a collection under More → Knowledge, and add files, a text, or a folder that agents may use.',
      'Choose it with the book button beside the message box, or press Ask about it.',
      'Press a number in the answer to read the passage. A warning below names statements that are not fully in the sources.',
      'With “Only from these documents”, the app says so when nothing fits, and asks no model.',
      'To find by meaning and not only by words, get a model such as embeddinggemma under Models and keys.',
    ],
    examples: [
      { label: 'Question to a collection', text: 'Which costs does our travel policy pay, and what is the limit for a hotel?', kind: 'chat' },
      { label: 'In the terminal', text: 'eomara knowledge create Handbook\neomara knowledge add Handbook ./handbook.pdf\neomara knowledge ask Handbook "When do refunds arrive?"', kind: 'shell' },
      { label: 'For LangGraph and other AI apps', text: 'eomara mcp-serve --knowledge Handbook', kind: 'shell' },
    ],
    note: 'The comparison looks at words and numbers and does not understand meaning. Open the source when it matters. Cloud models get nothing from a collection until you allow it there.',
  },
  {
    id: 'pilot',
    category: 'tools',
    title: 'Pilot: control your computer by voice or text',
    summary: 'Pilot opens apps, presses buttons and writes for you, one step at a time, from a typed or spoken request. It is off until you switch it on, and it asks before everything that cannot be taken back.',
    where: 'Pilot in the sidebar or under More, at the computer where Eomara AI runs. Its choices are under Settings → Pilot',
    steps: [
      'Press Practise first: the practice computer has pretend apps, so nothing real happens.',
      'Then switch Practice computer off. On a Mac, allow the app that runs Eomara AI under System Settings → Privacy & Security → Accessibility, and start Eomara AI again.',
      'Type a request, or press the microphone and say it. “Open Notes” and “Press Save” need no model.',
      'Answer its questions. Sending, deleting, paying and accepting need a press of the button. A spoken yes is not enough for them.',
      'Under Settings → Pilot, choose whether apps and websites that you name open without asking, or ask first.',
      'Say stop, or press Stop. A bar on every page has the button too, and so has a phone that is signed in.',
    ],
    examples: [
      { label: 'Say or type on the Pilot page', text: 'Open Notes, write a shopping list with milk and bread, and save it', kind: 'config' },
      { label: 'In the terminal', text: 'eomara pilot on --practice\neomara pilot do "Open Notes and write Buy milk"', kind: 'shell' },
      { label: 'Voice input on a Mac, about 0.2 GB', text: 'bash scripts/engines.sh voice', kind: 'shell' },
    ],
    note: 'It can open terminals, code editors, password managers and settings when you say just that, but never works in them. Password fields stay closed. For requests with several steps choose a larger model, such as gemma4:12b. On a Mac, opening real apps and websites was tried. Working in them was tried only on Linux.',
  },
  {
    id: 'recall',
    category: 'chat',
    title: 'Look up earlier messages in a long chat (/recall)',
    summary: 'When a chat no longer fits the context of the model, the older messages are searched, and the parts that match your question are given to it again.',
    where: 'Any saved or temporary chat',
    steps: [
      'Just ask, for example: what did I say about the staging server above?',
      'Or type /recall and a few words of what you look for.',
      'The note below a reply says how many earlier messages were looked up, and how many were left out.',
    ],
    examples: [{ label: '/recall example', kind: 'chat', text: '/recall which port did we choose for the staging server?' }],
    note: '/recall searches the open chat. Other chats are looked at when More, Memory allows it.',
  },
  {
    id: 'skills-code',
    category: 'skills',
    title: 'Code slash commands (/code-review, /debug, /sql, /commit-message and more)',
    summary: 'Type / in Chat to apply strict, grounded engineering prompts that never alter the cached system prefix.',
    where: 'The message box of a chat',
    steps: [
      'Type / in the message box and pick a skill with arrow keys or tap.',
      'Paste code, a diff, an error traceback, or attach a source file right after the command.',
      'Every skill instructs the model to cite exact lines and state clearly when required context is missing.',
    ],
    examples: [
      { label: '/code-review example', kind: 'chat', text: '/code-review func getUser(db *sql.DB, id string) (*User, error) { row := db.QueryRow("SELECT name FROM users WHERE id = " + id); var u User; _ = row.Scan(&u.Name); return &u, nil }' },
      { label: '/security-review example', kind: 'chat', text: '/security-review app.get("/download", (req, res) => res.sendFile("/var/data/" + req.query.file));' },
      { label: '/debug example', kind: 'chat', text: '/debug panic: assignment to entry in nil map\n\nvar cache map[string]string\nfunc put(k, v string) { cache[k] = v }' },
      { label: '/write-tests example', kind: 'chat', text: '/write-tests func clamp(n, lo, hi int) int { if n < lo { return lo }; if n > hi { return hi }; return n }' },
      { label: '/explain-code example', kind: 'chat', text: '/explain-code const debounced = (fn, ms) => { let t; return (...a) => { clearTimeout(t); t = setTimeout(() => fn(...a), ms); }; };' },
      { label: '/sql example', kind: 'chat', text: '/sql orders(id, customer_id, total, created_at): the five best customers of each month' },
      { label: '/regex example', kind: 'chat', text: '/regex match 2026-12-23 but not 2026-13-01' },
      { label: '/commit-message example', kind: 'chat', text: '/commit-message\n-  timeout: 5000\n+  timeout: 10000 // slow networks' },
      { label: '/pull-request example', kind: 'chat', text: '/pull-request Adds a retry with backoff to the payment client and a test for it.' },
      { label: '/document-code example', kind: 'chat', text: '/document-code func clamp(n, lo, hi int) int { return max(lo, min(n, hi)) }' },
      { label: '/refactor example', kind: 'chat', text: '/refactor if (role === "admin" || role === "owner") { if (active === true) { return true; } else { return false; } } else { return false; }' },
    ],
  },
  {
    id: 'skills-writing',
    category: 'skills',
    title: 'Writing, planning & learning slash commands (/summarize, /email, /compare, /quiz and more)',
    summary: 'Fast, structured single-turn workflows for documents, clear prose, translations, and step-by-step plans.',
    where: 'The message box of a chat',
    steps: [
      'Type / and pick a command, then add your text, or attach a file for /summarize.',
      'Works identically with local Ollama models and OpenAI / Claude API keys.',
    ],
    examples: [
      { label: '/summarize example', kind: 'chat', text: '/summarize Attach meeting-notes.pdf or paste notes to extract the main takeaway, up to 5 key bullets, and open questions.' },
      { label: '/rewrite example', kind: 'chat', text: '/rewrite In order to facilitate the onboarding of new team members in a timely fashion, we are going to be scheduling a meeting next week.' },
      { label: '/translate example', kind: 'chat', text: '/translate Spanish: Your workspace edits always wait for your explicit approval before touching any file.' },
      { label: '/plan example', kind: 'chat', text: '/plan Migrate a single-region PostgreSQL app to zero-downtime schema migrations over 2 weeks.' },
      { label: '/user-stories example', kind: 'chat', text: '/user-stories customers can save a cart and return to it later' },
      { label: '/compare example', kind: 'chat', text: '/compare Redis, NATS or PostgreSQL as a job queue; one server, 100 jobs a minute' },
      { label: '/brainstorm example', kind: 'chat', text: '/brainstorm names for a running club in Lisbon' },
      { label: '/email example', kind: 'chat', text: '/email to a supplier: the delivery is two weeks late, ask for a date' },
      { label: '/meeting-notes example', kind: 'chat', text: '/meeting-notes Ana: we ship on Friday. Ben: I test the export until Thursday. Who tells support? Open.' },
      { label: '/proofread example', kind: 'chat', text: '/proofread Their are three thing we needs to discus.' },
      { label: '/explain example', kind: 'chat', text: '/explain how a passkey works' },
      { label: '/quiz example', kind: 'chat', text: '/quiz the water cycle, 5 questions' },
    ],
  },
  {
    id: 'agents-read',
    category: 'agents',
    title: 'Agents that only read (code-reviewer, security-auditor, debugger, architect, explorer, sql-reviewer, devops-reviewer)',
    summary: 'They look through a project folder that you allowed, step by step, with Ollama, Claude, OpenAI or Gemini.',
    where: 'Agents tab, or eomara ask in the Terminal',
    steps: [
      'Allow a folder in Space → Project folders. Cloud models may read it only if you choose that too.',
      'Open the Agents tab, pick a role, a model and the folder, and describe the goal.',
      'Watch each step. Reading runs by itself. Files with passwords and keys, such as .env, stay closed.',
      'For a large question, an agent can ask up to three other agents. These only read, and each sees only its own question.',
    ],
    examples: [
      { label: 'Code Reviewer', kind: 'agent', agent: 'code-reviewer', text: 'Review the error handling of this project and name the three most important problems.' },
      { label: 'Security Auditor', kind: 'agent', agent: 'security-auditor', text: 'Look for injection, path traversal and missing access checks.' },
      { label: 'Software Architect', kind: 'agent', agent: 'architect', text: 'Explain the parts of this project and how a request passes through them.' },
      { label: 'Debugger', kind: 'agent', agent: 'debugger', text: 'A cancelled request sometimes leaves its job running. Find the cause.' },
      { label: 'Database Reviewer', kind: 'agent', agent: 'sql-reviewer', text: 'Review the migrations and queries for missing indexes and unsafe locks.' },
      { label: 'DevOps Reviewer', kind: 'agent', agent: 'devops-reviewer', text: 'Check the build and deployment files for missing limits and secrets.' },
      { label: 'Codebase Explorer', kind: 'agent', agent: 'explorer', text: 'Where is the configuration read? Give file and line.' },
      { label: 'From the Terminal', kind: 'shell', text: './target/release/eomara folder add .\n./target/release/eomara ask "Where is the configuration read?"' },
    ],
  },
  {
    id: 'agents-write-web',
    category: 'agents',
    title: 'Agents that change things, with your approval (engineer, test-writer, refactorer, doc-writer, researcher)',
    summary: 'Ask first, Accept edits or Plan first. Commands and web requests always wait for you, with the exact content.',
    where: 'Agents tab, or eomara ask in the Terminal',
    steps: [
      'Pick a role such as engineer, and a folder that is set to Read and change.',
      'Ask first pauses at each change and shows the difference. Accept edits writes files without asking. Plan first only reads, and you can edit the plan before it is carried out.',
      'Tick Work in a separate copy to keep your folder as it is, and take the changes when they are good. When a task has ended, write the next step below it.',
      'On a Mac, commands run in a sandbox without network, and can write only inside the folder. Windows has no such sandbox.',
      'Undo any approved change in More → Code review → Changes you can undo.',
    ],
    examples: [
      { label: 'Software Engineer', kind: 'agent', agent: 'engineer', text: 'Fix the wrong total in the cart: it must multiply price by quantity.' },
      { label: 'Refactorer', kind: 'agent', agent: 'refactorer', text: 'Simplify the repeated error handling and keep the behavior the same.' },
      { label: 'Documentation Writer', kind: 'agent', agent: 'doc-writer', text: 'Document every environment variable that the project reads.' },
      { label: 'Test Writer', kind: 'agent', agent: 'test-writer', text: 'Write tests for the edge cases of the date parser.' },
      { label: 'Web Researcher', kind: 'agent', agent: 'researcher', text: 'Fetch https://ollama.com/library/qwen3.5 and summarize its sizes.' },
    ],
    note: 'Allowed tools, limits for steps and time, and the closed secret files are enforced by the engine, not by the prompt.',
  },
  {
    id: 'workflow',
    category: 'agents',
    title: 'Plan, work, check: large tasks with three agents',
    summary: 'One agent plans, the one you chose works, and another checks the changes before you get the answer.',
    where: 'Agents → Plan, work, check · Settings → Code',
    steps: [
      'Choose an agent that may change files, describe the task, and tick Plan, work, check.',
      'The first agent reads the folder and makes a plan. You find it among the steps.',
      'Yours does the work. It asks you as the mode says, for example Ask first or Auto.',
      'When files changed, a third agent reads them and lists what is wrong. Yours corrects it and answers.',
    ],
    examples: [
      { label: 'Large task', kind: 'agent', agent: 'engineer', text: 'Add discounts in percent to the invoices, refuse numbers that make no sense, and write tests for the edges.' },
      { label: 'In the Terminal', kind: 'shell', text: './target/release/eomara ask --agent engineer --effort high --workflow "Add a dark theme"' },
    ],
    note: 'It takes about three times as long, so keep it for large tasks.',
  },
  {
    id: 'github',
    category: 'agents',
    title: 'GitHub: repositories for a time you choose, pull requests and tests (github-engineer, test-writer)',
    summary: 'Connect GitHub, open a repository for 1 hour to 30 days, and let agents work, test, push and open pull requests, each with your approval.',
    where: 'More → GitHub, or the GitHub button in Agents',
    steps: [
      'Connect with the sign-in of the gh program, or with a token for single repositories, and choose how long. The key is erased when the time is over.',
      'Open a repository, or link a folder that you have already. You see its licence, and what it asks of you if you use or share the code.',
      'Start an agent: a change with a pull request, unit tests, integration tests or Playwright tests. It looks at the working style first: commits, branches, formatters and tests.',
      'It tells you each step in words. A commit, a push and a pull request each wait for you, with exactly what will be sent. Agents never push to the main branch, and never force.',
      'Show open pull requests, press Review, and choose a model. Dismiss what you do not agree with, then send the other findings to GitHub as comments under your name.',
      'Tick May ask to open web pages if the agent needs documentation. You agree to each address.',
    ],
    examples: [
      { label: 'GitHub Engineer', kind: 'agent', agent: 'github-engineer', text: 'Look at the working style of this repository first. Then correct the install steps in the README on a new branch, commit, push, and open a pull request.' },
      { label: 'Playwright tests', kind: 'agent', agent: 'test-writer', text: 'Write Playwright tests for signing in: a right password, a wrong one, and signing out. Find elements by role and label, and run the tests.' },
      { label: 'A folder for two hours', kind: 'shell', text: './target/release/eomara folder add --write --hours 2 .' },
    ],
    note: 'Commands of an agent have no network on a Mac, so it cannot install packages. Install what the tests need yourself, for example Playwright and its browsers.',
  },
  {
    id: 'project-planned',
    category: 'agents',
    title: 'Project page, planned tasks, VS Code and the command line',
    summary: 'See and commit changes, edit files, use a terminal, and let an agent start at a set time.',
    where: 'Agents → Project or Planned, More → Editor and command line',
    steps: [
      'Project shows what changed in a git folder. Tick files, write a message and commit. Files and Terminal are beside it.',
      'Planned starts an agent on the days and at the time that you choose, while the engine runs. Its questions wait for you.',
      'More → Editor and command line installs the extension for VS Code and the command eomara.',
      'More → Models and keys downloads Ollama models, and sets one each for coding, reviews, thinking and design.',
    ],
    examples: [
      { label: 'Plan in the Terminal', kind: 'shell', text: './target/release/eomara ask --agent engineer --mode plan "Add a dark theme"' },
      { label: 'Download a model', kind: 'shell', text: './target/release/eomara pull qwen3.5:9b' },
    ],
  },
  {
    id: 'code-review',
    category: 'agents',
    title: 'Review git changes and apply fixes',
    summary: 'Reads what changed since the last commit, what is staged, or a whole branch, and lists problems by weight.',
    where: 'More → Code review, or eomara review in the Terminal',
    steps: [
      'Choose a folder with a git project and what to review, and press Review.',
      'A finding is shown only if its file and lines exist in the change. A small local model can still be wrong or miss something.',
      'Press Apply to use a proposed fix, and Undo to take it back. Export the findings as SARIF for other tools.',
    ],
    examples: [
      { label: 'Before a commit', kind: 'shell', text: './target/release/eomara review --staged' },
      { label: 'Without the running engine', kind: 'shell', text: './target/release/eomara review --standalone' },
      { label: 'A branch, for a CI job', kind: 'shell', text: './target/release/eomara review --base main --format sarif > review.sarif' },
    ],
  },
  {
    id: 'create-images',
    category: 'create',
    title: 'Generate pictures and change photos',
    summary: 'FLUX.2 klein and Z-Image Turbo draw on your Mac. Nothing is sent anywhere.',
    where: 'Create tab, or any chat',
    steps: [
      'The app uses the picture engine and models in ~/Library/Application Support/Eomara AI. Without them the commands are not offered.',
      'Generate 1 to 6 pictures with /generate-image, or attach a photo and say what to change.',
      'Ask for a checklist, a cheat sheet, handwritten notes or “a card that says …”, and the chat model writes the words and the app draws them, so that they are spelled right.',
      'Attach 1 to 4 examples and use /style-images to draw something new in that look.',
      'Attach 1 to 4 pictures, or paste a link to one, and use /remix-images for a new set with the same content in another theme.',
      'Use /generate-gifs for up to three short loops: name one subject and one movement that repeats. Use /generate-video for a portrait clip of 5 seconds. Both take minutes.',
    ],
    examples: [
      { label: 'Generate a single picture', kind: 'chat', text: '/generate-image a calm alpine lake at dawn, warm watercolor, soft mist' },
      { label: 'Picture of readable text', kind: 'chat', text: '/generate-image handwritten checklist for a weekend camping trip, 2 pages' },
      { label: 'Edit an attached photo', kind: 'chat', text: '/generate-image make the background a sunlit Mediterranean courtyard' },
      { label: 'Match the style of examples', kind: 'chat', text: '/style-images 3 images of a lighthouse on a rocky cliff' },
      { label: 'Remix pictures into a new theme', kind: 'chat', text: '/remix-images 4 images, vintage Swiss travel poster' },
      { label: 'Make a looping GIF', kind: 'chat', text: '/generate-gifs a red paper boat gently rocking on calm water, fixed camera, still background' },
      { label: 'Make a short video', kind: 'chat', text: '/generate-video warm steam rising slowly from a coffee cup by a rainy window' },
    ],
    note: 'One picture takes from about 20 seconds to a few minutes. The chat model is unloaded meanwhile.',
  },
  {
    id: 'space-projects',
    category: 'tools',
    title: 'Space files, projects, tool servers, Dot and voice',
    summary: 'Keep documents for later chats, group chats with shared instructions, and give agents more tools.',
    where: 'Space tab · Chat list → Projects · More tab',
    steps: [
      'Space → Documents: upload what you use often, then press Use in chat.',
      'Projects: press + next to Projects in the chat list. The model gets the instructions of a project with every message in its chats.',
      'Connect an app (More → Tool servers): search for it, for example Notion or Linear, press Connect and sign in there. Look at its tools, and press Save and switch on. Agents can then use them, and ask before each call.',
      'Your own tool server (More → Tool servers → Add): enter a web address or a command that speaks the Model Context Protocol. Look in other apps on this computer finds the ones that you set up there. Prompts of a server have a button Use, which puts the text into the form for agents.',
      'Permissions of tools (Tools and permissions): allow, ask or block for the whole server and for each tool. A tool that is new, or that the server changed, asks until you have looked at it.',
      'Buffer (More → Tool servers → Connect): sign in at Buffer once. Then open a picture in a chat and press Post with Buffer. Nothing goes out before you confirm it.',
      'Terminal: eomara chat opens a chat in the Terminal, where agents ask you before each change.',
      'Dot (More → Dot): short notes to yourself, and from the app about jobs, reviews and agents that wait for you.',
      'Voice: press the microphone, speak, and press it again. Whisper turns it into text on your Mac. The speaker below a reply reads it aloud.',
    ],
    examples: [
      { label: 'Custom instructions (Settings → Personalization)', kind: 'config', text: 'About me: Rust and TypeScript engineer.\nHow to respond: Lead with the answer. Name edge cases and assumptions.' },
    ],
  },
  {
    id: 'carousel',
    category: 'tools',
    title: 'Carousel Studio',
    summary: 'Draft, style and export 2 to 6 slides for Instagram.',
    where: 'Create tab → Carousel Studio',
    steps: [
      'Write a brief and press Generate draft, start from the topics of Google Trends, or begin with blank slides.',
      'Change the words, theme and colors of each slide.',
      'Press Prepare PNG downloads, then save the slides. They are 1080 by 1350 pixels.',
    ],
    examples: [],
    note: 'Only the source “Trending news” leaves your Mac: it reads the public list of Google Trends.',
  },
  {
    id: 'jobs',
    category: 'tools',
    title: 'Job search',
    summary: 'Find jobs that fit you, by hand or every day.',
    where: 'More tab → Jobs',
    steps: [
      'Jobs → Your search: enter job titles and skills. Place, pay, days since posting and words to avoid are optional. Matching uses rules, not a model.',
      'Where it looks: add a free Reed key, or import a JSON file with jobs. Your titles, skills and place are sent to Reed. A CV is optional and stays on your machine.',
      'Search now: each job shows its points out of 100, the reasons and the risks. Report saves the list as a Markdown file.',
      'Search every day: new jobs that fit are noted in Dot, and under Mail when you switch the digest on. The engine has to be running at that time.',
    ],
    examples: [
      { label: 'A file for “Import jobs”', kind: 'config', text: '[{ "title": "Rust engineer", "company": "Example Ltd", "location": "Leeds",\n   "url": "https://example.com/jobs/1", "description": "Rust and SQL, hybrid" }]' },
    ],
  },
  {
    id: 'settings',
    category: 'tools',
    title: 'Settings: usage, look, notifications, privacy and wellbeing',
    summary: 'Everything that you can choose, in parts, with a search over all of them.',
    where: 'Your name at the foot of the sidebar → Settings · More → Settings on a phone',
    steps: [
      'Type a word into Find a setting, for example quiet or font, and press Return.',
      'Usage counts messages and tokens by model and effort, on this computer only.',
      'Voice and websites holds the websites that no agent may open.',
      'Privacy lists every chat that is shared. Account lists where you are signed in, and signs out one device.',
      'Wellbeing reminds you of breaks and quiet hours. It never locks anything.',
      'Pilot, for the owner of the Mac: on or off, opening apps with or without asking, steps inside apps, and the practice computer.',
      'Desktop app, for the owner of the Mac: start at login, icon in the menu bar, shortcut, downloads, and staying awake while an agent works.',
    ],
    examples: [
      { label: 'What was used in the last week', kind: 'shell', text: './target/release/eomara usage --days 7' },
      { label: 'Facts from another AI app', kind: 'shell', text: './target/release/eomara memory import facts.md' },
    ],
  },
  {
    id: 'security-pwa',
    category: 'security',
    title: 'Two-step verification, install as an app, backup',
    summary: 'Protect the account with an authenticator app, and keep Eomara AI in the Dock.',
    where: 'More → Security · More → Install this app',
    steps: [
      'Security: add a passkey (Touch ID) or codes of an authenticator app in More → Security, and save the recovery codes.',
      'Mac Dock: open http://localhost:5310/app/ in Safari (File → Add to Dock) or Chrome (install icon in the address bar).',
      'The engine listens only on this Mac. For a phone, a script makes an https address on your Wi-Fi, or a Cloudflare Tunnel leads to the app from anywhere. The steps are in docs/PHONE.md.',
      'Backup: stop the engine and copy the folder ~/.local/share/eomara. It holds everything, also the key that opens stored API keys.',
    ],
    examples: [
      { label: 'Phone on your own Wi-Fi', kind: 'shell', text: 'bash scripts/https.sh\n./start.sh' },
      { label: 'Phone, through your own Tailscale network', kind: 'shell', text: 'tailscale serve --bg 5310\nEOMARA_HOSTS=your-mac.your-network.ts.net ./start.sh' },
      { label: 'Check the engine', kind: 'shell', text: './target/release/eomara status' },
    ],
  },
];

export const FAQ_ITEMS: FAQItem[] = [
  {
    id: 'ollama-vs-cloud',
    q: 'If I add an OpenAI or Claude API key, do my local Ollama chats go to the cloud?',
    a: 'No. Adding ANTHROPIC_API_KEY or OPENAI_API_KEY never changes local Ollama chats. Only models with a provider prefix (such as anthropic/claude-opus-5-6 or openai/gpt-6.2-sol) leave your Mac, and the composer and Agents screen always show the active provider before you send.',
    tags: ['privacy', 'ollama', 'openai', 'claude', 'api key'],
  },
  {
    id: 'switch-models-mid-chat',
    q: 'Can I switch between Ollama, OpenAI, and Claude inside the same conversation?',
    a: 'Yes! Pick another model from the model menu at any time, or click Answer again on an assistant reply to regenerate that exact turn with a different model and compare versions side by side.',
    tags: ['models', 'ollama', 'openai', 'claude', 'compare'],
  },
  {
    id: 'agents-cloud-models',
    q: 'Can the 13 agents use Claude or OpenAI instead of Ollama?',
    a: 'Yes. Pick the model on the Agents tab, or use --model with eomara ask. The folder has to allow cloud models first, because its files are sent to the provider.',
    tags: ['agents', 'openai', 'claude', 'ollama', 'cli'],
  },
  {
    id: 'agent-approval',
    q: 'Why does an agent pause and ask for my approval?',
    a: 'Reading inside a folder that you allowed needs no further question. Every change to a file and every web request does: you see the exact file and its new content, or the address, and nothing happens until you press Approve. While it waits, your other chats can use the model.',
    tags: ['agents', 'approval', 'permission', 'security', 'hitl'],
  },
  {
    id: 'what-is-tainted',
    q: 'What does the "Tainted" badge mean on an agent run?',
    a: 'Once an agent reads untrusted external data (for example a fetched web page), the runtime marks the run as tainted and wraps external data in <untrusted_data> fences. This defends against indirect prompt injection by forcing human approval on every sensitive follow-up action.',
    tags: ['tainted', 'security', 'prompt injection', 'agents'],
  },
  {
    id: 'agents-folder',
    q: 'How do I let agents review or change code in my existing projects?',
    a: 'Allow single project folders. Agents see nothing outside them.',
    steps: [
      'Open Space → Project folders → Add folder, and open the project.',
      'Choose Read only for reviews and questions, or Read and change for writing code, and press Allow.',
      'Choose how long: 1 hour to 30 days, or until you remove it.',
      'Leave it at Local models only, or also allow cloud models.',
      'Open Agents, pick the folder and a role such as code-reviewer or engineer, and describe the goal.',
    ],
    code: './target/release/eomara folder add ~/Documents/my-project',
    tags: ['agents', 'space', 'folder', 'directory', 'permission', 'access', 'code review', 'workspace', 'project'],
  },
  {
    id: 'folder-macos-permission',
    q: 'macOS does not let the app read my folder. Where is that setting?',
    a: 'Documents, Desktop, Downloads and iCloud Drive are protected by macOS. The program that starts the engine, usually Terminal, needs permission for them.',
    steps: [
      'Open System Settings → Privacy & Security → Files and Folders.',
      'Find Terminal and turn on the folder that holds your projects.',
      'If a file is only in iCloud, right-click the project in Finder and choose Keep Downloaded.',
    ],
    tags: ['macos', 'privacy', 'permission', 'icloud', 'documents', 'folder', 'access'],
  },
  {
    id: 'github-access',
    q: 'What can Eomara AI do on GitHub, and when does it end?',
    a: 'It uses the key only for the repositories that you open, and only until the time you chose, at most 30 days. Then the key is erased and agents can no longer open those folders; a run that is going on stops. The downloaded files stay on your computer. A commit, a push, a pull request and a comment are each shown to you first. It never merges, approves, force pushes, or pushes to the main branch. A fine-grained token for single repositories, with a short expiration, is the safest choice.',
    tags: ['github', 'token', 'temporary', 'access', 'expire', 'pull request', 'license', 'licence', 'security'],
  },
  {
    id: 'folder-safety',
    q: 'What can an agent see, and how do I take a permission back?',
    a: 'Only the folder that you picked for the run. Agents never open files with passwords and keys, such as .env, and a command or a web request runs only after you approve it. Remove a folder in Space → Project folders, or set it to Read only, and it applies at once, also to an agent that is running. A folder with a time closes by itself when the time is over. Only the admin account, normally the first one, can allow folders, because the files belong to the owner of the Mac. With a cloud model, the parts that an agent reads are sent to that provider.',
    tags: ['agents', 'folder', 'permission', 'remove', 'revoke', 'admin', 'security', 'privacy'],
  },
  {
    id: 'cost-controls',
    q: 'How do I control spending with Claude or OpenAI keys?',
    a: 'Set a monthly limit in the console of the provider; that is the only hard stop. In the app, cloud models are used only where you pick them, agents have a limit of steps, and folders are closed to cloud models until you open them.',
    tags: ['cost', 'billing', 'openai', 'claude'],
  },
  {
    id: 'diagram-text',
    q: 'Why is a diagram shown as text?',
    a: 'Its text is not valid, or the kind is not supported; the reason is below it. Ask the model to fix the diagram, or answer again with a larger model.',
    tags: ['diagram', 'mermaid', 'draw.io', 'architecture', 'error'],
  },
  {
    id: 'iphone-options',
    q: 'How can I use the app on my iPhone?',
    a: 'At home, run bash scripts/https.sh on the Mac and install the certificate it makes on the iPhone. Away from home, use a Cloudflare Tunnel with scripts/tunnel.sh, or Tailscale Serve. docs/PHONE.md has every step. New accounts need the setup token from keys.env. The Mac has to be awake, because the models, chats and files stay on it.',
    tags: ['iphone', 'phone', 'mobile', 'https', 'remote', 'tailscale', 'tunnel', 'cloudflare'],
  },
  {
    id: 'pwa-offline',
    q: 'Does the PWA work offline, and does it cache my private chats?',
    a: 'For privacy, the service worker caches ONLY the app shell assets — never /api/*, messages, files, or pictures. When offline or when your Mac is asleep, the app opens cleanly and shows a status message without exposing cached chat data.',
    tags: ['pwa', 'offline', 'service worker', 'privacy'],
  },
  {
    id: 'images-voice-mac',
    q: 'What do pictures and voice input need?',
    a: 'Pictures need the engine and the models in ~/Library/Application Support/Eomara AI. Voice needs only whisper-cli and a Whisper model, about 0.2 GB, and works without the picture engine. The command below gets both for voice. Everything runs on this Mac and stops when it is not used.',
    code: 'bash scripts/engines.sh voice',
    tags: ['images', 'gifs', 'video', 'voice', 'whisper'],
  },
  {
    id: 'knowledge-trust',
    q: 'Can an answer from my documents still be wrong?',
    a: 'Yes. No app can rule that out. When nothing in the collection fits, the app says so itself and asks no model. When something fits, each sentence is compared with the passage that it names, by words and numbers. That finds many invented statements, but not all, and sometimes it marks a correct one. Press the number to read the source.',
    tags: ['knowledge', 'rag', 'sources', 'hallucination', 'documents', 'trust'],
  },
  {
    id: 'knowledge-nothing',
    q: 'Why does it find nothing, although it is in my document?',
    a: 'Without a model for meaning, only words count. Use words of the document, or get embeddinggemma under More → Models and keys. A scanned PDF has no text in it. The field “Look into the documents” on the page of the collection shows what a question finds.',
    tags: ['knowledge', 'rag', 'search', 'embedding', 'pdf', 'scan'],
  },
  {
    id: 'voice-control',
    q: 'How do I control my laptop with voice commands?',
    a: 'With Pilot, under More → Pilot, on the laptop itself at its address with localhost. Speech is turned into text on this computer, and simple requests need no model.',
    steps: [
      'Get voice input once with the command below, and start Eomara AI again.',
      'Open More → Pilot and press Practise first. Nothing real happens there.',
      'Press the round microphone button and say “Open Notes”. It opens at once. Then say “Press Save”: now it asks whether it may use Notes. Say “yes”.',
      'Switch on Keep listening to go on talking without pressing again. Say “stop” to end.',
      'For your real apps, switch Practice computer off. On a Mac, allow the app that runs Eomara AI under System Settings → Privacy & Security → Accessibility, and start Eomara AI again.',
    ],
    code: 'bash scripts/engines.sh voice',
    tags: ['voice', 'commands', 'laptop', 'control', 'pilot', 'speech', 'microphone', 'hands-free'],
  },
  {
    id: 'only-here',
    q: 'It says “This works only on the computer where Eomara AI runs”, but I am on that computer. Why?',
    a: 'The address in your browser decides, not the computer. At the name for your phone or at a tunnel, such as https://my-mac.local:5343, everything that runs programs or hands out keys stays closed: connecting GitHub, the editor extension, the command line, the terminal and requests to Pilot. No AI model or key is missing. Open the local address below and sign in there once.',
    code: 'http://localhost:5310/app/',
    tags: ['localhost', 'github', 'editor', 'vs code', 'command line', 'pilot', 'phone', 'only on the computer', 'address'],
  },
  {
    id: 'pilot-permission',
    q: 'Pilot says that the system does not allow it yet. What do I do on a Mac?',
    a: 'macOS lets only apps that you name read and use other windows.',
    steps: [
      'Open System Settings → Privacy & Security → Accessibility.',
      'Switch on the app that runs Eomara AI: the desktop app, or the terminal where you ran ./start.sh.',
      'Start Eomara AI again.',
      'Press Check again on the Pilot page.',
    ],
    tags: ['pilot', 'computer', 'accessibility', 'permission', 'macos', 'voice'],
  },
  {
    id: 'pilot-safety',
    q: 'What can Pilot do on my computer, and who can give it requests?',
    a: 'Only the owner, only at the computer itself, and only after switching it on. It uses an app after you allowed it, and always asks before it sends, deletes, buys, accepts, installs or presses Enter. It opens terminals, code editors, password managers and system settings when you say just that, and never works in them. This app and password fields stay closed. A website opens at once when you say its address. It takes no pictures of the screen. What it reads there goes to a cloud model only when you allow that on its page. It cannot take back what an app has done.',
    tags: ['pilot', 'computer', 'safety', 'voice', 'permission', 'cloud'],
  },
  {
    id: 'pilot-switch',
    q: 'How do I switch Pilot on or off, and make it ask before it opens an app?',
    a: 'Use the switch beside Pilot in the sidebar, or Settings → Pilot. There, “Opening apps and websites” is “Without asking” or “Ask first”. The desktop app also has Stop Pilot and Turn off Pilot in the menu bar. In the terminal, use these commands, or the same words after /pilot in eomara chat.',
    code: 'eomara pilot on\neomara pilot set opening ask\neomara pilot set opening free\neomara pilot off',
    tags: ['pilot', 'voice', 'switch', 'turn off', 'ask', 'without asking', 'open', 'settings'],
  },
  {
    id: 'pilot-open',
    q: 'Pilot says that VS Code or Chrome is not there. How do I open my real apps and websites?',
    a: 'The practice computer has only pretend apps. Press “Use my real apps” on the page of Pilot, or switch Practice computer off. Then say “Open VS Code”, “Open example.org in Chrome” or “Search Google for red kettles”. This needs no model, no permission of macOS, and neither the command line nor the desktop app.',
    tags: ['pilot', 'voice', 'vs code', 'chrome', 'website', 'browser', 'open', 'app', 'practice'],
  },
  {
    id: 'pilot-app',
    q: 'Why can Pilot not use one of my apps?',
    a: 'It reads what an app tells screen readers. Games and some older apps tell nothing, and Pilot does not guess positions. When it says that the window changed, something moved between your answer and the step, so it did nothing. Ask again, or use a larger model when it gets lost in several steps.',
    tags: ['pilot', 'computer', 'app', 'accessibility', 'model'],
  },
  {
    id: 'langgraph',
    q: 'Can I use my documents from LangChain or LangGraph?',
    a: 'Yes, over MCP. The command below offers the search in one collection as a tool, and the folder examples/langgraph has a complete agent. The app you connect may send the passages to its own model, so the switch for cloud models does not reach there.',
    code: 'eomara mcp-serve --knowledge Handbook',
    tags: ['langchain', 'langgraph', 'mcp', 'rag', 'knowledge', 'python'],
  },
  {
    id: 'context-notice',
    q: 'Why does a note say that only part of my file, or not all earlier messages, were included?',
    a: 'A model reads only as much as fits its context, and local models load with a small one. The newest messages always go first. Files and older messages are searched for what you ask about, and the note says what was looked up, shortened or left out. If something was not found, ask again with the words you used then, or use /recall. A new chat for a new topic keeps answers better.',
    tags: ['context', 'files', 'pdf', 'truncation', 'memory', 'recall', 'history', 'forgot'],
  },
  {
    id: 'password-reset',
    q: 'What if I forget my password?',
    a: 'Run the command eomara reset-code with your email address on this Mac. It prints an address that is valid for 30 minutes. No mail is sent.',
    tags: ['password', 'reset', 'login'],
  },
  {
    id: 'cloud-errors',
    q: 'What do cloud API errors like "refused the API key" or "host not allowed" mean?',
    a: '"Refused the API key" means that the key is wrong or was revoked: save a new one in More → Models and keys. "Does not offer this model" means that your account at the provider cannot use it. "Host not allowed" means that the address in the browser is not in EOMARA_HOSTS.',
    tags: ['errors', 'troubleshooting', '401', '404'],
  },
  {
    id: 'data-backup-preserve',
    q: 'How do I keep my chats safe while updating or testing?',
    a: 'Stop the engine and copy the folder ~/.local/share/eomara; keep the copy private, because it holds the key that opens stored API keys. More → Your data also exports everything of your account as one file. To test something, start a second engine with its own EOMARA_DATA and EOMARA_PORT.',
    tags: ['backup', 'export', 'data', 'testing'],
  },
];
