#!/usr/bin/env bash
# StarBuddy auto-updater — safe to run from cron.
#
# Pulls the configured branch from GitHub; if nothing changed, exits
# quietly. Otherwise: dumps the database, pulls, rebuilds images, rolls the
# stack — carrying the data across itself when the pull bumps the PostgreSQL
# major — runs migrations, re-registers bot slash commands, prunes old
# images. All output is timestamped for cron logs.
#
#   crontab -e:
#   17 4 * * *  /srv/starbuddy/StarBuddy/scripts/update.sh >> /srv/starbuddy/update.log 2>&1
#
# Environment overrides:
#   STARBUDDY_COMPOSE   compose command (default: production file pair)
#   STARBUDDY_BRANCH    branch to track (default: main)
#
# Flags:
#   --force             rebuild and roll the stack even when already on the
#                       latest commit (e.g. after a manual `git pull`, which
#                       leaves the images built from the old checkout)

set -euo pipefail

FORCE=0
for arg in "$@"; do
    case "$arg" in
        --force) FORCE=1 ;;
        *) echo "unknown argument: $arg" >&2; exit 2 ;;
    esac
done

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_DIR"

# Host data directory (database + dumps). Installs that keep it as plain
# directories get docker-compose.hostdata.yml added automatically, with the
# path made absolute (Docker's bind driver requires that).
DATA_DIR=$(grep -E '^STAR(BUDDY|MAKER)_DATA_DIR=' .env | head -1 | cut -d= -f2- || true)
DATA_DIR=${DATA_DIR:-./data}
COMPOSE_FILES="-f docker-compose.yml"
if [ -d "$DATA_DIR/postgres" ]; then
    export STARBUDDY_DATA_DIR
    STARBUDDY_DATA_DIR=$(cd "$DATA_DIR" && pwd)
    DATA_DIR=$STARBUDDY_DATA_DIR
    mkdir -p "$DATA_DIR/backups"
    COMPOSE_FILES="$COMPOSE_FILES -f docker-compose.hostdata.yml"
fi
COMPOSE=${STARBUDDY_COMPOSE:-"docker compose $COMPOSE_FILES"}
BRANCH=${STARBUDDY_BRANCH:-main}

