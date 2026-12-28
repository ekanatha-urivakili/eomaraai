---
name: open-pr
description: Prepare the branch, commit, and open a pull request with the template of this repository.
argument-hint: "[title or issue number]"
disable-model-invocation: true
---

# Open a pull request

1. Look at `git status`, the diff, and the branch. Work on `feat/…`, `fix/…`, `docs/…` or `chore/…`, never on `main`. Leave out files that do not belong to this change, and ask when you are not sure.
2. Fetch, and merge `origin/main` when the branch is behind.
3. Run the skill `check`. Stop when something fails.
4. For a large change, or one near a boundary, ask the fitting agent for a review: `engine-reviewer`, `web-reviewer` or `security-reviewer`. Fix real problems.
5. Update the documents that the change makes wrong, and add a line to `PROGRESS.md`.
6. Commit with `feat(ui): …`, `fix(mcp): …`, `docs: …` and so on. Give the reason for a new dependency. Use the Git identity that is configured. No line and no word about an AI as author, in the commit or the pull request.
7. Push the branch, and open the pull request against `main` with `.github/PULL_REQUEST_TEMPLATE.md`. Tick only what was really done, and write beside the rest why not.

Never merge, force a push, or push a tag. Give back the link and what was not tested.
