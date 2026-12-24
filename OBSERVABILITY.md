# Observability

Everything stays on this Mac, unless you name a collector for traces yourself.

| Question | Where |
|---|---|
| Is it running? | `GET /livez` |
| Does the database answer? | `GET /readyz` |
| Does the model answer? | `eminent status`, More, Logs, or `GET /api/health` |
| What went wrong? | JSON lines on standard output, and the newest 500 entries under More, Logs |
| Who did what? | Table `audit`: sign-ins, security changes, starts of agents. Table `run_steps`: each tool call and decision |
| How fast is the model? | Each reply stores its total time and output tokens |

## Log rules

- One event name in snake_case, then fields: `reply model=... ms=... status=...`.
- Never log prompts, replies, file contents, arguments of tools, keys or cookies.
- `EMINENT_LOG=debug` shows more.

## Traces

Off by default. To see how long models, agents and tools take, run an OpenTelemetry collector, put its address into `~/.local/share/eminent/keys.env` and restart:

```
EMINENT_OTLP_URL=http://127.0.0.1:4318
```

The engine sends spans as OTLP over HTTP with JSON to `/v1/traces` there. The address must be https or on this computer. The names follow the OpenTelemetry conventions for generative AI, which are still in development: `chat <model>`, `invoke_agent <role>`, `execute_tool <tool>`, with `gen_ai.usage.input_tokens` and `gen_ai.usage.output_tokens`. Reviews are `review_code`. Pictures have no spans.

A span has names, times and counts. It never has prompts, answers, arguments, paths or error texts, and a test checks that. A slow or missing collector does not slow the app: spans are dropped.

## Check first

| Symptom | Look at |
|---|---|
| Slow first token | `ollama ps`: was the model reloaded? Then whether an agent or a picture is using the lane |
| Replies get slower in a long chat | Start a new chat, or fork at the last useful message |
| An agent stops early | `halt_reason` of the run |

Source: [OpenTelemetry GenAI conventions](https://opentelemetry.io/docs/specs/semconv/gen-ai/gen-ai-spans/)
