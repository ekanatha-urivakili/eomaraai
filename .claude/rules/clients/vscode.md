---
paths:
  - "apps/vscode/**/*.{ts,js,mjs,json}"
---

# VS Code extension

- It talks only to the engine on 127.0.0.1, with the token file `cli.token`. Never log or show the token.
- It asks before the engine may read or change a folder, and leaves files with secrets out.
- A change is shown as a diff, and only the engine writes it after approval.
- Its version is the version of the app.
- `npm test` in `apps/vscode` opens a real VS Code with its own profile. Before you blame your change for a failure, run the same test on `main`: `PROGRESS.md` names known failures.
