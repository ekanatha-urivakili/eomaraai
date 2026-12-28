# The form of a review

## Report

```markdown
## Review of #N: title

What it does, in one or two sentences. Reviewed at `abc1234`.

**Result:** ready to merge | ready after the points below | needs work

### Blocker
1. `path/file.rs:120` What goes wrong, in one sentence.
   When: the input or the steps. Then: what happens.
   Fix: the smallest one.

### Important
### Nit
### Questions

**Checked:** areas and files. **Checks on GitHub:** passed, failed or running.
**Not checked:** what was not read, run or tried.
**Was there before:** one line, only if it matters.
```

- Leave out empty parts. With no findings, say that, and keep “Checked” and “Not checked”.
- Lines are those of the new version of the file.
- Write about the code, not about the author. Say why, not only what.
- Name something that is done well, when there is something. No praise to fill space.
- “Result” is an opinion for the person. They decide.

## Post

One review with all comments, so that the author gets one message. Write the text to a JSON file in a temporary folder with the Write tool, not in a shell command, because the text quotes code of others:

```json
{
  "commit_id": "<headRefOid>",
  "event": "COMMENT",
  "body": "The summary, with findings that have no line in the diff",
  "comments": [
    { "path": "crates/eomara-core/src/x.rs", "line": 120, "side": "RIGHT", "body": "**Important:** …" }
  ]
}
```

```bash
gh api "repos/{owner}/{repo}/pulls/N/reviews" --method POST --input /path/to/review.json
```

- `event` is always `COMMENT`.
- `line` must be in the diff, or GitHub refuses the whole review. Findings elsewhere go into `body`. For a removed line, use `"side": "LEFT"`.
- One comment for each finding. When the same mistake is in several places, comment on the first and name the others.
- Use a `suggestion` block only when it repairs the finding completely and is a few lines long.
- A problem that an attacker could use does not go into a public comment. Tell the person, who reports it as `SECURITY.md` says.
- No word about an AI as author (`CLAUDE.md`, Authorship).

Then give the person the link that GitHub returned.
