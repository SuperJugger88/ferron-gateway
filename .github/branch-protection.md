# Suggested GitHub Rulesets

Settings → Rules → Rulesets.

## `main`

- Include `refs/heads/main`
- Block force pushes & deletions
- PR required: 1 approval, dismiss stale, resolve conversations
- Required checks: `quality`, `security`, `image`
- Linear history

## Tags

- `v*` → `Publish` workflow + environment `release`
