# A LangGraph agent on top of Knowledge

Eomara AI answers from your documents by itself. Use this example when you build your own graph and want it to search a collection of Eomara AI.

```mermaid
flowchart LR
  A([question]) --> S[1 search]
  S --> G{2 grade}
  G -- fits --> W[4 answer with numbers]
  G -- does not fit --> R[3 rewrite, once]
  R --> S
  G -- still not --> N[5 say that nothing was found]
```

The documents stay with Eomara AI. The graph gets only the passages that fit, through the tool `search_knowledge` of `eomara mcp-serve`. No key is needed: the command uses the engine that runs on this computer.

## Try it

You need Python 3.11 or newer, the running engine, and a collection.

```bash
eomara knowledge create Handbook
eomara knowledge add Handbook ./handbook.pdf

python3 -m venv .venv
.venv/bin/pip install -r requirements.txt
.venv/bin/python agent.py Handbook "When do refunds arrive?"
```

`EOMARA_MODEL` chooses the Ollama model (`qwen3.5:4b` without it), `OLLAMA_URL` its address, and `EOMARA` the command when it is not on your PATH.

## What it leaves out

The answer of this graph is checked only for numbers of passages that exist. The comparison of each statement with its passage is part of Eomara AI. Use `eomara knowledge ask` or the app when you want that.
