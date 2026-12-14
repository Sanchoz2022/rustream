#!/usr/bin/env python3
"""ytmusicapi sidecar for rustream.

Rustream talks to this tiny HTTP service for YouTube Music metadata
(albums, artists, single tracks) and for the user's personal library
(playlists, likes, history). The Rust server keeps its own InnerTube client
as a fallback, so this process may be stopped at any time.

Authenticated endpoints use the cookies of the calling profile, passed in
the `X-YTM-Cookies` header (a raw `a=b; c=d` header value). The optional
`YTM_COOKIES` environment variable is used only when no header is sent, so
a single-account deployment keeps working as before.

Run:  python3 app.py  (listens on 127.0.0.1:8791 by default)

Environment:
  YTM_HOST        bind address (default 127.0.0.1)
  YTM_PORT        port (default 8791)
  YTM_COOKIES     optional browser/oauth json for authenticated requests
  YTM_MB_GENRES   "0" disables MusicBrainz genre enrichment (default on)

Endpoints (JSON):
  GET  /health
  GET  /song/<videoId>
  GET  /album/<browseId>
  GET  /artist/<browseId>
  GET  /search?q=...&filter=songs|albums|artists&limit=20

  GET  /library/playlists?limit=50
  GET  /playlist/<playlistId>?limit=...
  GET  /history
  POST /history        {"videoId": "..."}          -> add to YT history
  POST /rate           {"videoId": "...", "rating": "LIKE|DISLIKE|INDIFFERENT"}
"""

import hashlib
import importlib.metadata
import json
import os
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from ytmusicapi import YTMusic

YTM_LOCK = threading.Lock()
YTM = YTMusic(os.environ["YTM_COOKIES"]) if os.environ.get("YTM_COOKIES") else YTMusic()

# One authenticated client per profile. Bounded: cookies are long-lived, but a
# server with many profiles must not accumulate sessions forever.
_CLIENTS = {}
_CLIENTS_MAX = 8
_CLIENTS_LOCK = threading.Lock()

CACHE_TTL = 3600.0
_cache = {}
_cache_lock = threading.Lock()

MB_ENABLED = os.environ.get("YTM_MB_GENRES", "1") != "0"
MB_USER_AGENT = "Rustream/1.0 (https://github.com/Sanchoz2022/rustream)"
MB_TTL = 7 * 24 * 3600.0
# MusicBrainz allows one request per second and answers 503 when busy. The
# whole genre lookup is bounded so an album page never waits for it forever.
MB_INTERVAL = 1.5
MB_DEADLINE = 3.5
_mb_last_call = 0.0
_mb_down_until = 0.0
_mb_lock = threading.Lock()
_genre_cache = {}
_genre_lock = threading.Lock()


def cached(key, ttl, fn):
    now = time.time()
    with _cache_lock:
        hit = _cache.get(key)
        if hit and hit[0] > now:
            return hit[1]
    value = fn()
    with _cache_lock:
        _cache[key] = (now + ttl, value)
    return value


def ytm_call(fn, *args, **kwargs):
    """Serialise calls into ytmusicapi: one session at a time per process."""
    with YTM_LOCK:
        return fn(*args, **kwargs)


def ytm_for(cookies):
    """Authenticated client for one profile, or the env-configured one.

    Cookies arrive in the `X-YTM-Cookies` header, so a single sidecar serves
    every Rustream profile without storing any credential on disk.
    """
    cookies = (cookies or "").strip()
    if not cookies:
        if os.environ.get("YTM_COOKIES"):
            return YTM
        raise PermissionError("authentication required: send X-YTM-Cookies")
    key = hashlib.sha256(cookies.encode("utf-8")).hexdigest()
    with _CLIENTS_LOCK:
        client = _CLIENTS.get(key)
        if client is None:
            client = YTMusic({"cookie": cookies})
            if len(_CLIENTS) >= _CLIENTS_MAX:
                _CLIENTS.pop(next(iter(_CLIENTS)))
            _CLIENTS[key] = client
        return client


