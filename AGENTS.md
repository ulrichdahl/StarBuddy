# AGENTS.md

Notes for AI agents working in this repository.

## Deploying and updating

**Read [UPDATING.md](UPDATING.md) before anything that touches a running
instance** — the production server, Coolify, `scripts/update.sh`, or a
PostgreSQL major upgrade. It is the canonical procedure: what the auto-updater
does, the manual path, the Coolify-specific differences, the volume-wipe trap
on major jumps, and the rollback rules. Do not improvise a deployment from
`docker-compose.yml` alone; the compose file says what runs, UPDATING.md says
how to move a live instance between versions without losing data.

Initial server setup (first install, reverse proxy, Coolify configuration,
backup extraction) is in [HOSTING.md](HOSTING.md); its §6 points back to
UPDATING.md for everything after the first start.

## Repository map

- `backend/` — Laravel API (PHP), the source of truth for data and rules.
- `bot/` — Discord bot (TypeScript).
- `client/` — Tauri desktop app; `client/src-tauri/` is the Rust side.
- `frontend/` — the SPA served by the `web` container.
- `docker-compose.yml` — production stack; `docker-compose.override.yml` —
  local development only.
- `scripts/update.sh` — the self-hosted auto-updater described in UPDATING.md.

## Conventions

- Work lands on `develop`; `main` carries releases only and a push to it
  deploys production, so `main` moves through pull requests merged with
  `--merge`.
- Dependency updates go one crate/image per commit with the reason in the
  message; infrastructure-only bumps get no CHANGELOG entry (CHANGELOG.md is
  user-facing).
- `client/src-tauri/ocr/NOTICE.md` ties OCR reading quality to the exact
  bundled `.rten` model files — do not replace them.