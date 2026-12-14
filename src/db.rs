use anyhow::Result;
use sqlx::{sqlite::SqliteConnectOptions, SqlitePool};
use std::str::FromStr;

pub async fn init(db_path: &str) -> Result<SqlitePool> {
    let options = SqliteConnectOptions::from_str(db_path)?
        .create_if_missing(true)
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
        .busy_timeout(std::time::Duration::from_secs(10));

    let pool = SqlitePool::connect_with(options).await?;
    Ok(pool)
}

/// Migrated in-memory database. One connection, because every SQLite
/// `:memory:` connection is a separate database.
#[cfg(test)]
pub async fn test_pool() -> SqlitePool {
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("in-memory sqlite");
    run_migrations(&pool).await.expect("migrations");
    pool
}

/// Число прослушиваний по каждому id одним запросом: ранжированию поиска
/// не нужен запрос на каждый трек.
pub async fn play_counts(
    db: &SqlitePool,
    ids: &[String],
) -> Result<std::collections::HashMap<String, i64>> {
    let mut counts = std::collections::HashMap::new();
    if ids.is_empty() {
        return Ok(counts);
    }
    let placeholders = vec!["?"; ids.len()].join(",");
    let sql = format!(
        "SELECT track_id, COUNT(*) FROM plays
         WHERE track_id IN ({placeholders}) GROUP BY track_id"
    );
    let mut query = sqlx::query_as::<_, (String, i64)>(&sql);
    for id in ids {
        query = query.bind(id);
    }
    for (id, count) in query.fetch_all(db).await? {
        counts.insert(id, count);
    }
    Ok(counts)
}

