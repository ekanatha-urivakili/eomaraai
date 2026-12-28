---
name: vsix
description: Delete the old VS Code extension files, build a new one for the latest release tag, and install it into VS Code. Use after a release, or when the extension in VS Code is out of date.
disable-model-invocation: false
---

# Rebuild the VS Code extension

Run from the root of the repository:

```bash
bash .claude/skills/vsix/scripts/rebuild.sh
```

The script:

1. Finds the latest version tag and stops when `apps/vscode/package.json` has another version. Then check out the tagged commit, or raise the version with the skill `release`.
2. Deletes every `*.vsix` in `apps/vscode`, so only one remains.
3. Runs `npm run package`, which writes `eomara-<version>.vsix` and `eomara.vsix`, the name that the desktop app reads.
4. Installs it with `code --install-extension --force`. Pass `--no-install` to skip this.

Tell the person to reload the VS Code window. The `.vsix` files are ignored by Git: never commit them.
