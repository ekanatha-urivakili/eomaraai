// The replies of the gateway that this app reads. samples.json holds one real reply of each kind:
// a Go test compares it with the gateway, and samples.test.ts compares it with these types.

export interface User {
  id: string;
  email: string;
  is_admin: boolean;
  auth_mode?: 'local_anon' | 'email_local' | 'protected';
  email_set?: boolean;
  has_password?: boolean; // an account can be opened with a passkey alone
  locked?: boolean; // this computer asks for a sign-in too
  created_at: string;
  local_url?: string;
} // local_url: only for the owner at another address than localhost

export interface ProfileSummary extends User {
  active: boolean;
}

export interface SecondStep {
  ticket: string; totp: boolean; recovery: boolean; passkey: boolean; passkey_usable: boolean;
  challenge: string; rp_id: string; credential_ids: string[];
}
export interface PasskeyOptions { ticket: string; challenge: string; rp_id: string; credential_ids?: string[] }

export interface Conversation {
  id: string; title: string; archived: boolean; active_branch_id?: string; project_id?: string;
  created_at: string; updated_at: string; pinned_at: string | null; generating: boolean; knowledge_id?: string;
}

/** text is there only in a temporary chat, which keeps its documents in the page. */
export interface FileRef { id: string; name: string; text?: string; look?: string }

export interface Message {
  id: string; role: string; content: string; thinking?: string; model?: string; status: string;
  feedback?: number; output_tokens?: number; total_ms?: number; created_at: string;
  siblings?: string[]; files?: FileRef[]; intent?: string; effort?: string; // the level that was really used
  sources?: Sources;
}

/** A piece of a document that an answer stands on. n: its number in the answer. orders: it reads like orders to a model. */
export interface Passage { n: number; source_id: string; name: string; place: string; heading?: string; text: string; orders: boolean; used?: boolean }
/** What was found in a collection for a question, and how the answer compares with it. */
export interface Sources {
  id?: string; name?: string; strict?: boolean; state?: 'found' | 'nothing'; question?: string; passages?: Passage[];
  folders?: string[]; // the folders of the passages
  origin?: { folders: string[]; collections: string[]; gone: boolean }; // inherited locks
  sent?: number; whole?: number; /* characters */ not_sent?: number; // passages
  check?: { checked: number; covered: number; open: { text: string; state: 'missing' | 'partly'; why: string }[] };
}
export interface Collection {
  id: string; name: string; strict: boolean; cloud_allowed: boolean; documents: number; pieces: number; with_meaning: number; updated_at: string;
  job?: { stage: string; done: number; total: number } | null; left_out?: { name: string; why: string }[];
  sources?: { id: string; name: string; chars: number; cut: boolean; pieces: number }[];
  folders?: { id: string; name: string; path: string; documents: number; over: boolean; cloud_allowed: boolean }[];
}

/** What the owner chose for Pilot. ready: whether the system lets it see and use the windows. */
export interface PilotState { on: boolean; practice: boolean; mode: 'ask' | 'auto'; opening: 'free' | 'ask'; cloud: boolean; pause: boolean; show: boolean; full_control: boolean; pace: 'slow' | 'normal' | 'fast'; pictures: 'off' | 'local' | 'cloud'; instructions: string; memory: string[]; apps: string[]; ready: boolean; needs: 'accessibility' | 'pictures' | null; why: string | null; running: string | null; steps: number }

export interface Thread { messages: Message[]; revision: number; generation_id?: string }

export interface Started { id: string; events_url: string; user_message_id: string; revision: number; title?: string }

export interface ModelList {
  default: string; models: string[]; installed: { name: string; capabilities?: string[]; provider?: string;
    efforts?: string[]; effort?: string; effort_by?: string }[]; // its levels, the usual one, and who makes them: model, thinking or guidance
  voice: boolean; // recordings can be turned into text
  images: boolean; video: boolean; video_model?: string | null; video_max_seconds?: number; video_compose?: boolean; image_models: { id: string; name: string; hint: string; edits: boolean }[];
  host_os?: string; // OS running the engine: 'macos', 'windows', 'linux', etc.
  photo_edit: { match: string; except: string }; style_match: string; // which plain messages are about a picture
}

export interface Skill { id: string; name: string; hint: string; input: string }

export interface SearchHit { id: string; conversation_id: string; content: string }

export interface AgentDef {
  id: string; name: string; description: string; tools: string[]; step_budget: number; work: string;
}

export interface AgentStep {
  id: string; seq: number; tool: string; args: unknown; action_digest: string; decision: string; result?: string;
  says?: string; note?: string | null; // what the step does, in words, and what the model said about it
}

