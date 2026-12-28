## Summary

<!-- Describe what this PR changes and why. Link related issues (e.g., Fixes #123). -->

## Type of change

- [ ] Bug fix (non-breaking change fixing an issue)
- [ ] New feature (non-breaking change adding functionality)
- [ ] Documentation / Community files
- [ ] Refactor / Performance / Maintenance
- [ ] Breaking change (explain migration impact below)

## Verification

<!-- Describe how you tested this change. Never test against ~/.local/share/eomara. -->

- [ ] `python3 scripts/sync_skills.py --check`
- [ ] `python3 -m unittest discover -s scripts/tests -v`
- [ ] `python3 scripts/check_requirements.py`
- [ ] `cargo fmt --all --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `cd packages/ui && npm test && npm run build`
- [ ] `cd packages/ui && npm run e2e` (if UI/flow changed)
- [ ] Tried in a real browser / desktop app / CLI (for user-facing changes)
- [ ] Tried with a real Ollama model (if prompts changed)

## Checklist

- [ ] Every bug fix includes a test that fails without the fix
- [ ] No real cloud API calls or API keys required in tests
- [ ] Cross-platform safe (no unguarded `std::os::unix`, paths via `tools::real`)
- [ ] Untrusted input wrapped with `guard::wrap_untrusted` where applicable
- [ ] User data queries filter by `user_id` (`404`, not `403`, for foreign rows)
- [ ] Updated `ARCHITECTURE.md` / `README.md` / `docs/` if a module, flow, table, or limit changed
- [ ] Any new dependency is justified in the commit message and PR description