log() { printf '[%s] %s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$*"; }

# Never run two updates at once (cron overlap, manual + cron, …).
exec 9>"$REPO_DIR/.update.lock"
if ! flock -n 9; then
    log "another update is already running — skipping"
    exit 0
fi

# Tags too: the version string comes from `git describe`.
git fetch --quiet --tags origin "$BRANCH"
LOCAL=$(git rev-parse HEAD)
REMOTE=$(git rev-parse "origin/$BRANCH")

if [ "$LOCAL" = "$REMOTE" ] && [ "$FORCE" = 0 ]; then
    exit 0 # up to date — stay silent for cron
fi

if [ "$LOCAL" = "$REMOTE" ]; then
    log "forced rebuild at ${LOCAL:0:9}"
else
    log "updating ${LOCAL:0:9} -> ${REMOTE:0:9}"
fi

# Pre-update database dump, kept next to the nightly backups.
mkdir -p "$DATA_DIR/backups"
DUMP="$DATA_DIR/backups/pre-update-$(date +%Y%m%d-%H%M%S).sql.gz"
DB_USER=$(grep -E '^DB_USERNAME=' .env | cut -d= -f2- || true)
DB_NAME=$(grep -E '^DB_DATABASE=' .env | cut -d= -f2- || true)
if $COMPOSE ps --status running db --quiet 2>/dev/null | grep -q .; then
    $COMPOSE exec -T db pg_dump -U "${DB_USER:-starbuddy}" "${DB_NAME:-starbuddy}" | gzip > "$DUMP"
    log "database dumped to $DUMP"
else
    log "warning: db container not running — skipping pre-update dump"
fi

git pull --ff-only --quiet origin "$BRANCH"

# A PostgreSQL major upgrade cannot start on an older data directory — the
# new server refuses it outright. If the pulled compose file pins a different
# major than the data on disk (or the running container), the dump taken
# above is the migration: wipe the data, let the new server initialise fresh,
# and pour the dump back in before anything else connects.
PG_MIGRATE=0
DB_CONTAINER=$($COMPOSE ps -aq db 2>/dev/null || true)
OLD_MAJOR=""
if [ -n "$DB_CONTAINER" ]; then
    RUN_IMAGE=$(docker inspect --format '{{.Config.Image}}' "$DB_CONTAINER" 2>/dev/null || true)
    OLD_MAJOR=${RUN_IMAGE#postgres:}
    OLD_MAJOR=${OLD_MAJOR%%[.-]*}
fi
# Only trust it when it really is a number; a stopped host-data install keeps
# its version in the data directory instead. 17 and older keep PG_VERSION at
# the root; 18+ under <major>/docker/.
if ! [[ "$OLD_MAJOR" =~ ^[0-9]+$ ]]; then
    OLD_MAJOR=""
    for f in "$DATA_DIR/postgres/PG_VERSION" "$DATA_DIR/postgres"/*/docker/PG_VERSION; do
        if [ -f "$f" ]; then
            OLD_MAJOR=$(cat "$f")
            break
        fi
    done
fi
NEW_MAJOR=$(sed -nE 's/^ *image: postgres:([0-9]+).*/\1/p' docker-compose.yml | head -1)
if [ -n "$OLD_MAJOR" ] && [ -n "$NEW_MAJOR" ] && [ "$OLD_MAJOR" != "$NEW_MAJOR" ]; then
    if [ -s "$DUMP" ]; then
        PG_MIGRATE=1
        log "postgres $OLD_MAJOR → $NEW_MAJOR upgrade: migrating via the pre-update dump"
    else
        log "ERROR: postgres $OLD_MAJOR → $NEW_MAJOR needs a dump to migrate from, but none was taken"
        log "migrate by hand (HOSTING.md §6), then run the update again"
        exit 1
    fi
fi

if [ "$PG_MIGRATE" = 1 ]; then
    PG_VOLUME=""
    if [ -n "$DB_CONTAINER" ]; then
        # The old container was created with the old mount path; accept both.
        PG_VOLUME=$(docker inspect --format '{{range .Mounts}}{{if or (eq .Destination "/var/lib/postgresql/data") (eq .Destination "/var/lib/postgresql")}}{{.Name}}{{end}}{{end}}' "$DB_CONTAINER" 2>/dev/null || true)
    fi
    # -s stops it first: compose rm leaves running containers alone.
    $COMPOSE rm -sf db >/dev/null 2>&1 || true
    # The host-data directory first: there the volume is only a wrapper around
    # it, and removing the wrapper would leave the old data in place. The wipe
    # runs through a throwaway container: the directory belongs to the
    # container's postgres user, which an ordinary host user cannot remove.
    if [ -d "$DATA_DIR/postgres" ]; then
        docker run --rm -v "$DATA_DIR:/data" "postgres:$NEW_MAJOR-alpine" rm -rf /data/postgres
        mkdir -p "$DATA_DIR/postgres"
    elif [ -n "$PG_VOLUME" ]; then
        docker volume rm "$PG_VOLUME"
    else
        log "ERROR: cannot identify the database volume to wipe — migrate by hand (HOSTING.md §6)"
        exit 1
    fi
    log "old database data removed"
fi

# Shown in every surface's footer: "0.1.6+8 (0da88ca)" style from git describe.
export STARBUDDY_VERSION
STARBUDDY_VERSION=$(git describe --tags --always 2>/dev/null | sed -E 's/^v//; s/-([0-9]+)-g([0-9a-f]+)$/+\1 (\2)/')
log "building images (version $STARBUDDY_VERSION)"
$COMPOSE build --pull --quiet

if [ "$PG_MIGRATE" = 1 ]; then
    # Bring the database up alone first: fresh init, then the dump goes back
    # in before the app, queue or anything else can connect to it.
    log "starting postgres $NEW_MAJOR on an empty data directory"
    $COMPOSE up -d db
    for _ in $(seq 1 60); do
        if $COMPOSE exec -T db pg_isready -U "${DB_USER:-starbuddy}" -d "${DB_NAME:-starbuddy}" -q 2>/dev/null; then
            break
        fi
        sleep 2
    done
    log "restoring $DUMP"
    gunzip -c "$DUMP" | $COMPOSE exec -T db psql -q -v ON_ERROR_STOP=1 --single-transaction -U "${DB_USER:-starbuddy}" "${DB_NAME:-starbuddy}"
    log "database restored"
fi

log "rolling the stack"
$COMPOSE up -d --remove-orphans

log "running migrations"
$COMPOSE exec -T app php artisan migrate --force
# Reference data shipped in the repo (scan signatures) — cheap, idempotent.
$COMPOSE exec -T app php artisan starbuddy:sync-scan-signatures >/dev/null 2>&1 || log "warning: sync-scan-signatures failed"

# Slash-command registration is an idempotent PUT; keep it current.
$COMPOSE run --rm bot node dist/register-commands.js >/dev/null 2>&1 \
    && log "bot slash commands re-registered" \
    || log "warning: slash-command registration failed (bot token/network?)"

docker image prune -f --filter "until=168h" >/dev/null
log "update to ${REMOTE:0:9} complete"
