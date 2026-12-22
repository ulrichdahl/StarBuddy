# Updating StarBuddy

How to bring a running instance up to date. Initial setup, reverse proxies,
Coolify configuration and troubleshooting live in [HOSTING.md](HOSTING.md);
this file is only about updates — what runs, what to watch, and the upgrades
that need care.

## Automatic (recommended, self-hosted)

`scripts/update.sh` pulls the repo; when there are new commits it dumps the
database, rebuilds, rolls the stack, migrates, and re-registers slash
commands. It exits silently when up to date and locks against overlapping
runs. Schedule it:

```sh
crontab -e
# nightly at 04:17, log kept alongside the data
17 4 * * * /srv/starbuddy/StarBuddy/scripts/update.sh >> /srv/starbuddy/update.log 2>&1
```

## Manual (self-hosted)

```sh
cd /srv/starbuddy/StarBuddy && ./scripts/update.sh
```

## Coolify

`update.sh` is not used on Coolify — redeploying from the UI (or the push
webhook) replaces the stack itself. Everything below that assumes
`docker compose` on a checkout translates to Coolify's *Redeploy*; the
database facts (volume names, superuser) differ, see HOSTING.md §4b.

## PostgreSQL major upgrades

A new PostgreSQL major refuses to start on an older data directory, so a jump
like 17 → 18 has to move the data. `update.sh` does that by itself: it notices
the pulled compose file pins a different major, keeps the pre-update dump it
always takes, wipes the old data, starts the new server on an empty directory
and restores the dump before the rest of the stack comes up.

The 18 image also moves where the data lives: it mounts at
`/var/lib/postgresql` and keeps the cluster under a versioned subdirectory
(`postgres/18/docker/`), so one directory can hold several majors side by
side — which is what makes `pg_upgrade --link` possible later. The compose
file is already switched over; when managing mounts by hand, follow it.

On Coolify, or when updating by hand, do it once manually instead:

```sh
# 1. dump the running stack — pg_dumpall, so roles and every database come
#    back even when the entrypoint recreates the default user and database
docker exec <db-container> pg_dumpall -U <superuser> | gzip > pg-old.sql.gz
# 2. switch db to the new major image (and backup to
#    prodrigestivill/postgres-backup-local:<major>), then EMPTY the old
#    volume before the new container starts — see the trap below
# 3. start db, wait for healthy, restore
gunzip -c pg-old.sql.gz | docker exec -i <db-container> psql -q -U <superuser> -d postgres
docker compose exec -T app php artisan migrate --force
```

Recreating with the old volume still in place is the trap: the new image
refuses the old layout, the container restarts in a loop, and the deployment
fails as unhealthy (this is exactly how the production 17→18 deploy failed on
2026-12-08). Empty the volume before the new container starts — on Coolify
that is a one-off between steps 2 and 3:

```sh
docker run --rm -v <project>_pg-data:/var/lib/postgresql \
  alpine find /var/lib/postgresql -mindepth 1 -delete
```

Two host-specific facts from that deploy, worth checking before the next one:

- The superuser is not necessarily `postgres` — on the Coolify host it is
  `starmaker`, and `pg_dumpall -U postgres` fails with *role does not exist*.
- The entrypoint recreates `POSTGRES_USER`/`POSTGRES_DB` from the environment
  on a fresh volume, so the dump's `CREATE ROLE`/`CREATE DATABASE` for those
  names error out harmlessly; everything else (tables, other roles) restores.

**Idea for the next major (not built yet):** a one-shot `pg-upgrade` service
in `docker-compose.yml` that `db` waits on
(`depends_on: pg-upgrade: condition: service_completed_successfully`), so the
migration above happens automatically on every platform, Coolify included.
Design sketch, worked out 2026-12-08:

- The service mounts the docker socket and the `pg-data` volume, and runs a
  small script (baked into a tiny image built from `docker/`, since Coolify
  relocates bind mounts — see the note on `web` in docker-compose.yml).
- It reads the data major from the volume (`PG_VERSION` at the root for ≤17,
  under `<major>/docker` for 18+) and compares with the target image's major.
  Equal or newer: exit 0, `db` starts immediately — a no-op on every ordinary
  deploy.
- Older: throwaway container on the old major's image dumps (`pg_dumpall`,
  superuser via a `PG_DUMP_USER`-style env), wipes the volume from a root
  container, starts a throwaway container on the target image to init fresh
  and restores, exits 0. Any failure leaves the volume untouched and the
  deployment fails loudly.
- That makes `update.sh`'s host-side migration and this container the same
  logic in two places; the script can be shared or `update.sh` can defer to it.

## Rollback

```sh
git checkout vX.Y.Z
sm build && sm up -d
# restore the pre-update dump from data/backups/ if a migration changed data
```

A PostgreSQL downgrade is the hard direction: the old major cannot read the
new major's data directory at all, so rollback across a major means restoring
the pre-update dump into a freshly initialized old-major volume. The
pre-update dump `update.sh` keeps (and the nightly `backups/` dumps) are what
make that possible — take one before any major bump.