def _mb_request(path, deadline):
    """GET a MusicBrainz path before `deadline`, retrying while it is busy.

    MusicBrainz answers 503 both when it is overloaded and when requests
    arrive too close together. Retrying helps, but the caller still needs a
    predictable upper bound: genre tags must never hold an album page hostage.
    """
    global _mb_last_call, _mb_down_until
    while True:
        now = time.time()
        if now >= deadline:
            raise TimeoutError("musicbrainz deadline exceeded")
        with _mb_lock:
            wait = MB_INTERVAL - (time.time() - _mb_last_call)
            if wait > 0:
                if time.time() + wait >= deadline:
                    raise TimeoutError("musicbrainz deadline exceeded")
                time.sleep(wait)
            request = urllib.request.Request(
                "https://musicbrainz.org/ws/2/" + path,
                headers={"User-Agent": MB_USER_AGENT, "Accept": "application/json"},
            )
            try:
                timeout = max(1.0, min(4.0, deadline - time.time()))
                with urllib.request.urlopen(request, timeout=timeout) as response:
                    return json.load(response)
            except urllib.error.HTTPError as error:
                if error.code != 503:
                    raise
                # Stop asking a busy MusicBrainz for a few minutes: every
                # album would otherwise pay the same retry budget.
                _mb_down_until = time.time() + 300
                if time.time() + 1.5 >= deadline:
                    raise
                time.sleep(1.5)
            finally:
                _mb_last_call = time.time()


def itunes_genre(artist, album):
    """Primary genre from the iTunes Search API (no key, very reliable).

    Used as a fallback when MusicBrainz is busy or has no release group.
    Only an exact album title with a matching artist is accepted, so a
    similar-looking release never gets someone else's genre.
    """
    query = urllib.parse.quote("%s %s" % (artist, album))
    request = urllib.request.Request(
        "https://itunes.apple.com/search?term=%s&entity=album&limit=10&country=US"
        % query,
        headers={"User-Agent": MB_USER_AGENT},
    )
    with urllib.request.urlopen(request, timeout=3) as response:
        data = json.load(response)

    def norm(text):
        return " ".join((text or "").lower().split())

    wanted_album = norm(album)
    wanted_artist = norm(artist)
    for item in data.get("results") or []:
        if norm(item.get("collectionName")) != wanted_album:
            continue
        if wanted_artist not in norm(item.get("artistName")):
            continue
        genre = (item.get("primaryGenreName") or "").strip()
        if genre:
            return genre
    return None


def mb_genre(artist, album):
    """Best-effort genre for an album, from iTunes then MusicBrainz.

    iTunes answers in ~0.3 s and is the fast, reliable source; MusicBrainz
    adds richer tags but is often busy (503), so it is only asked when
    iTunes does not know the release. Returns (genre, unavailable), where
    `unavailable` means a transient failure rather than a real absence: the
    caller must retry later instead of pinning an empty genre for a week.
    """
    if not MB_ENABLED or not artist or not album:
        return None, False

    key = (artist.lower(), album.lower())
    now = time.time()
    with _genre_lock:
        hit = _genre_cache.get(key)
        if hit and hit[0] > now:
            return hit[1], hit[2]

    deadline = now + MB_DEADLINE

    def lookup():
        if time.time() < _mb_down_until:
            raise TimeoutError("musicbrainz is busy")
        query = 'releasegroup:"%s" AND artist:"%s"' % (
            album.replace('"', " "),
            artist.replace('"', " "),
        )
        search = _mb_request(
            "release-group/?query=%s&fmt=json&limit=1" % urllib.parse.quote(query),
            deadline,
        )
        groups = search.get("release-groups") or []
        if not groups:
            return None
        group_id = groups[0].get("id")
        if not group_id:
            return None
        data = _mb_request("release-group/%s?inc=genres&fmt=json" % group_id, deadline)
        names = [
            g.get("name", "").strip()
            for g in data.get("genres") or []
            if g.get("name") and (g.get("count") or 0) > 0
        ]
        return ", ".join(dict.fromkeys(names)) or None

    value = None
    itunes_failed = False
    try:
        value = itunes_genre(artist, album)
    except Exception:
        itunes_failed = True
    mb_failed = False
    if not value:
        try:
            value = lookup()
        except Exception:
            mb_failed = True
    # A failed lookup is not a fact: remember it for minutes, not a week.
    # When both sources answered and neither knows the album, the absence is
    # real and may be cached for the full TTL.
    unavailable = not value and (mb_failed or itunes_failed)
    ttl = MB_TTL if not unavailable else 600.0
    with _genre_lock:
        _genre_cache[key] = (time.time() + ttl, value, unavailable)
    return value, unavailable