pub async fn run_migrations(pool: &SqlitePool) -> Result<()> {
    migrate_ytm_to_shared_meta(pool).await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS users (
            user_id TEXT PRIMARY KEY,
            username TEXT NOT NULL UNIQUE,
            subsonic_token TEXT NOT NULL DEFAULT '',
            yt_cookies_json TEXT,
            password_hash TEXT NOT NULL DEFAULT '',
            password_enc TEXT NOT NULL DEFAULT '',
            display_name TEXT,
            is_admin INTEGER NOT NULL DEFAULT 0,
            api_key TEXT,
            lastfm_username TEXT,
            lastfm_session_key TEXT,
            lastfm_token TEXT,
            listenbrainz_token TEXT,
            created_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS app_settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS sessions (
            token TEXT PRIMARY KEY,
            user_id TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            expires_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS artists (
            artist_id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            album_count INTEGER DEFAULT 0,
            created_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS albums (
            album_id TEXT PRIMARY KEY,
            artist_id TEXT NOT NULL,
            title TEXT NOT NULL,
            year INTEGER,
            genre TEXT,
            cover_path TEXT,
            track_count INTEGER DEFAULT 0,
            duration_ms INTEGER DEFAULT 0,
            created_at INTEGER NOT NULL,
            FOREIGN KEY (artist_id) REFERENCES artists(artist_id)
        );

        CREATE TABLE IF NOT EXISTS tracks (
            track_id TEXT PRIMARY KEY,
            album_id TEXT NOT NULL,
            artist_id TEXT NOT NULL,
            title TEXT NOT NULL,
            track_number INTEGER,
            duration_ms INTEGER NOT NULL,
            file_path TEXT NOT NULL,
            file_size INTEGER NOT NULL,
            is_cue_virtual INTEGER DEFAULT 0,
            cue_start_ms INTEGER,
            cue_end_ms INTEGER,
            bitrate INTEGER,
            sample_rate INTEGER,
            channels INTEGER,
            suffix TEXT NOT NULL DEFAULT 'flac',
            content_type TEXT NOT NULL DEFAULT 'audio/flac',
            created_at INTEGER NOT NULL,
            FOREIGN KEY (album_id) REFERENCES albums(album_id),
            FOREIGN KEY (artist_id) REFERENCES artists(artist_id)
        );

        CREATE TABLE IF NOT EXISTS playlists (
            playlist_id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            owner TEXT NOT NULL DEFAULT 'admin',
            user_id TEXT,
            comment TEXT,
            created_at INTEGER NOT NULL,
            changed_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS playlist_tracks (
            playlist_id TEXT NOT NULL,
            track_id TEXT NOT NULL,
            position INTEGER NOT NULL,
            PRIMARY KEY (playlist_id, position),
            FOREIGN KEY (playlist_id) REFERENCES playlists(playlist_id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS stars (
            user_id TEXT NOT NULL,
            item_id TEXT NOT NULL,
            item_type TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            PRIMARY KEY (user_id, item_id, item_type)
        );

        -- Какие лайки YouTube Music сервер видел у профиля в прошлый раз:
        -- без этого не отличить «пользователь снял лайк на YouTube» от
        -- «локальный лайк ещё не доехал». confirmed_at = 0 — отправлено, но
        -- YouTube пока не показывает трек в liked.
        CREATE TABLE IF NOT EXISTS ytm_liked (
            user_id TEXT NOT NULL,
            video_id TEXT NOT NULL,
            confirmed_at INTEGER NOT NULL,
            position INTEGER,
            PRIMARY KEY (user_id, video_id)
        );

        -- Явно снятые пользователем лайки YouTube. Сверка не имеет права
        -- выводить «снятие» из отсутствия звезды: звезда пропадает и без
        -- желания пользователя (чистка сканера, сбой записи), и тогда снятие
        -- уезжало в сам аккаунт YouTube. Строка живёт, пока снятие не
        -- доехало до аккаунта.
        CREATE TABLE IF NOT EXISTS ytm_unlikes (
            user_id TEXT NOT NULL,
            video_id TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            PRIMARY KEY (user_id, video_id)
        );

        CREATE TABLE IF NOT EXISTS dislikes (
            user_id TEXT NOT NULL,
            item_id TEXT NOT NULL,
            item_type TEXT NOT NULL DEFAULT 'track',
            created_at INTEGER NOT NULL,
            PRIMARY KEY (user_id, item_id, item_type)
        );

        CREATE TABLE IF NOT EXISTS plays (
            play_id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id TEXT NOT NULL,
            track_id TEXT NOT NULL,
            started_at INTEGER NOT NULL,
            ended_at INTEGER,
            position_ms INTEGER NOT NULL DEFAULT 0,
            duration_ms INTEGER NOT NULL DEFAULT 0,
            completed INTEGER NOT NULL DEFAULT 0,
            scrobbled INTEGER NOT NULL DEFAULT 0,
            source TEXT NOT NULL DEFAULT 'web'
        );

        CREATE TABLE IF NOT EXISTS lyrics_cache (
            track_id TEXT PRIMARY KEY,
            plain TEXT,
            synced TEXT,
            source TEXT NOT NULL,
            fetched_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS ytm_cache (
            ytm_id TEXT PRIMARY KEY,
            user_id TEXT NOT NULL,
            title TEXT NOT NULL,
            artist TEXT NOT NULL,
            duration_ms INTEGER NOT NULL,
            stream_url TEXT NOT NULL,
            cached_file_path TEXT,
            expires_at INTEGER NOT NULL,
            created_at INTEGER NOT NULL,
            FOREIGN KEY (user_id) REFERENCES users(user_id)
        );

        CREATE TABLE IF NOT EXISTS invites (
            code TEXT PRIMARY KEY,
            note TEXT,
            created_by TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            expires_at INTEGER,
            max_uses INTEGER NOT NULL DEFAULT 1,
            uses INTEGER NOT NULL DEFAULT 0,
            is_admin INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS ytm_tracks (
            video_id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            artist TEXT NOT NULL,
            album TEXT NOT NULL DEFAULT '',
            duration_ms INTEGER NOT NULL DEFAULT 0,
            thumbnail TEXT NOT NULL DEFAULT '',
            created_at INTEGER NOT NULL,
            last_used_at INTEGER NOT NULL
        );

        -- Каталог YouTube Music: альбомы и артисты с настоящими id InnerTube
        -- (MPREb_…/UC…), годом и обложкой. Ключи — Subsonic-id (хэш имени),
        -- поэтому он не меняется, когда метаданные уточняются.
        CREATE TABLE IF NOT EXISTS ytm_albums (
            album_id TEXT PRIMARY KEY,
            browse_id TEXT NOT NULL DEFAULT '',
            title TEXT NOT NULL,
            artist TEXT NOT NULL,
            artist_id TEXT NOT NULL DEFAULT '',
            year INTEGER,
            track_count INTEGER NOT NULL DEFAULT 0,
            -- 1 — список треков альбома действительно загружен, и track_count
            -- окончательный (0 тогда означает пустой альбом).
            track_count_confirmed INTEGER NOT NULL DEFAULT 0,
            duration_ms INTEGER NOT NULL DEFAULT 0,
            thumbnail TEXT NOT NULL DEFAULT '',
            created_at INTEGER NOT NULL,
            synced_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS ytm_artists (
            artist_id TEXT PRIMARY KEY,
            browse_id TEXT NOT NULL DEFAULT '',
            name TEXT NOT NULL,
            thumbnail TEXT NOT NULL DEFAULT '',
            description TEXT NOT NULL DEFAULT '',
            created_at INTEGER NOT NULL,
            synced_at INTEGER NOT NULL
        );

        -- Теневая БД: общие метаданные YouTube Music (video_id одинаков для
        -- всех пользователей), а скачанные файлы остаются личными.
        CREATE TABLE IF NOT EXISTS ytm_files (
            user_id TEXT NOT NULL,
            video_id TEXT NOT NULL,
            file_path TEXT NOT NULL,
            file_size INTEGER NOT NULL DEFAULT 0,
            cached_at INTEGER NOT NULL,
            last_used_at INTEGER NOT NULL,
            PRIMARY KEY (user_id, video_id)
        );

        CREATE INDEX IF NOT EXISTS idx_ytm_tracks_used ON ytm_tracks(last_used_at);
        CREATE INDEX IF NOT EXISTS idx_ytm_tracks_artist ON ytm_tracks(artist);
        CREATE INDEX IF NOT EXISTS idx_ytm_albums_artist ON ytm_albums(artist_id);
        CREATE INDEX IF NOT EXISTS idx_ytm_artists_name ON ytm_artists(name);
        CREATE INDEX IF NOT EXISTS idx_ytm_files_used ON ytm_files(last_used_at);
        CREATE INDEX IF NOT EXISTS idx_albums_artist ON albums(artist_id);
        CREATE INDEX IF NOT EXISTS idx_tracks_album ON tracks(album_id);
        CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist_id);
        CREATE INDEX IF NOT EXISTS idx_ytm_user ON ytm_cache(user_id);
        CREATE INDEX IF NOT EXISTS idx_ytm_expires ON ytm_cache(expires_at);
        CREATE INDEX IF NOT EXISTS idx_sessions_user ON sessions(user_id);
        CREATE INDEX IF NOT EXISTS idx_sessions_expires ON sessions(expires_at);
        CREATE INDEX IF NOT EXISTS idx_plays_user_started ON plays(user_id, started_at DESC);
        CREATE INDEX IF NOT EXISTS idx_plays_track ON plays(track_id);
        CREATE INDEX IF NOT EXISTS idx_plays_user_track ON plays(user_id, track_id, started_at DESC);
        CREATE INDEX IF NOT EXISTS idx_dislikes_user ON dislikes(user_id, item_type);

        CREATE TABLE IF NOT EXISTS player_state (
            user_id TEXT PRIMARY KEY,
            payload TEXT NOT NULL,
            updated_at INTEGER NOT NULL
        );

        -- Волна Live: состояние сессии (веса, кулдаун, исключения) живёт в
        -- state_json и переживает перезапуск сервера.
        CREATE TABLE IF NOT EXISTS live_sessions (
            session_id TEXT PRIMARY KEY,
            user_id TEXT NOT NULL,
            mode TEXT NOT NULL DEFAULT 'mixed',
            seed_type TEXT,
            seed_id TEXT,
            created_at INTEGER NOT NULL,
            state_json TEXT NOT NULL DEFAULT '{}'
        );
        CREATE INDEX IF NOT EXISTS idx_live_sessions_user
            ON live_sessions(user_id, created_at DESC);

        CREATE TABLE IF NOT EXISTS live_events (
            event_id INTEGER PRIMARY KEY AUTOINCREMENT,
            session_id TEXT NOT NULL,
            track_id TEXT NOT NULL,
            kind TEXT NOT NULL,
            at_ms INTEGER NOT NULL,
            position_ms INTEGER NOT NULL DEFAULT 0
        );
        CREATE INDEX IF NOT EXISTS idx_live_events_session
            ON live_events(session_id, event_id);

        -- Локальная очередь скробблов. Каждый запрос /rest/scrobble с
        -- submission=true попадает сюда и позже выгружается воркером в
        -- ListenBrainz от имени конкретного пользователя. Треки YouTube
        -- хранятся как 'ytm-<video_id>', локальные — своим track_id.
        CREATE TABLE IF NOT EXISTS scrobbles (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id TEXT NOT NULL,
            track_id TEXT NOT NULL,
            artist TEXT NOT NULL,
            title TEXT NOT NULL,
            album TEXT NOT NULL DEFAULT '',
            mbid TEXT,
            duration_ms INTEGER NOT NULL DEFAULT 0,
            played_at INTEGER NOT NULL,
            synced_to_lb INTEGER NOT NULL DEFAULT 0
        );

        -- Виртуальные плейлисты рекомендаций ListenBrainz: и «createdfor»
        -- (Daily Jams, Weekly Jams, Weekly Exploration) для пользователей со
        -- своим токеном, и lb-radio подборки для пользователей без аккаунта.
        CREATE TABLE IF NOT EXISTS lb_playlists (
            id TEXT PRIMARY KEY,
            user_id TEXT NOT NULL,
            kind TEXT NOT NULL,
            name TEXT NOT NULL,
            comment TEXT,
            source TEXT,
            updated_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS lb_playlist_tracks (
            playlist_id TEXT NOT NULL,
            position INTEGER NOT NULL,
            track_id TEXT NOT NULL,
            mbid TEXT,
            PRIMARY KEY (playlist_id, position),
            FOREIGN KEY (playlist_id) REFERENCES lb_playlists(id) ON DELETE CASCADE
        );

        -- Outbox table for reliable async operations (scrobble, like, playlist sync, YT history)
        CREATE TABLE IF NOT EXISTS outbox (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id TEXT NOT NULL,
            operation TEXT NOT NULL, -- 'scrobble', 'ytm_like', 'ytm_history', 'lb_playlist'
            payload TEXT NOT NULL,   -- JSON payload
            status TEXT NOT NULL DEFAULT 'pending', -- 'pending', 'processing', 'done', 'failed', 'dead_letter'
            attempts INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            next_retry_at INTEGER
        );"#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE INDEX IF NOT EXISTS idx_scrobbles_user_played ON scrobbles(user_id, played_at DESC);
        CREATE INDEX IF NOT EXISTS idx_scrobbles_unsynced ON scrobbles(synced_to_lb, user_id);
        CREATE INDEX IF NOT EXISTS idx_scrobbles_track ON scrobbles(user_id, track_id);
        -- Жёсткий дедуп: оффлайн-кэш клиента может переотправить тот же трек
        -- с тем же временем — вторая запись просто игнорируется.
        CREATE UNIQUE INDEX IF NOT EXISTS idx_scrobbles_dedupe ON scrobbles(user_id, track_id, played_at);
        CREATE INDEX IF NOT EXISTS idx_lb_playlists_user ON lb_playlists(user_id, updated_at);
        CREATE INDEX IF NOT EXISTS idx_outbox_status_retry ON outbox(status, next_retry_at);
        CREATE INDEX IF NOT EXISTS idx_outbox_user ON outbox(user_id, status);
        "#,
    )
    .execute(pool)
    .await?;

    // Add columns introduced after the first release (SQLite has no
    // "ADD COLUMN IF NOT EXISTS", so check the schema first).
    for (table, column, definition) in [
        ("tracks", "suffix", "TEXT NOT NULL DEFAULT 'flac'"),
        (
            "tracks",
            "content_type",
            "TEXT NOT NULL DEFAULT 'audio/flac'",
        ),
        ("albums", "genre", "TEXT"),
        ("users", "password_hash", "TEXT NOT NULL DEFAULT ''"),
        ("users", "password_enc", "TEXT NOT NULL DEFAULT ''"),
        ("users", "display_name", "TEXT"),
        ("users", "is_admin", "INTEGER NOT NULL DEFAULT 0"),
        ("users", "api_key", "TEXT"),
        ("users", "lastfm_username", "TEXT"),
        ("users", "lastfm_session_key", "TEXT"),
        ("users", "lastfm_token", "TEXT"),
        ("users", "listenbrainz_token", "TEXT"),
        ("users", "lb_username", "TEXT"),
        ("playlists", "user_id", "TEXT"),
        ("playlists", "synced_at", "INTEGER NOT NULL DEFAULT 0"),
        ("scrobbles", "duration_ms", "INTEGER NOT NULL DEFAULT 0"),
        ("playlists", "remote_count", "INTEGER NOT NULL DEFAULT 0"),
        ("users", "theme", "TEXT"),
        ("users", "ytm_cookies_enc", "TEXT"),
        ("users", "ytm_account", "TEXT"),
        ("users", "ytm_updated_at", "INTEGER"),
        ("users", "scrobble_enabled", "INTEGER NOT NULL DEFAULT 1"),
        ("users", "scrobble_ytm", "INTEGER NOT NULL DEFAULT 1"),
        ("ytm_tracks", "year", "INTEGER"),
        ("ytm_tracks", "track", "INTEGER"),
        ("ytm_tracks", "genre", "TEXT"),
        ("ytm_albums", "genre", "TEXT"),
        ("ytm_albums", "enriched_at", "INTEGER NOT NULL DEFAULT 0"),
        ("ytm_albums", "meta_version", "INTEGER NOT NULL DEFAULT 0"),
        (
            "ytm_albums",
            "track_count_confirmed",
            "INTEGER NOT NULL DEFAULT 0",
        ),
        (
            "ytm_albums",
            "enrich_retry_at",
            "INTEGER NOT NULL DEFAULT 0",
        ),
        ("ytm_artists", "enriched_at", "INTEGER NOT NULL DEFAULT 0"),
        ("ytm_artists", "meta_version", "INTEGER NOT NULL DEFAULT 0"),
        ("ytm_liked", "position", "INTEGER"),
    ] {
        if !column_exists(pool, table, column).await? {
            let sql = format!("ALTER TABLE {} ADD COLUMN {} {}", table, column, definition);
            sqlx::query(&sql).execute(pool).await?;
        }
    }

    // Идемпотентный бэкфилл: у альбомов с известным числом треков список
    // треков уже читали, так что 0 у них означает пустой альбом.
    sqlx::query(
        "UPDATE ytm_albums SET track_count_confirmed = 1
         WHERE track_count > 0 AND track_count_confirmed = 0",
    )
    .execute(pool)
    .await?;

    // Old `stars` table had a primary key of (item_id, item_type), which
    // cannot represent one favourite per user. Rebuild it if necessary.
    if table_exists(pool, "stars").await? && !column_exists(pool, "stars", "user_id").await? {
        sqlx::query("ALTER TABLE stars RENAME TO stars_legacy")
            .execute(pool)
            .await?;
        sqlx::query(
            r#"
            CREATE TABLE stars (
                user_id TEXT NOT NULL,
                item_id TEXT NOT NULL,
                item_type TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                PRIMARY KEY (user_id, item_id, item_type)
            );
            CREATE INDEX IF NOT EXISTS idx_stars_user ON stars(user_id, item_type);
            "#,
        )
        .execute(pool)
        .await?;
    }

    sqlx::query("CREATE UNIQUE INDEX IF NOT EXISTS idx_users_api_key ON users(api_key) WHERE api_key IS NOT NULL")
        .execute(pool)
        .await?;
    sqlx::query("CREATE UNIQUE INDEX IF NOT EXISTS idx_users_username_nocase ON users(username COLLATE NOCASE)")
        .execute(pool)
        .await?;
    sqlx::query("CREATE INDEX IF NOT EXISTS idx_stars_user ON stars(user_id, item_type)")
        .execute(pool)
        .await?;

    backfill_ytm_catalog(pool).await?;

    tracing::info!("Database migrations completed");
    Ok(())
}

/// Каталог YouTube Music появился вместе с колонками `year`/`track`. Старые
/// треки теневой БД знают только названия артиста и альбома, поэтому для них
/// создаются записи каталога с теми же id, что использует Subsonic-каталог.
/// Операция идемпотентна: повторный запуск ничего не меняет.
async fn backfill_ytm_catalog(pool: &SqlitePool) -> Result<()> {
    let rows: Vec<(String, String, i64, i64, i64)> = sqlx::query_as(
        "SELECT artist,
                CASE WHEN album = '' THEN ? ELSE album END AS album_title,
                COUNT(*), COALESCE(SUM(duration_ms), 0), MIN(created_at)
         FROM ytm_tracks GROUP BY artist, album_title",
    )
    .bind(crate::ytm::NO_ALBUM)
    .fetch_all(pool)
    .await?;

    let now = chrono::Utc::now().timestamp();
    let mut tx = pool.begin().await?;
    for (artist, album, count, duration_ms, created) in rows {
        let album_id = crate::ytm::album_id_for(&artist, &album);
        let artist_id = crate::ytm::artist_id_for(&artist);
        sqlx::query(
            "INSERT INTO ytm_albums
                 (album_id, browse_id, title, artist, artist_id, year, track_count,
                  duration_ms, thumbnail, created_at, synced_at)
             VALUES (?, '', ?, ?, ?, NULL, ?, ?, '', ?, ?)
             ON CONFLICT (album_id) DO UPDATE SET
                 track_count = excluded.track_count,
                 duration_ms = excluded.duration_ms",
        )
        .bind(&album_id)
        .bind(&album)
        .bind(&artist)
        .bind(&artist_id)
        .bind(count)
        .bind(duration_ms)
        .bind(created)
        .bind(now)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO ytm_artists (artist_id, browse_id, name, thumbnail, description, created_at, synced_at)
             VALUES (?, '', ?, '', '', ?, ?)
             ON CONFLICT (artist_id) DO NOTHING",
        )
        .bind(&artist_id)
        .bind(&artist)
        .bind(created)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn table_exists(pool: &SqlitePool, table: &str) -> Result<bool> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT name FROM sqlite_master WHERE type = 'table' AND name = ?")
            .bind(table)
            .fetch_optional(pool)
            .await?;
    Ok(row.is_some())
}

/// Ранние версии хранили метаданные YouTube Music в таблице
/// `ytm_tracks(user_id, video_id, …, file_path, …)` — по копии на профиль.
/// Метаданные у трека YouTube одни для всех, поэтому теперь они живут в
/// общей таблице `ytm_tracks(video_id, …)`, а скачанные файлы — в личной
/// `ytm_files(user_id, video_id, …)`. Миграция переносит данные один раз.
async fn migrate_ytm_to_shared_meta(pool: &SqlitePool) -> Result<()> {
    if !table_exists(pool, "ytm_tracks").await?
        || !column_exists(pool, "ytm_tracks", "user_id").await?
    {
        return Ok(());
    }

    sqlx::query("ALTER TABLE ytm_tracks RENAME TO ytm_tracks_user")
        .execute(pool)
        .await?;
    sqlx::query(
        r#"
        CREATE TABLE ytm_tracks (
            video_id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            artist TEXT NOT NULL,
            album TEXT NOT NULL DEFAULT '',
            duration_ms INTEGER NOT NULL DEFAULT 0,
            thumbnail TEXT NOT NULL DEFAULT '',
            created_at INTEGER NOT NULL,
            last_used_at INTEGER NOT NULL
        );

        CREATE TABLE ytm_files (
            user_id TEXT NOT NULL,
            video_id TEXT NOT NULL,
            file_path TEXT NOT NULL,
            file_size INTEGER NOT NULL DEFAULT 0,
            cached_at INTEGER NOT NULL,
            last_used_at INTEGER NOT NULL,
            PRIMARY KEY (user_id, video_id)
        );
        "#,
    )
    .execute(pool)
    .await?;
    sqlx::query(
        r#"
        INSERT OR REPLACE INTO ytm_tracks
            (video_id, title, artist, album, duration_ms, thumbnail, created_at, last_used_at)
        SELECT video_id, title, artist, album, MAX(duration_ms), thumbnail, MIN(created_at), MAX(last_used_at)
        FROM ytm_tracks_user GROUP BY video_id
        "#,
    )
    .execute(pool)
    .await?;
    sqlx::query(
        r#"
        INSERT OR REPLACE INTO ytm_files
            (user_id, video_id, file_path, file_size, cached_at, last_used_at)
        SELECT user_id, video_id, file_path, COALESCE(file_size, 0), created_at, last_used_at
        FROM ytm_tracks_user WHERE file_path IS NOT NULL
        "#,
    )
    .execute(pool)
    .await?;
    sqlx::query("DROP TABLE ytm_tracks_user")
        .execute(pool)
        .await?;
    sqlx::query("CREATE INDEX IF NOT EXISTS idx_ytm_tracks_used ON ytm_tracks(last_used_at)")
        .execute(pool)
        .await?;
    tracing::info!("Migrated YouTube Music cache to the shared metadata layer");
    Ok(())
}

async fn column_exists(pool: &SqlitePool, table: &str, column: &str) -> Result<bool> {
    let rows: Vec<(i64, String)> = sqlx::query_as(&format!(
        "SELECT cid, name FROM pragma_table_info('{}')",
        table
    ))
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().any(|(_, name)| name == column))
}

// A local library track row; only the fields streaming needs.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Track {
    pub title: String,
    pub file_path: String,
    pub is_cue_virtual: bool,
    pub cue_start_ms: Option<i64>,
    pub cue_end_ms: Option<i64>,
    pub content_type: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn migrates_per_user_ytm_cache_to_shared_meta() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query(
            r#"CREATE TABLE ytm_tracks (
                user_id TEXT NOT NULL,
                video_id TEXT NOT NULL,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                album TEXT NOT NULL DEFAULT '',
                duration_ms INTEGER NOT NULL DEFAULT 0,
                thumbnail TEXT NOT NULL DEFAULT '',
                file_path TEXT,
                file_size INTEGER,
                created_at INTEGER NOT NULL,
                last_used_at INTEGER NOT NULL,
                PRIMARY KEY (user_id, video_id)
            );"#,
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            r#"INSERT INTO ytm_tracks
                (user_id, video_id, title, artist, album, duration_ms, thumbnail,
                 file_path, file_size, created_at, last_used_at)
               VALUES
                ('u1', 'abc', 'Song', 'Artist', 'Album', 1000, 'thumb', '/cache/abc.m4a', 42, 1, 5),
                ('u2', 'abc', 'Song', 'Artist', 'Album', 1000, 'thumb', NULL, NULL, 2, 7)"#,
        )
        .execute(&pool)
        .await
        .unwrap();

        run_migrations(&pool).await.unwrap();

        // Метаданные слились в одну общую строку (последнее обращение — u2).
        let row: (String, i64) =
            sqlx::query_as("SELECT artist, last_used_at FROM ytm_tracks WHERE video_id = 'abc'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(row.0, "Artist");
        assert_eq!(row.1, 7);

        // Файлы переехали в личную таблицу и привязаны к владельцу.
        let file: (String, i64) = sqlx::query_as(
            "SELECT file_path, file_size FROM ytm_files WHERE user_id = 'u1' AND video_id = 'abc'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(file.0, "/cache/abc.m4a");
        assert_eq!(file.1, 42);
        let u2_files: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM ytm_files WHERE user_id = 'u2'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(u2_files, 0);

        // Повторный запуск миграций ничего не ломает.
        run_migrations(&pool).await.unwrap();
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ytm_tracks")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
    }

    #[tokio::test]
    async fn migrations_create_scrobble_queue_and_lb_playlists() {
        let pool = test_pool().await;

        let columns: Vec<(String,)> = sqlx::query_as("SELECT name FROM pragma_table_info('users')")
            .fetch_all(&pool)
            .await
            .unwrap();
        assert!(columns.iter().any(|(name,)| name == "lb_username"));

        // Очередь принимает запись и дедуплицируется по уникальному индексу…
        sqlx::query(
            "INSERT INTO scrobbles (user_id, track_id, artist, title, album, played_at)
             VALUES ('u1', 'ytm-abc', 'A', 'T', '', 1000)",
        )
        .execute(&pool)
        .await
        .unwrap();
        let unsynced: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM scrobbles WHERE synced_to_lb = 0")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(unsynced, 1);

        // …а плейлисты рекомендаций переживают перезапись (ON DELETE CASCADE).
        sqlx::query(
            "INSERT INTO lb_playlists (id, user_id, kind, name, updated_at)
             VALUES ('lb-u1-unlistened', 'u1', 'unlistened', 'LB: mix', 1)",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO lb_playlist_tracks (playlist_id, position, track_id) VALUES ('lb-u1-unlistened', 0, 'ytm-abc')",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("UPDATE lb_playlists SET name = 'LB: mix v2' WHERE id = 'lb-u1-unlistened'")
            .execute(&pool)
            .await
            .unwrap();
        let tracks: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM lb_playlist_tracks")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(tracks, 1);
    }

    #[tokio::test]
    async fn mirrored_playlists_are_marked_and_isolated_from_local_ones() {
        let pool = test_pool().await;
        let columns: Vec<(String,)> =
            sqlx::query_as("SELECT name FROM pragma_table_info('playlists')")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert!(columns.iter().any(|(name,)| name == "synced_at"));
        assert!(columns.iter().any(|(name,)| name == "remote_count"));

        for (id, user) in [
            ("ytm-pl-PL1", "u1"),
            ("0123456789abcdef", "u1"),
            ("ytm-pl-PL2", "u2"),
        ] {
            sqlx::query(
                "INSERT INTO playlists
                     (playlist_id, name, owner, user_id, created_at, changed_at,
                      synced_at, remote_count)
                 VALUES (?, 'P', 'o', ?, 1, 1, 1, 3)",
            )
            .bind(id)
            .bind(user)
            .execute(&pool)
            .await
            .unwrap();
        }

        // The mirror query never reaches local playlists.
        let mirrored: Vec<(String,)> = sqlx::query_as(
            "SELECT playlist_id FROM playlists
             WHERE user_id = ? AND playlist_id LIKE 'ytm-pl-%'",
        )
        .bind("u1")
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(mirrored, vec![("ytm-pl-PL1".to_string(),)]);
    }
}
