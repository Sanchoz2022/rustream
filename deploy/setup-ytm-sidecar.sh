#!/bin/sh
# Runs inside the LXC: installs the ytmusicapi sidecar into /opt/ytm-sidecar
# and points rustream's config at it. The sidecar files must already be
# unpacked into $DIR (deploy.sh pushes a tarball first).
set -e
DIR="${1:-/opt/ytm-sidecar}"
CONFIG="${2:-/opt/rustream/config.toml}"
PORT="${YTM_SIDECAR_PORT:-8791}"

command -v python3 >/dev/null 2>&1 || apt-get install -y -qq python3 >/dev/null 2>&1

mkdir -p "$DIR"
# Debian ставит venv без pip, пока не установлен python3-venv. Проверяем
# именно наличие pip в окружении, а не импорт модуля venv.
if ! python3 -m venv "$DIR/venv" >/dev/null 2>&1 || [ ! -x "$DIR/venv/bin/pip" ]; then
  apt-get update -qq >/dev/null 2>&1 || true
  apt-get install -y -qq python3-venv python3-pip >/dev/null 2>&1
  rm -rf "$DIR/venv"
  python3 -m venv "$DIR/venv"
fi
"$DIR/venv/bin/python" -m pip install --quiet --upgrade pip >/dev/null 2>&1 || true
"$DIR/venv/bin/python" -m pip install --quiet -r "$DIR/requirements.txt"

install -m 0644 "$DIR/ytm-sidecar.service" /etc/systemd/system/ytm-sidecar.service
systemctl daemon-reload
systemctl enable ytm-sidecar >/dev/null 2>&1 || true
systemctl restart ytm-sidecar

if [ -f "$CONFIG" ] && ! grep -q '^ytm_sidecar_url' "$CONFIG"; then
  printf 'ytm_sidecar_url = "http://127.0.0.1:%s"\n' "$PORT" >> "$CONFIG"
fi

# Wait for the first successful health response (up to ~15 s).
i=0
while [ "$i" -lt 15 ]; do
  if curl -fsS "http://127.0.0.1:$PORT/health" >/dev/null 2>&1; then
    break
  fi
  i=$((i + 1))
  sleep 1
done
curl -fsS "http://127.0.0.1:$PORT/health" || {
  echo "ytm sidecar did not start" >&2
  systemctl --no-pager --lines=20 status ytm-sidecar >&2 || true
  exit 1
}
echo
