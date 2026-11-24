# Branching & release

Trunk-based development + short-lived PRs (GitHub Flow).

## Branches

| Branch | Purpose | Protection |
|---|---|---|
| `main` | always releasable | required checks, no direct push |
| `feat/*`, `fix/*`, `chore/*` | short-lived work | PR → `main` |
| `release/x.y` | optional harden window | same checks as `main` |
| tags `v*` | immutable releases | publish only |

## Rules for `main`

1. Squash or rebase merge (linear history).
2. Required checks: `quality`, `security`, `image`.
3. ≥1 approval / CODEOWNERS.
4. Conversations resolved.
5. No force-push; no deletion.

## Other branches

- `feat/<slug>`, `fix/<slug>`, `chore/<slug>`
- Days, not weeks; rebase onto `main` often
- PR runs CI + Build (no registry push)
- Publish **never** on PR branches

## Release

```text
main → tag v0.1.0 → Publish (build → push → Syft SBOM → cosign sign/attest)
```

`publish.yml` only on `push` tags `v*` or manual `workflow_dispatch`.
