# YouTube Music: каталог и быстрый стрим

## Цель
Починить каталог YouTube Music (альбомы/артисты/год/трек) в OpenSubsonic API и ускорить получение потока.

## Готово, когда
- `search3` для YTM возвращает `artist`, `album`, `song` с реальными InnerTube-id (внутри БД) и стабильными Subsonic-id (наружу).
- `getArtist`, `getAlbum`, `getAlbumInfo`, `getSong`, `getMusicDirectory` работают для YTM-идентификаторов.
- Год и номер трека доступны; жанры не выдумываются (YouTube Music их не отдаёт), `getGenres` не меняется.
- `stream` получает прямой URL через InnerTube `player` (~0.3 с) с fallback на yt-dlp; чанк 1 МиБ, конвейер 4.
- `cargo check`, `cargo clippy`, `cargo test` проходят; сервер отвечает на `search3`, `getAlbum`, `getArtist`, `stream`.

## Ограничения
- Вариант B (дисковый кэш обложек / ETag) исключён.
- Наружные Subsonic-id альбомов не меняются: `ytm-album-<sha1(artist\nalbum)[..5]>`.
- Новый `ytm-artist-<sha1(name)[..5]>`; реальные InnerTube-id (`MPREb_…`, `UC…`) хранятся отдельно.
- Виртуальный корень «YouTube Music» (`ytm`) остаётся в `getIndexes`/`getArtists`.
- Новые зависимости не добавляются.

## Задачи
1. `src/db.rs`: `ytm_tracks.year/track`, `ytm_albums`, `ytm_artists`, индексы, бэкфилл. Проверка: `cargo check`.
2. `src/ytm/innertube.rs`: `Song` получает `artist_id/album_id/year/track`; парсеры результатов поиска альбомов/артистов, страницы альбома, страницы артиста, год из `MPTC`; `player` принимает `videoDetails` при не-OK статусе. Проверка: unit-тесты парсеров + `cargo test ytm::innertube`.
3. `src/ytm/mod.rs`: `artist_id_for`, upsert каталога, `albums/album_by_id/album_tracks`, live-enrich, `track_json` с реальными id/годом/треком. Проверка: unit-тесты id-хелперов + `cargo test ytm`.
4. `src/subsonic/mod.rs`: `search3` (artist/album/song), `getArtist`, `getAlbum`, `getAlbumInfo`, `getSong`, `getMusicDirectory`. Проверка: `cargo test subsonic`.
5. `src/ytm/mod.rs` (вариант C): быстрый резолв InnerTube `player` с пробой диапазона, fallback yt-dlp; чанк 1 МиБ, конвейер 4, фоновая закачка отложена. Проверка: `cargo test ytm` + замер TTFB.
6. `README.md`: новые id и механика стрима. Проверка: `cargo check && cargo clippy && cargo test`.

## Риски
- InnerTube может менять структуру ответов — парсеры держатся за `navigationEndpoint`/`flexColumns`, а не за индексы.
- У анонимного `player` статус бывает `UNPLAYABLE`, но метаданные заполнены.
- Диапазон CDN >1 МиБ отвечает 403 — размер чанка фиксирован 1 МиБ.