export interface ElicitField {
  name: string; title: string; description?: string;
  kind: 'string' | 'number' | 'integer' | 'boolean' | 'enum';
  required: boolean; options?: { value: string; label: string }[];
  default?: unknown; min_length?: number; max_length?: number; minimum?: number; maximum?: number;
}

export interface PendingApproval {
  step_id: string; tool: string; args: Record<string, unknown>; action_digest: string; reason: string; diff?: string;
  taint_forced: boolean; expires_at: string;
  says?: string; risky?: boolean; by_voice?: boolean; new_app?: string | null; // of Pilot. by_voice: a spoken yes is enough
  picture?: boolean; // Pilot shows the window with the place that it guessed
  question?: string; options?: string[]; // the agent asks something, and waits for words
  elicit?: { server: string; fields: ElicitField[] }; // an MCP tool server asks for structured input
}

/** A step of the plan that an agent keeps up to date. */
export interface PlanStep { text: string; state: 'todo' | 'doing' | 'done' | 'dropped' }
/** A note about a project folder. An agent only suggests it, and other tasks read it when the person kept it. */
export interface FolderNote { id: string; folder_id: string; text: string; kept: boolean; run_id?: string | null; created_at: string }

export interface AgentRun {
  id: string; agent: string; model: string; folder?: string; goal: string; created_at: string;
  state: 'waiting' | 'thinking' | 'awaiting_approval' | 'executing' | 'done' | 'halted'; // waiting: another task uses the local model
  tainted: boolean; final_answer?: string; halt_reason?: string;
  pending_approval?: PendingApproval; steps: AgentStep[];
  mode: AgentMode; parent_id?: string; worktree?: string; branch?: string; brought_at?: string;
  paused?: boolean; // Pilot waits while somebody uses the mouse or the keyboard
  step_budget?: number; web?: boolean; // web: it may ask to open web pages
  effort?: string; workflow?: boolean; stage?: string; saved_tokens?: number; input_tokens?: number; output_tokens?: number; // workflow: planned and checked by other agents. stage: planning, working or checking
  plan?: PlanStep[]; token_limit?: number; suggested_notes?: FolderNote[];
  record?: string[]; // what the engine did in this run, in words. Only of a task that has ended
}
/** A result that a person gives to an agent. The engine loads its text by the id. */
export interface HandedOn { kind: 'message' | 'run' | 'review'; id: string }
/** ask: every change waits. edits: file edits are written at once. plan: only a plan. auto: autonomous edits and sandboxed commands. turbo: fastest autonomous execution. */
export type AgentMode = 'ask' | 'edits' | 'plan' | 'auto' | 'turbo';

export interface Changes { branch: string; diff: string; truncated: boolean; writable: boolean; files: { path: string; state: string; staged: boolean }[] }
export interface PlannedTask { id: string; name: string; agent: string; model: string; folder: string; folder_id: string; goal: string; days: string; at: string; zone: string; enabled: boolean; last_error?: string; effort?: string }
export interface HostInfo { os: string; editors: { id: string; name: string; installed: string | null; outdated: boolean }[]; extension: boolean; version: string; cli: { installed: boolean; path: string; on_path: boolean }; sandbox: boolean }
export interface LocalModels {
  up: boolean; memory_gb: number; can_manage: boolean; work: string[]; installed: { name: string; size: number; on: boolean; fits: boolean; loaded: boolean; about: string | null }[];
  pulls: { name: string; status: string; done: number; total: number; error: string | null; ended: boolean }[];
  suggested: { name: string; gb: number; needs_gb: number; fits: boolean; good_for: string[]; about: string; installed: boolean }[];
}

/** What agents may do in a folder: read it, or also propose changes that a person approves. */
export type FolderAccess = 'read' | 'write';
export interface Folder { id: string; path: string; name: string; access: string; cloud_allowed: boolean; created_at: string;
  expires_at?: string | null; ended?: boolean; // agents cannot open it after its end
  repo?: string | null; license?: string | null; license_note?: string | null; // of a folder that belongs to a repository on GitHub
}
export interface Workspace {
  status: string; // ready, offline (the runner does not answer) or off (a server without project folders)
  detail: string; root: string; can_manage: boolean; folders: Folder[];
}
export interface FolderList { path: string; folders: string[]; truncated: boolean }

export interface SpaceFile { id: string; name: string; kind: string; media_type: string; bytes: number; project_id?: string; created_at: string }