def thumb_url(thumbnails):
    if not thumbnails:
        return ""
    last = thumbnails[-1]
    return last.get("url") or "" if isinstance(last, dict) else ""


def artists_of(items):
    result = []
    for item in items or []:
        name = (item or {}).get("name") or ""
        if not name:
            continue
        result.append({"name": name, "id": item.get("id") or ""})
    return result


def join_artists(items):
    return ", ".join(a["name"] for a in artists_of(items))


def parse_duration(item):
    seconds = item.get("duration_seconds")
    if isinstance(seconds, int) and seconds > 0:
        return seconds
    text = item.get("length") or item.get("duration") or ""
    parts = str(text).split(":")
    try:
        numbers = [int(p) for p in parts]
    except ValueError:
        return 0
    total = 0
    for number in numbers:
        total = total * 60 + number
    return total


def normalize_track(item):
    album = item.get("album")
    if isinstance(album, dict):
        album_name = album.get("name") or ""
        album_id = album.get("id") or ""
    else:
        album_name = album or ""
        album_id = ""
    year = item.get("year")
    try:
        year = int(year) if year else None
    except (TypeError, ValueError):
        year = None
    return {
        "videoId": item.get("videoId") or "",
        "title": item.get("title") or "",
        "artists": artists_of(item.get("artists")),
        "album": album_name,
        "albumId": album_id,
        "year": year,
        "durationSeconds": parse_duration(item),
        "thumbnail": thumb_url(item.get("thumbnail") or item.get("thumbnails")),
        "trackNumber": item.get("trackNumber"),
        "isAvailable": item.get("isAvailable", True),
    }


def normalize_album(data, browse_id):
    artists = artists_of(data.get("artists"))
    artist_name = ", ".join(a["name"] for a in artists) or data.get("artist") or ""
    tracks = []
    for item in data.get("tracks") or []:
        track = normalize_track(item)
        if not track["album"]:
            track["album"] = data.get("title") or ""
        if not track["albumId"]:
            track["albumId"] = browse_id
        if not track["artists"]:
            track["artists"] = artists
        if not track["thumbnail"]:
            track["thumbnail"] = thumb_url(data.get("thumbnails"))
        tracks.append(track)
    year = data.get("year")
    try:
        year = int(year) if year else None
    except (TypeError, ValueError):
        year = None
    duration_seconds = data.get("duration_seconds")
    if not isinstance(duration_seconds, int):
        duration_seconds = sum(t["durationSeconds"] for t in tracks)
    genre, genre_unavailable = mb_genre(artist_name, data.get("title") or "")
    return {
        "browseId": browse_id,
        "title": data.get("title") or "",
        "year": year,
        "genre": genre,
        "genreUnavailable": genre_unavailable,
        "albumType": data.get("type") or "",
        "artists": artists,
        "trackCount": data.get("trackCount") or len(tracks),
        "durationSeconds": duration_seconds,
        "thumbnail": thumb_url(data.get("thumbnails")),
        "description": data.get("description") or "",
        "tracks": tracks,
    }


def album_refs(section):
    refs = []
    for item in (section or {}).get("results") or []:
        browse_id = item.get("browseId") or ""
        if not browse_id:
            continue
        year = item.get("year")
        try:
            year = int(year) if year else None
        except (TypeError, ValueError):
            year = None
        refs.append(
            {
                "browseId": browse_id,
                "title": item.get("title") or "",
                "year": year,
                "type": item.get("type") or "",
                "thumbnail": thumb_url(item.get("thumbnails")),
            }
        )
    return refs


def normalize_artist(data):
    return {
        "name": data.get("name") or "",
        "description": data.get("description") or "",
        "thumbnail": thumb_url(data.get("thumbnails")),
        "albums": album_refs(data.get("albums")),
        "singles": album_refs(data.get("singles")),
    }


