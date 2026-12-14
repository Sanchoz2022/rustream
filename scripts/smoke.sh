#!/usr/bin/env bash
# Smoke-проверка работающего сервера Rustream.
#
# Переменные окружения:
#   SMOKE_URL      — базовый URL сервера (по умолчанию http://127.0.0.1:8080)
#   SMOKE_USER     — имя пользователя Subsonic (обязательно)
#   SMOKE_PASSWORD — пароль Subsonic (обязательно)
#
#   SMOKE_SESSION  — значение cookie rustream_session для live (необязательно)
#   SMOKE_ARTIST   — имя видимого исполнителя для проверки search3 и getArtist
#   SMOKE_OLD_ALBUM — прежний ID слитого альбома для проверки getAlbum
# Пример:
#   SMOKE_USER=ivan SMOKE_PASSWORD=secret ./scripts/smoke.sh

set -euo pipefail
export LC_ALL=C  # размеры JSON в байтах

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
jq -e '.["subsonic-response"].artists.index | type == "array"' <<<"$ARTISTS" >/dev/null || fail "getArtists без индексов"
jq -e 'all(.["subsonic-response"].artists.index[].artist[]; .id != "ytm" and (.id | startswith("ytm-group-") | not))' <<<"$ARTISTS" >/dev/null || fail "Виртуальный артист в каталоге"
[ "${#ARTISTS}" -lt 204800 ] || fail "getArtists >= 200 КБ"
echo "ok ($(count_json '.["subsonic-response"].artists.index | length' <<<"$ARTISTS") групп букв)"

if [ -n "${SMOKE_ARTIST:-}" ]; then
  ARTIST_ID=$(jq -er --arg name "$SMOKE_ARTIST" '[.["subsonic-response"].artists.index[].artist[] | select(.name == $name)] | select(length == 1) | .[0].id' <<<"$ARTISTS") || fail "В каталоге нужен один $SMOKE_ARTIST"
  PAGE=$(curl -fsSG "${BASE_URL}/rest/getArtist.view?${AUTH}" --data-urlencode "id=$ARTIST_ID")
  [ "${#PAGE}" -lt 204800 ] || fail "getArtist >= 200 КБ"
  jq -e '.["subsonic-response"].artist.album | length > 0 and all(.[]; .songCount > 0 and (.releaseTypes | length > 0))' <<<"$PAGE" >/dev/null || fail "Нет релизов или их типов"
  SEARCH=$(curl -fsSG "${BASE_URL}/rest/search3.view?${AUTH}" --data-urlencode "query=$SMOKE_ARTIST")
  jq -e --arg name "$SMOKE_ARTIST" 'any(.["subsonic-response"].searchResult3.artist[]; .name == $name)' <<<"$SEARCH" >/dev/null || fail "search3 не нашёл $SMOKE_ARTIST"
  echo "ok ($SMOKE_ARTIST, ${#PAGE} байт)"
fi
if [ -n "${SMOKE_OLD_ALBUM:-}" ]; then
  PAGE=$(curl -fsSG "${BASE_URL}/rest/getAlbum.view?${AUTH}" --data-urlencode "id=$SMOKE_OLD_ALBUM")
  [ "${#PAGE}" -lt 204800 ] || fail "getAlbum >= 200 КБ"
  jq -e --arg old "$SMOKE_OLD_ALBUM" '.["subsonic-response"].album | .id != $old and (.song | length > 0) and (.id as $id | all(.song[]; .albumId == $id))' <<<"$PAGE" >/dev/null || fail "Не удалось открыть прежний ID альбома"
  echo "ok ($SMOKE_OLD_ALBUM, ${#PAGE} байт)"
fi

echo "== 3. getAlbumList2 random"
ALBUMS=$(curl -fsS "${BASE_URL}/rest/getAlbumList2.view?${AUTH}&type=random&size=20")
ALBUM_COUNT=$(count_json '.["subsonic-response"].albumList2.album | length' <<<"$ALBUMS")
BYTES=${#ALBUMS}
[ "$ALBUM_COUNT" -le 20 ] || fail "вернулось ${ALBUM_COUNT} альбомов (> 20)"
[ "$BYTES" -lt 102400 ] || fail "ответ ${BYTES} байт (>= 100 КБ)"
echo "ok (${ALBUM_COUNT} альбомов, ${BYTES} байт)"

echo "== 4. getSimilarSongs2"
SEED=$(count_json '.["subsonic-response"].albumList2.album[0].id' <<<"$ALBUMS")
[ "$SEED" != "-1" ] || fail "нет альбома для выбора сида"
# Берём первую песню сида-альбома как сид для похожих.
ALBUM_ID="$SEED"
SONGS=$(curl -fsS "${BASE_URL}/rest/getAlbum.view?${AUTH}&id=${ALBUM_ID}")
TRACK_ID=$(count_json '.["subsonic-response"].album.song[0].id' <<<"$SONGS")
[ "$TRACK_ID" != "-1" ] || fail "в альбоме ${ALBUM_ID} нет треков"
SIMILAR=$(curl -fsS "${BASE_URL}/rest/getSimilarSongs2.view?${AUTH}&id=${TRACK_ID}&count=10")
[ "$(count_json '.["subsonic-response"].similarSongs2.song | length' <<<"$SIMILAR")" -ge 0 ] \
  || fail "getSimilarSongs2 ответил без корневого similarSongs2"
echo "ok (сид ${TRACK_ID})"

echo "== 5. live session"
if [ -z "${SMOKE_SESSION:-}" ]; then
  echo "SKIP: задайте SMOKE_SESSION для проверки live"
else
  COOKIE="rustream_session=${SMOKE_SESSION}"
  LIVE=$(curl -fsS -b "$COOKIE" -X POST "${BASE_URL}/api/live/session" -H 'Content-Type: application/json' -d '{"mode":"mixed"}')
  jq -e '.session_id' <<<"$LIVE" >/dev/null || fail "нет session_id"
  SESSION_ID=$(count_json '.session_id' <<<"$LIVE")
  TRACKS=$(curl -fsS -b "$COOKIE" "${BASE_URL}/api/live/session/${SESSION_ID}/next?count=8")
  [ "$(count_json '.tracks | length' <<<"$TRACKS")" -ge 0 ] || fail "next не вернул tracks"
  echo "ok (сессия ${SESSION_ID})"
fi

echo "Все проверки пройдены."