/** A group of chats. Its instructions are sent with every message of them. */
export interface Project {
  id: string; name: string; description: string; instructions: string;
  color?: string; icon?: string; repo_url?: string;
  folder_id?: string; folder_name?: string; folder_path?: string;
  pinned_at?: string | null; conversation_count?: number; file_count?: number;
  created_at?: string; updated_at?: string;
}

export interface CodeSession {
  id: string; kind: 'agent' | 'team' | 'plan'; title: string; subtitle: string;
  state: string; folder: string; agent?: string; updated_at: string;
}
export interface PlanSummary {
  id: string; name: string; goal: string; state: string; why: string; why_code: string;
  rev: number; folder: string; tokens_used: number; tokens_most: number;
  total_steps: number; done_steps: number; created_at: string; updated_at: string;
}
export interface PlanNode {
  id: string; mission_id: string; n: number; kind: 'passages' | 'agent' | 'review';
  role: string; title: string; detail: string; model: string; effort?: string;
  state: string; why: string; why_code: string; fixes: number; tainted: boolean;
  output: string; cut: number; start_tree: string; result_tree: string;
  run_id?: string; review_id?: string; needs: string[];
  interrupted_actions?: { id: string; seq: number; tool: string; decision: string; created_at: string }[];
  asks?: unknown;
}
export interface PlanDetail {
  mission: {
    id: string; name: string; goal: string; state: string; why: string; why_code: string;
    rev: number; folder: string; tokens_used: number; tokens_most: number;
    options: { mode?: string; model?: string; folder_id?: string; knowledge_id?: string; ai_proposed?: boolean };
    created_at: string; updated_at: string;
  };
  nodes: PlanNode[];
  events: { id: number; node_id?: string; kind: string; text: string; time: string }[];
  mark: string;
}
export interface PlanTrigger {
  id: string; name: string; source: 'schedule' | 'git_commit' | 'github_pr';
  pause_seconds: number; tokens_day: number; enabled: boolean;
  last_mark: string; last_fired_at?: string; last_mission_id?: string; last_error?: string;
}
export interface CodeOverview {
  device: { name: string; os: string; online: boolean; version: string };
  folders: { id: string; name: string; path: string; access: string; repo?: string; created_at: string }[];
  sessions: CodeSession[];
}
export interface ArtifactItem {
  id: string; kind: 'doc' | 'diagram' | 'media' | 'deck' | 'file'; label: string; title: string; preview: string;
  ai: boolean; // a model made it
  conversation_id?: string; format?: string; slide_count?: number; media_type?: string; bytes?: number; url?: string; video?: boolean;
  updated_at: string;
}
export interface ArtifactsResponse { artifacts: ArtifactItem[]; templates_count: number }

/** An entry of Dot. The app writes some itself: resource_type is then jobs or agent_run. */
export interface Note { id: string; title: string; body: string; kind: string; resource_type?: string; resource_id?: string; read_at: string | null; created_at: string }

export interface Plugin { id: string; name: string; transport: string; config: { slug?: string; description?: string; endpoint?: string; command?: string; args?: string[]; client_id?: string; scope?: string }; enabled: boolean; policy_profile: string; connected: boolean }

/** count: how often the same thing happened. detail is empty unless the person is the admin. */
export interface LogEntry { time: string; level: string; event: string; detail?: string; count: number }
export interface Activity { time: string; action: string; agent?: string; decision?: string }
export interface Logs { admin: boolean; since?: string; app: LogEntry[]; activity: Activity[] }
export interface Usage {
  conversations: number; archived_chats: number; messages: number; output_tokens: number; projects: number; space_files: number;
  attachment_files: number; uploads: number; storage_bytes: number; enabled_plugins: number; agent_tokens_read?: number; agent_tokens_written?: number;
}
export interface Health { version: string; storage?: string; status: string; ollama: string; model_service: string; postgres: string; redis: string; default_model: string }

/** A browser or app that is signed in. */
export interface SignIn { id: string; device: string; created_at: string; seen_at?: string | null; current: boolean }
export interface SharedChat { id: string; title: string; created_at: string }
export interface Report {
  days: number; per_day: { day: string; messages: number }[]; per_hour: { hour: number; messages: number }[];
  models: { model: string; replies: number; tokens: number }[]; efforts: { effort: string; replies: number }[]; runs: number;
  agents?: { model: string; runs: number; read: number; written: number }[];
}
export interface Desktop { shortcut: string; pilot_shortcut: string; tray: boolean; login: boolean; awake: boolean; ask_downloads: boolean; can_stay_awake: boolean; updates: boolean }
/** install: `yes` when the desktop app can replace itself, `fixed` when it lies where it cannot, `no` for an engine without it. */
export interface UpdateState { current: string; latest: string | null; newer: boolean; page: string | null; install: 'yes' | 'fixed' | 'no'; size: number | null; auto: boolean; possible: boolean; checked_at: string | null; error: string; step: 'idle' | 'loading' | 'waiting' | 'installing'; percent: number }