def normalize_search_item(item):
    result_type = item.get("resultType") or ""
    if result_type in ("song", "video"):
        track = normalize_track(item)
        track["resultType"] = result_type
        return track
    if result_type == "album":
        year = item.get("year")
        try:
            year = int(year) if year else None
        except (TypeError, ValueError):
            year = None
        return {
            "resultType": "album",
            "browseId": item.get("browseId") or "",
            "title": item.get("title") or "",
            "artist": item.get("artist") or "",
            "year": year,
            "type": item.get("type") or "",
            "thumbnail": thumb_url(item.get("thumbnails")),
        }
    if result_type == "artist":
        return {
            "resultType": "artist",
            "browseId": item.get("browseId") or "",
            "name": item.get("artist") or "",
            "thumbnail": thumb_url(item.get("thumbnails")),
        }
    return None


def parse_count(value):
    try:
        return int(value or 0)
    except (TypeError, ValueError):
        return 0


def normalize_playlist_ref(item):
    """One entry of the user's library (`get_library_playlists`)."""
    return {
        "playlistId": item.get("playlistId") or "",
        "title": item.get("title") or "",
        "count": parse_count(item.get("count")),
        "owner": item.get("owner") or "",
        "thumbnail": thumb_url(item.get("thumbnails")),
    }


def normalize_playlist(data, playlist_id, limit=None):
    tracks = []
    for item in data.get("tracks") or []:
        track = normalize_track(item)
        if not track["videoId"]:
            continue
        tracks.append(track)
        if limit is not None and len(tracks) >= limit:
            break
    return {
        "playlistId": playlist_id,
        "title": data.get("title") or "",
        "owner": data.get("owner") or "",
        "description": data.get("description") or "",
        "thumbnail": thumb_url(data.get("thumbnails")),
        "trackCount": len(tracks),
        "tracks": tracks,
    }


def normalize_history_item(item):
    track = normalize_track(item)
    track["played"] = item.get("played") or ""
    return track


