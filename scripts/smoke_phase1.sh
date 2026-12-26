#!/usr/bin/env bash
# JARVIS PHASE 1 duman testi: gerçek jarvisd + gerçek native jarvis-desktop.
# Yalnızca bu oturumda başlattığı süreçleri yönetir; mevcut bir daemon varsa
# çalışmayı reddeder. Wayland/X11 oturumu yoksa UI adımını atlar.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

: "${XDG_RUNTIME_DIR:?XDG_RUNTIME_DIR tanımlı olmalı}"
SOCKET="${JARVIS_SOCKET:-$XDG_RUNTIME_DIR/jarvis/jarvisd.sock}"

if [ -e "$SOCKET" ]; then
    echo "HATA: $SOCKET zaten var; çalışan bir jarvisd olabilir. Duman testi çalıştırılmadı." >&2
    exit 1
fi
if pgrep -x jarvisd >/dev/null 2>&1; then
    echo "HATA: çalışan bir jarvisd süreci var. Duman testi çalıştırılmadı." >&2
    exit 1
fi

cargo build -p jarvisd -p jarvis-desktop >/dev/null

RUNDIR="$(mktemp -d "${TMPDIR:-/tmp}/jarvis-smoke.XXXXXX")"
DAEMON_PID=""
DESKTOP_PID=""

cleanup() {
    if [ -n "$DESKTOP_PID" ] && kill -0 "$DESKTOP_PID" 2>/dev/null; then
        kill -TERM "$DESKTOP_PID" 2>/dev/null || true
        wait "$DESKTOP_PID" 2>/dev/null || true
    fi
    if [ -n "$DAEMON_PID" ] && kill -0 "$DAEMON_PID" 2>/dev/null; then
        kill -TERM "$DAEMON_PID" 2>/dev/null || true
        wait "$DAEMON_PID" 2>/dev/null || true
    fi
    rm -f "$RUNDIR/daemon.log" "$RUNDIR/desktop.log" 2>/dev/null || true
    rmdir "$RUNDIR" 2>/dev/null || true
}
trap cleanup EXIT

./target/debug/jarvisd >"$RUNDIR/daemon.log" 2>&1 &
DAEMON_PID=$!

for _ in $(seq 1 100); do
    [ -S "$SOCKET" ] && break
    if ! kill -0 "$DAEMON_PID" 2>/dev/null; then
        echo "HATA: jarvisd başlatılamadı:" >&2
        cat "$RUNDIR/daemon.log" >&2
        exit 1
    fi
    sleep 0.05
done
[ -S "$SOCKET" ] || { echo "HATA: socket oluşmadı" >&2; exit 1; }

DMODE="$(stat -c '%a' "$(dirname "$SOCKET")")"
SMODE="$(stat -c '%a' "$SOCKET")"
[ "$SMODE" = "600" ] || { echo "HATA: socket izni $SMODE (600 beklenirdi)" >&2; exit 1; }
echo "PASS: daemon ayakta, socket=$SOCKET izin=$SMODE dizin_izni=$DMODE"

probe_health() {
    python3 - "$SOCKET" <<'PY'
import json, socket, sys
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.settimeout(2)
s.connect(sys.argv[1])
s.sendall(b'{"version":1,"request_id":"req_smoke","type":"health.get"}\n')
data = s.recv(65536).decode()
s.close()
r = json.loads(data)
assert r["version"] == 1, r
assert r["request_id"] == "req_smoke", r
assert r["status"] == "success", r
h = r["payload"]["health"]
assert h["status"] == "ok" and h["service"] == "jarvisd", h
print(h["version"], h["pid"], h["uptime_ms"])
PY
}
echo "PASS: health.get -> $(probe_health)"

if [ -z "${WAYLAND_DISPLAY:-}" ] && [ -z "${DISPLAY:-}" ]; then
    echo "NOT VERIFIED: grafik oturum yok; native UI adımı atlandı."
else
    JARVIS_LOG=info ./target/debug/jarvis-desktop >"$RUNDIR/desktop.log" 2>&1 &
    DESKTOP_PID=$!
    for _ in $(seq 1 500); do
        grep -q 'ui.ready' "$RUNDIR/desktop.log" 2>/dev/null && break
        if ! kill -0 "$DESKTOP_PID" 2>/dev/null; then
            echo "HATA: jarvis-desktop erken sonlandı:" >&2
            cat "$RUNDIR/desktop.log" >&2
            exit 1
        fi
        sleep 0.01
    done
    grep -q 'ui.ready' "$RUNDIR/desktop.log" || { echo "HATA: ui.ready görülmedi" >&2; cat "$RUNDIR/desktop.log" >&2; exit 1; }
    sleep 2.5
    kill -0 "$DESKTOP_PID" 2>/dev/null || { echo "HATA: desktop çalışmıyor" >&2; exit 1; }
    echo "PASS: native UI açıldı ve ui.ready bildirdi"

    kill -TERM "$DESKTOP_PID"
    wait "$DESKTOP_PID" 2>/dev/null || true
    DESKTOP_PID=""
    sleep 0.3
    kill -0 "$DAEMON_PID" 2>/dev/null || { echo "HATA: desktop kapanınca daemon da öldü" >&2; exit 1; }
    echo "PASS: desktop kapatıldıktan sonra daemon çalışıyor: $(probe_health)"
fi

kill -TERM "$DAEMON_PID"
set +e
wait "$DAEMON_PID"
DAEMON_RC=$?
set -e
DAEMON_PID=""
[ "$DAEMON_RC" -eq 0 ] || { echo "HATA: daemon çıkış kodu $DAEMON_RC" >&2; cat "$RUNDIR/daemon.log" >&2; exit 1; }
[ ! -e "$SOCKET" ] || { echo "HATA: SIGTERM sonrası socket kaldı" >&2; exit 1; }
echo "PASS: daemon temiz kapandı (rc=0) ve socket kaldırıldı"
echo "PHASE 1 SMOKE: PASS"