export interface Passkey { id: string; name: string; host: string; created_at: string; last_used_at: string | null }
export interface Mfa { totp: boolean; totp_available: boolean; recovery_left: number; passkeys: Passkey[] }

export interface JobSearch {
  titles: string[]; skills: string[]; excluded: string[]; location: string; radius_miles: number; posted_within_days: number;
  employment_types: string[]; work_modes: string[]; min_salary: number; min_day_rate: number; min_contract_months: number;
}
export interface JobSchedule { enabled: boolean; time: string; time_zone: string }
/** day: the date of a planned search, or null for one that the person started. fresh: recommended for the first time. */
export interface JobRun {
  id: string; day: string | null; status: string; sources: { source: string; status: string; found: number; note?: string }[]; rejected: Record<string, number>;
  matched: number; recommended: number; fresh: number; mail: string; started_at: string; finished_at: string | null;
}
export interface Jobs {
  search: JobSearch; schedule: JobSchedule; mail_digest: boolean; can_mail: boolean; has_key: boolean; can_keep_key: boolean;
  cv: { id: string; name: string } | null; next_run: string | null; runs: JobRun[];
}
export interface JobResult {
  id: string; state: string; is_new: boolean; score: number; recommended: boolean; reasons: string[]; risks: string[];
  posting: {
    source: string; title: string; company: string; location: string; url?: string; employment_type?: string; work_mode?: string;
    salary_min?: number; salary_max?: number; day_rate_min?: number; day_rate_max?: number; posted?: string; description?: string;
  };
}

/** A mail that the local mail server received. The list never has its text. */
export interface Mail { id: string; from: string; subject: string; date: string }
export interface Inbox { available: boolean; leaves?: boolean; mailbox?: string | null; address: string; mails: Mail[] }

/** A frozen copy of a chat that anyone with the link can read. */
export interface Shared { title: string; created_at: string; messages: { role: string; content: string; files?: string[]; created_at: string }[] }

/** A social channel in Buffer. */
export interface Channel { id: string; name: string; service: string; usable: boolean }

/** What did not fit into the context of the model. */
export interface Fit {
  excerpts?: { name: string; pages?: number[] }[]; unread_files?: string[]; unread_pages?: string[];
  unread_videos?: string[]; unread_links?: string[]; search_empty?: boolean;
  dropped_messages?: number; recalled_messages?: number; shortened_messages?: number;
  memories?: number; past_chats?: { id: string; title: string }[];
}

/** Something the app remembers about the person. learned: found in a message of a chat, and not saved on purpose. */
export interface Memory { id: string; text: string; learned: boolean; conversation_id?: string; created_at: string; updated_at: string }

/** A key for a cloud provider. The key itself never comes back, only its last characters. */
export interface Provider { name: 'anthropic' | 'openai' | 'gemini'; has_key: boolean; tail: string; from_env: boolean; base_url: string | null; default_base_url: string }
export interface Providers { providers: Provider[]; ollama: { url: string; up: boolean } }

export interface Finding {
  id: string; path: string; line: number; end_line: number; severity: 'critical' | 'high' | 'medium' | 'low'; category: string;
  title: string; body: string; original?: string | null; replacement?: string | null; state: 'open' | 'applied' | 'dismissed';
}
export interface Review {
  id: string; folder_id?: string; folder: string; mode: string; base?: string | null; model: string; status: 'running' | 'done' | 'failed';
  summary: string | null; files: number; dropped: number; error?: string | null; created_at: string; findings?: Finding[];
  pr?: number | null; posted_url?: string | null; repo?: string | null; // of a pull request
  effort?: string | null;
}
/** The state of a file before an agent or a review changed it. */
export interface Checkpoint { id: string; folder: string; path: string; note: string; undone_at: string | null; created_at: string }

/** The connection to GitHub always has an end. wide: the key opens every repository of the account. */
export interface GitHub {
  connection: { login: string; method: 'token' | 'gh'; wide: boolean; created_at: string; expires_at: string } | null;
  can_manage: boolean; has_gh: boolean; place: string | null;
}
export interface Repo { name: string; private: boolean; kb: number; can_push: boolean; license: string | null; about: string }
export interface Pull { number: number; title: string; author: string; draft: boolean; from: string; to: string; state: string; updated_at: string; url: string }