class Handler(BaseHTTPRequestHandler):
    server_version = "rustream-ytm-sidecar"

    def log_message(self, fmt, *args):  # noqa: A003 - silence access log
        pass

    def send_json(self, status, payload):
        body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def cookies(self):
        return self.headers.get("X-YTM-Cookies") or ""

    def body_json(self):
        length = int(self.headers.get("Content-Length") or 0)
        if length <= 0 or length > 1_000_000:
            return {}
        raw = self.rfile.read(length).decode("utf-8") or "{}"
        return json.loads(raw)

    def do_GET(self):  # noqa: N802 - http.server API
        parsed = urllib.parse.urlparse(self.path)
        parts = [p for p in parsed.path.split("/") if p]
        query = urllib.parse.parse_qs(parsed.query)
        try:
            if parts == ["health"]:
                self.send_json(
                    200,
                    {
                        "ok": True,
                        "version": importlib.metadata.version("ytmusicapi"),
                        "authenticated": bool(os.environ.get("YTM_COOKIES")),
                    },
                )
                return
            if len(parts) == 2 and parts[0] == "song":
                track = cached(
                    ("song", parts[1]),
                    CACHE_TTL,
                    lambda: normalize_track(
                        (
                            ytm_call(
                                YTMusic.get_watch_playlist,
                                YTM,
                                videoId=parts[1],
                                limit=1,
                            ).get("tracks")
                            or [{}]
                        )[0]
                    ),
                )
                if not track.get("videoId"):
                    self.send_json(404, {"error": "track not found"})
                    return
                self.send_json(200, track)
                return
            if len(parts) == 2 and parts[0] == "album":
                album = cached(
                    ("album", parts[1]),
                    CACHE_TTL,
                    lambda: normalize_album(
                        ytm_call(YTMusic.get_album, YTM, parts[1]), parts[1]
                    ),
                )
                self.send_json(200, album)
                return
            if len(parts) == 2 and parts[0] == "artist":
                artist = cached(
                    ("artist", parts[1]),
                    CACHE_TTL,
                    lambda: normalize_artist(
                        ytm_call(YTMusic.get_artist, YTM, parts[1])
                    ),
                )
                self.send_json(200, artist)
                return
            if parts == ["search"]:
                text = (query.get("q") or [""])[0].strip()
                if not text:
                    self.send_json(400, {"error": "q is required"})
                    return
                filter_name = (query.get("filter") or [None])[0] or None
                if filter_name not in (None, "songs", "albums", "artists"):
                    self.send_json(400, {"error": "unsupported filter"})
                    return
                limit = min(max(int((query.get("limit") or ["20"])[0]), 1), 100)
                results = cached(
                    ("search", text, filter_name, limit),
                    CACHE_TTL,
                    lambda: [
                        item
                        for item in (
                            normalize_search_item(r)
                            for r in ytm_call(
                                YTMusic.search,
                                YTM,
                                text,
                                filter=filter_name,
                                limit=limit,
                            )
                        )
                        if item
                    ],
                )
                self.send_json(200, {"results": results})
                return
            if parts == ["library", "playlists"]:
                limit = min(max(int((query.get("limit") or ["50"])[0]), 1), 500)
                client = ytm_for(self.cookies())
                items = ytm_call(YTMusic.get_library_playlists, client, limit=limit)
                self.send_json(
                    200,
                    {
                        "playlists": [
                            normalize_playlist_ref(item) for item in items or []
                        ]
                    },
                )
                return
            if len(parts) == 2 and parts[0] == "playlist":
                limit_text = (query.get("limit") or [""])[0].strip()
                limit = int(limit_text) if limit_text else None
                if limit is not None:
                    limit = min(max(limit, 1), 5000)
                client = ytm_for(self.cookies())
                data = ytm_call(YTMusic.get_playlist, client, parts[1], limit=limit)
                self.send_json(200, normalize_playlist(data, parts[1], limit))
                return
            if parts == ["history"]:
                client = ytm_for(self.cookies())
                items = ytm_call(YTMusic.get_history, client)
                self.send_json(
                    200,
                    {
                        "tracks": [
                            normalize_history_item(item)
                            for item in items or []
                            if item.get("videoId")
                        ]
                    },
                )
                return
            self.send_json(404, {"error": "unknown endpoint"})
        except PermissionError as error:
            self.send_json(401, {"error": str(error)})
        except Exception as error:  # noqa: BLE001 - report upstream failures as 502
            self.send_json(502, {"error": str(error)})

    def do_POST(self):  # noqa: N802 - http.server API
        parsed = urllib.parse.urlparse(self.path)
        parts = [p for p in parsed.path.split("/") if p]
        try:
            body = self.body_json()
            if parts == ["history"]:
                video_id = (body.get("videoId") or "").strip()
                if not video_id:
                    self.send_json(400, {"error": "videoId is required"})
                    return
                client = ytm_for(self.cookies())

                def add():
                    song = ytm_call(YTMusic.get_song, client, video_id)
                    response = ytm_call(YTMusic.add_history_item, client, song)
                    status = getattr(response, "status_code", 204)
                    if status != 204:
                        raise RuntimeError("YouTube answered %s" % status)
                    return True

                add()
                self.send_json(200, {"ok": True})
                return
            if parts == ["rate"]:
                video_id = (body.get("videoId") or "").strip()
                rating = (body.get("rating") or "").strip().upper()
                if not video_id or rating not in (
                    "LIKE",
                    "DISLIKE",
                    "INDIFFERENT",
                ):
                    self.send_json(
                        400,
                        {
                            "error": "videoId and rating "
                            "(LIKE|DISLIKE|INDIFFERENT) are required"
                        },
                    )
                    return
                client = ytm_for(self.cookies())
                ytm_call(YTMusic.rate_song, client, videoId=video_id, rating=rating)
                self.send_json(200, {"ok": True})
                return
            self.send_json(404, {"error": "unknown endpoint"})
        except PermissionError as error:
            self.send_json(401, {"error": str(error)})
        except Exception as error:  # noqa: BLE001 - report upstream failures as 502
            self.send_json(502, {"error": str(error)})


def main():
    host = os.environ.get("YTM_HOST", "127.0.0.1")
    port = int(os.environ.get("YTM_PORT", "8791"))
    server = ThreadingHTTPServer((host, port), Handler)
    server.daemon_threads = True
    print("ytm sidecar listening on %s:%d" % (host, port), flush=True)
    server.serve_forever()


if __name__ == "__main__":
    main()
