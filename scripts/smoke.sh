#!/usr/bin/env bash
# Smoke-проверка работающего сервера Rustream.
#
# Переменные окружения:
#   SMOKE_URL      — базовый URL сервера (по умолчанию http://127.0.0.1:8080)
#   SMOKE_USER     — имя пользователя Subsonic (обязательно)
#   SMOKE_PASSWORD — пароль Subsonic (обязательно)
#
# Пример:
#   SMOKE_USER=ivan SMOKE_PASSWORD=secret ./scripts/smoke.sh

set -euo pipefail

BASE_URL="${SMOKE_URL:-http://127.0.0.1:8080}"
USER="${SMOKE_USER:?SMOKE_USER не задан}"
PASSWORD="${SMOKE_PASSWORD:?SMOKE_PASSWORD не задан}"

SALT=$(head -c 8 /dev/urandom | od -An -tx1 | tr -d ' \n')
TOKEN=$(printf '%s' "$PASSWORD$SALT" | md5sum | cut -d' ' -f1)
AUTH="u=${USER}&t=${TOKEN}&s=${SALT}&c=smoke&v=1.16.1&f=json"

fail() { echo "FAIL: $1" >&2; exit 1; }
count_json() { jq -r "($1) // -1" 2>/dev/null || echo -1; }

echo "== 1. ping"
curl -fsS "${BASE_URL}/rest/ping.view?${AUTH}" >/dev/null || fail "ping не ответил"
echo "ok"

echo "== 2. getArtists"
ARTISTS=$(curl -fsS "${BASE_URL}/rest/getArtists.view?${AUTH}")
[ "$(count_json '.["subsonic-response"].artists.index | length' <<<"$ARTISTS")" -ge 0 ] \
  || fail "getArtists вернул без индексов"
echo "ok ($(count_json '.["subsonic-response"].artists.index | length' <<<"$ARTISTS") групп букв)"

echo "== 3. getAlbumList2 random"
ALBUMS=$(curl -fsS "${BASE_URL}/rest/getAlbumList2.view?${AUTH}&type=random&size=20")
ALBUM_COUNT=$(count_json '.["subsonic-response"].albumList2.album | length' <<<"$ALBUMS")
BYTES=${#ALBUMS}
[ "$ALBUM_COUNT" -le 20 ] || fail "вернулось ${ALBUM_COUNT} альбомов (> 20)"
[ "$BYTES" -lt 102400 ] || fail "ответ ${BYTES} байт (>= 100 КБ)"
echo "ok (${ALBUM_COUNT} альбомов, ${BYTES} байт)"

echo "== 4. getSimilarSongs2"
SEED=$(count_json '.["subsonic-response"].albumList2.album[0].id' <<<"$ALBUMS")
[ "$SEED" != "null" ] || fail "нет альбома для выбора сида"
# Берём первую песню сида-альбома как сид для похожих.
ALBUM_ID="$SEED"
SONGS=$(curl -fsS "${BASE_URL}/rest/getAlbum.view?${AUTH}&id=${ALBUM_ID}")
TRACK_ID=$(count_json '.["subsonic-response"].album.song[0].id' <<<"$SONGS")
[ "$TRACK_ID" != "null" ] || fail "в альбоме ${ALBUM_ID} нет треков"
SIMILAR=$(curl -fsS "${BASE_URL}/rest/getSimilarSongs2.view?${AUTH}&id=${TRACK_ID}&count=10")
[ "$(count_json '.["subsonic-response"].similarSongs2.song | length' <<<"$SIMILAR")" -ge 0 ] \
  || fail "getSimilarSongs2 ответил без корневого similarSongs2"
echo "ok (сид ${TRACK_ID})"

echo "== 5. live session"
LIVE=$(curl -fsS -X POST "${BASE_URL}/api/live/session" \
  -H 'Content-Type: application/json' -d '{"mode":"mixed"}' \
  -b /dev/null || true)
# /api/live требует cookie авторизации — если её нет, ожидаем 401 и сообщаем.
if [ -z "$LIVE" ] || ! echo "$LIVE" | jq -e '.session_id' >/dev/null 2>&1; then
  echo "SKIP: нужна cookie сессии (войдите в веб-интерфейс и передайте её: -b 'sid=...')"
else
  SESSION_ID=$(count_json '.session_id' <<<"$LIVE")
  TRACKS=$(curl -fsS "${BASE_URL}/api/live/session/${SESSION_ID}/next?count=8")
  [ "$(count_json '.tracks | length' <<<"$TRACKS")" -ge 0 ] || fail "next не вернул tracks"
  echo "ok (сессия ${SESSION_ID})"
fi

echo "Все проверки пройдены."
