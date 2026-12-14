//! Shared catalog identity. All mutations run on the caller's SQLite transaction.
use super::{album_id_for, artist_id_for, normalize_key, ARTIST_NAME, NO_ALBUM};
use anyhow::Result;
use sqlx::{SqliteConnection, SqlitePool};
use std::sync::OnceLock;

pub static EXCEPTIONS: OnceLock<Vec<String>> = OnceLock::new();

pub fn split_names(mut input: &str) -> Vec<String> {
    let exceptions = EXCEPTIONS.get_or_init(crate::config::artist_exceptions);
    let mut names = Vec::new();
    while !input.is_empty() {
        input = input.trim_start_matches([',', ' ', '&']);
        if input.is_empty() {
            break;
        }
        let len = exceptions
            .iter()
            .filter_map(|s| {
                let prefix = input.get(..s.len())?;
                let rest = input[s.len()..].trim_start();
                (!s.is_empty()
                    && prefix.to_lowercase() == s.to_lowercase()
                    && (rest.is_empty() || rest.starts_with([',', '&'])))
                .then_some(s.len())
            })
            .max()
            .unwrap_or_else(|| {
                input
                    .find(',')
                    .into_iter()
                    .chain(input.find(" & "))
                    .min()
                    .unwrap_or(input.len())
            });
        names.push(input[..len].trim().to_owned());
        input = &input[len..];
    }
    names
}

pub fn release_hint(hint: &str) -> Option<&'static str> {
    match hint.trim().to_lowercase().as_str() {
        "single" | "сингл" => Some("single"),
        "ep" | "мини-альбом" => Some("ep"),
        "album" | "альбом" => Some("album"),
        _ => None,
    }
}
pub fn release(hint: &str, count: i64) -> &'static str {
    release_hint(hint).unwrap_or(match count {
        0 | 1 => "single",
        2..=6 => "ep",
        _ => "album",
    })
}

pub async fn artist(
    c: &mut SqliteConnection,
    name: &str,
    browse: &str,
    now: i64,
) -> Result<String> {
    let key = normalize_key(name);
    let found: Option<String> = sqlx::query_scalar(
        "SELECT artist_id FROM ytm_artists
        WHERE (browse_id=?1 AND ?1!='') OR (name_key=?2 AND (browse_id='' OR ?1=''))
        ORDER BY (browse_id=?1) DESC,artist_id LIMIT 1",
    )
    .bind(browse)
    .bind(&key)
    .fetch_optional(&mut *c)
    .await?;
    let mut id = found.unwrap_or_else(|| artist_id_for(name));
    if !browse.is_empty() && sqlx::query_scalar::<_,bool>(
        "SELECT EXISTS(SELECT 1 FROM ytm_artists WHERE artist_id=? AND browse_id!='' AND browse_id!=?)"
    ).bind(&id).bind(browse).fetch_one(&mut *c).await? {
        id=artist_id_for(browse);
    }
    sqlx::query(
        "INSERT INTO ytm_artists(artist_id,name,browse_id,name_key,created_at,synced_at)
        VALUES(?,?,?,?,?,?) ON CONFLICT(artist_id) DO UPDATE SET
        browse_id=coalesce(nullif(excluded.browse_id,''),ytm_artists.browse_id),
        name_key=excluded.name_key,name=excluded.name",
    )
    .bind(&id)
    .bind(name)
    .bind(browse)
    .bind(key)
    .bind(now)
    .bind(now)
    .execute(c)
    .await?;
    Ok(id)
}

async fn merge(c: &mut SqliteConnection, old: &str, new: &str) -> Result<()> {
    let legacy = old.replacen("ytm-", "yt:", 1);
    for table in ["stars", "dislikes", "ytm_opened"] {
        sqlx::query(&format!(
            "UPDATE OR IGNORE {table} SET item_id=? WHERE item_id IN (?,?)"
        ))
        .bind(new)
        .bind(old)
        .bind(&legacy)
        .execute(&mut *c)
        .await?;
        sqlx::query(&format!("DELETE FROM {table} WHERE item_id IN (?,?)"))
            .bind(old)
            .bind(&legacy)
            .execute(&mut *c)
            .await?;
    }
    sqlx::query("UPDATE plays SET track_id=? WHERE track_id IN (?,?)")
        .bind(new)
        .bind(old)
        .bind(&legacy)
        .execute(&mut *c)
        .await?;
    sqlx::query("UPDATE ytm_tracks SET catalog_id=? WHERE catalog_id=?")
        .bind(new)
        .bind(old)
        .execute(&mut *c)
        .await?;
    sqlx::query("UPDATE ytm_album_aliases SET album_id=? WHERE album_id=?")
        .bind(new)
        .bind(old)
        .execute(&mut *c)
        .await?;
    sqlx::query("INSERT OR REPLACE INTO ytm_album_aliases VALUES(?,?)")
        .bind(old)
        .bind(new)
        .execute(&mut *c)
        .await?;
    sqlx::query("UPDATE ytm_albums AS a SET track_count=max(a.track_count,b.track_count),
        duration_ms=max(a.duration_ms,b.duration_ms),year=coalesce(a.year,b.year),
        genre=coalesce(a.genre,b.genre),thumbnail=coalesce(nullif(a.thumbnail,''),b.thumbnail),
        release_type=coalesce(nullif(a.release_type,''),b.release_type),synced_at=max(a.synced_at,b.synced_at)
        FROM ytm_albums b WHERE a.album_id=? AND b.album_id=?").bind(new).bind(old).execute(&mut *c).await?;
    sqlx::query("DELETE FROM ytm_albums WHERE album_id=?")
        .bind(old)
        .execute(c)
        .await?;
    Ok(())
}

pub async fn identity(
    c: &mut SqliteConnection,
    name: &str,
    title: &str,
    browse: &str,
    preferred: &str,
) -> Result<String> {
    let key = album_id_for(&normalize_key(name), &normalize_key(title));
    let existing: Option<String> = sqlx::query_scalar(
        "SELECT album_id FROM ytm_albums
        WHERE (browse_id=?1 AND ?1!='' AND identity_key!='') OR
        (identity_key=?2 AND (?1='' OR browse_id=''))
        ORDER BY (browse_id=?1) DESC,track_count DESC,album_id LIMIT 1",
    )
    .bind(browse)
    .bind(&key)
    .fetch_optional(&mut *c)
    .await?;
    let id = if let Some(id) = existing {
        id
    } else if !preferred.is_empty() {
        preferred.to_owned()
    } else if sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM ytm_albums WHERE album_id=?1
         UNION ALL SELECT 1 FROM ytm_album_aliases WHERE old_id=?1)",
    )
    .bind(&key)
    .fetch_one(&mut *c)
    .await?
    {
        album_id_for(browse, &key)
    } else {
        key.clone()
    };
    if !preferred.is_empty() && preferred != id {
        merge(c, preferred, &id).await?;
    }
    sqlx::query("UPDATE ytm_albums SET identity_key=?, browse_id=coalesce(nullif(?,''),browse_id) WHERE album_id=?")
        .bind(key).bind(browse).bind(&id).execute(c).await?;
    Ok(id)
}

pub async fn link(
    c: &mut SqliteConnection,
    video: &str,
    credits: &[(String, String)],
    browse: &str,
    now: i64,
) -> Result<()> {
    let (raw, title, previous): (String, String, String) = sqlx::query_as(
        "SELECT artist,coalesce(nullif(album,''),?),catalog_id FROM ytm_tracks WHERE video_id=?",
    )
    .bind(NO_ALBUM)
    .bind(video)
    .fetch_one(&mut *c)
    .await?;
    if raw.is_empty() || raw == ARTIST_NAME {
        return Ok(());
    }
    let fallback;
    let known: Option<(String, String)> = if credits.is_empty() {
        sqlx::query_as(
            "SELECT name,browse_id FROM ytm_artists WHERE name_key=? AND browse_id!='' LIMIT 1",
        )
        .bind(normalize_key(&raw))
        .fetch_optional(&mut *c)
        .await?
    } else {
        None
    };
    let credits = if let Some(known) = known {
        fallback = vec![known];
        &fallback[..]
    } else if credits.is_empty() {
        fallback = split_names(&raw)
            .into_iter()
            .map(|n| (n, String::new()))
            .collect::<Vec<_>>();
        &fallback[..]
    } else {
        credits
    };
    let Some((name, uc)) = credits.first() else {
        return Ok(());
    };
    let owner = artist(c, name, uc, now).await?;
    for (n, id) in credits.iter().skip(1) {
        artist(c, n, id, now).await?;
    }
    let moved = !previous.is_empty()
        && title != NO_ALBUM
        && sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM ytm_albums WHERE album_id=? AND title=?)",
        )
        .bind(&previous)
        .bind(NO_ALBUM)
        .fetch_one(&mut *c)
        .await?;
    let id = if previous.is_empty() || moved {
        identity(c, name, &title, browse, "").await?
    } else if !browse.is_empty()
        && sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM ytm_albums WHERE album_id=? AND browse_id='')",
        )
        .bind(&previous)
        .fetch_one(&mut *c)
        .await?
    {
        identity(c, name, &title, browse, &previous).await?
    } else {
        previous.clone()
    };
    sqlx::query("INSERT INTO ytm_albums(album_id,identity_key,browse_id,title,artist,artist_id,year,thumbnail,created_at,synced_at)
        SELECT ?,?,?,?,?,?,year,thumbnail,created_at,? FROM ytm_tracks WHERE video_id=?
        ON CONFLICT(album_id) DO UPDATE SET browse_id=coalesce(nullif(ytm_albums.browse_id,''),excluded.browse_id),
        year=coalesce(ytm_albums.year,excluded.year), thumbnail=coalesce(nullif(ytm_albums.thumbnail,''),excluded.thumbnail)")
        .bind(&id).bind(album_id_for(&normalize_key(name),&normalize_key(&title))).bind(browse).bind(&title).bind(name).bind(owner).bind(now).bind(video).execute(&mut *c).await?;
    sqlx::query("UPDATE ytm_tracks SET catalog_id=? WHERE video_id=?")
        .bind(&id)
        .bind(video)
        .execute(&mut *c)
        .await?;
    if moved {
        let left: i64 = sqlx::query_scalar("SELECT count(*) FROM ytm_tracks WHERE catalog_id=?")
            .bind(&previous)
            .fetch_one(&mut *c)
            .await?;
        if left == 0 {
            merge(c, &previous, &id).await?;
        } else {
            sqlx::query("UPDATE ytm_albums SET track_count=? WHERE album_id=?")
                .bind(left)
                .bind(previous)
                .execute(&mut *c)
                .await?;
        }
    }
    sqlx::query("UPDATE ytm_albums SET track_count=max(track_count,(SELECT count(*) FROM ytm_tracks WHERE catalog_id=?1)),
        duration_ms=max(duration_ms,(SELECT sum(duration_ms) FROM ytm_tracks WHERE catalog_id=?1)) WHERE album_id=?1")
        .bind(id).execute(c).await?;
    Ok(())
}

pub async fn migrate(db: &SqlitePool) -> Result<()> {
    let mut tx = db.begin().await?;
    let c = &mut *tx;
    sqlx::raw_sql("CREATE TABLE IF NOT EXISTS ytm_album_aliases(old_id TEXT PRIMARY KEY,album_id TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS ytm_opened(user_id TEXT,item_id TEXT,opened_at INTEGER,PRIMARY KEY(user_id,item_id));
        CREATE INDEX IF NOT EXISTS ytm_catalog_tracks ON ytm_tracks(catalog_id);
        CREATE INDEX IF NOT EXISTS ytm_artist_key ON ytm_artists(name_key);
        CREATE INDEX IF NOT EXISTS ytm_artist_browse ON ytm_artists(browse_id);
        CREATE INDEX IF NOT EXISTS ytm_album_key ON ytm_albums(identity_key);
        CREATE INDEX IF NOT EXISTS ytm_album_browse ON ytm_albums(browse_id);").execute(&mut *c).await?;
    let artists: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT artist_id,name,browse_id FROM ytm_artists WHERE name_key='' ORDER BY length(name)",
    )
    .fetch_all(&mut *c)
    .await?;
    for (id, name, uc) in artists {
        let first = if uc.is_empty() {
            split_names(&name).into_iter().next().unwrap_or(name)
        } else {
            // A structured name is atomic. Old joined credits sharing the same
            // channel can be resolved via the shortest known channel label.
            sqlx::query_scalar("SELECT name FROM ytm_artists WHERE browse_id=? ORDER BY length(name),artist_id LIMIT 1").bind(&uc).fetch_one(&mut *c).await?
        };
        sqlx::query("UPDATE ytm_artists SET name=?,name_key=? WHERE artist_id=?")
            .bind(&first)
            .bind(normalize_key(&first))
            .bind(&id)
            .execute(&mut *c)
            .await?;
        if !uc.is_empty() {
            sqlx::query("UPDATE ytm_albums SET artist=? WHERE artist_id=?")
                .bind(first)
                .bind(id)
                .execute(&mut *c)
                .await?;
        }
    }
    let rows: Vec<(String, String, String, String, i64, String)> = sqlx::query_as(
        "SELECT a.album_id,a.artist,a.title,a.browse_id,a.created_at,coalesce(r.browse_id,'')
        FROM ytm_albums a LEFT JOIN ytm_artists r ON r.artist_id=a.artist_id WHERE identity_key=''
        ORDER BY (a.browse_id!='') DESC,track_count DESC,a.album_id",
    )
    .fetch_all(&mut *c)
    .await?;
    for (old, raw, title, browse, created, uc) in rows {
        let name = if uc.is_empty() {
            split_names(&raw).into_iter().next().unwrap_or(raw)
        } else {
            raw
        };
        let owner = artist(c, &name, &uc, created).await?;
        sqlx::query("UPDATE ytm_albums SET artist=?,artist_id=? WHERE album_id=?")
            .bind(&name)
            .bind(owner)
            .bind(&old)
            .execute(&mut *c)
            .await?;
        identity(c, &name, &title, &browse, &old).await?;
    }
    let tracks: Vec<(String, i64)> =
        sqlx::query_as("SELECT video_id,created_at FROM ytm_tracks WHERE catalog_id=''")
            .fetch_all(&mut *c)
            .await?;
    for (video, created) in tracks {
        link(c, &video, &[], "", created).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Open without migrations, including on installations predating release_type.
pub async fn diagnose(path: &str) -> Result<()> {
    use std::{collections::HashMap, str::FromStr};
    let opts = sqlx::sqlite::SqliteConnectOptions::from_str(path)?.read_only(true);
    let pool = SqlitePool::connect_with(opts).await?;
    let mut tx = pool.begin().await?;
    let artists: i64 = sqlx::query_scalar("SELECT count(*) FROM ytm_artists")
        .fetch_one(&mut *tx)
        .await?;
    let typed: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('ytm_albums') WHERE name='release_type')",
    )
    .fetch_one(&mut *tx)
    .await?;
    let rows: Vec<(String, String, i64, String)> = sqlx::query_as(if typed {
        "SELECT artist,title,track_count,release_type FROM ytm_albums"
    } else {
        "SELECT artist,title,track_count,'' FROM ytm_albums"
    })
    .fetch_all(&mut *tx)
    .await?;
    let mut groups = HashMap::new();
    let (mut empty, mut singles) = (0, 0);
    for (name, title, count, hint) in &rows {
        if *count == 0 {
            empty += 1;
        }
        if *count > 0 && release(hint, *count) == "single" {
            singles += 1;
        }
        let first = split_names(name).into_iter().next().unwrap_or_default();
        *groups
            .entry((normalize_key(&first), normalize_key(title)))
            .or_insert(0) += 1;
    }
    println!(
        "{}",
        serde_json::json!({"ytm_albums":rows.len(),"ytm_artists":artists,"empty":empty,"singles":singles,"duplicate_groups":groups.values().filter(|n|**n>1).count()})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn structured_credits_keep_punctuation_and_one_owner() {
        let db = crate::db::test_pool().await;
        let mut tx = db.begin().await.unwrap();
        sqlx::query("INSERT INTO ytm_tracks(video_id,title,artist,album,created_at,last_used_at) VALUES('v','Song','One, Two & Three, Guest','Release',1,1)").execute(&mut *tx).await.unwrap();
        let credits = [
            ("One, Two & Three".into(), "UCmain".into()),
            ("Guest".into(), "UCguest".into()),
        ];
        link(&mut tx, "v", &credits, "MPREb_release", 1)
            .await
            .unwrap();
        let owner = artist(&mut tx, "One, Two & Three", "UCmain", 2)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        let meta = crate::ytm::track_meta(&db, "v").await.unwrap();
        assert_eq!(meta.artist_id, owner);
        assert_eq!(meta.artist, "One, Two & Three, Guest");
        assert_eq!(
            crate::ytm::albums_by_artist(&db, &owner)
                .await
                .unwrap()
                .len(),
            1
        );
        assert!(crate::ytm::albums_by_artist(&db, &artist_id_for("Guest"))
            .await
            .unwrap()
            .is_empty());
    }
    #[test]
    fn protected_names_and_guests() {
        assert_eq!(
            split_names("Tyler, The Creator, Earth, Wind & Fire & Crosby, Stills & Nash, Guest"),
            [
                "Tyler, The Creator",
                "Earth, Wind & Fire",
                "Crosby, Stills & Nash",
                "Guest"
            ]
        );
    }
    #[tokio::test]
    async fn repeated_migration_keeps_references_and_distinct_editions() {
        let db = crate::db::test_pool().await;
        for (i, name) in [
            "Chikoi The Maid",
            "chikoi the maid, A",
            "Chikoi The Maid, B",
            "Chikoi The Maid & C",
        ]
        .iter()
        .enumerate()
        {
            sqlx::query("INSERT INTO ytm_albums(album_id,artist,title,browse_id,track_count,created_at,synced_at) VALUES(?,?,'极限委托',?,1,1,1)")
                .bind(format!("ytm-album-{i}")).bind(name).bind(if i<2{"MPREb_main"}else{""}).execute(&db).await.unwrap();
            sqlx::query("INSERT INTO ytm_tracks(video_id,title,artist,album,created_at,last_used_at) VALUES(?1,?1,?2,'极限委托',1,1)").bind(i.to_string()).bind(name).execute(&db).await.unwrap();
        }
        sqlx::raw_sql(
            "INSERT INTO stars VALUES('u','ytm-album-3','album',1),('u','ytm-album-0','album',2);
            INSERT INTO dislikes VALUES('v','ytm-album-1','album',1);
            INSERT INTO plays(user_id,track_id,started_at) VALUES('u','ytm-album-2',1);",
        )
        .execute(&db)
        .await
        .unwrap();
        for _ in 0..2 {
            crate::db::run_migrations(&db).await.unwrap();
            let a = crate::ytm::album_by_id(&db, "ytm-album-3").await.unwrap();
            assert_eq!(a.id, "ytm-album-0");
            assert_eq!(a.track_count, 4);
            for (table, col, count) in [
                ("stars", "item_id", 1),
                ("dislikes", "item_id", 1),
                ("plays", "track_id", 1),
                ("ytm_album_aliases", "album_id", 3),
                ("ytm_tracks", "catalog_id", 4),
            ] {
                assert_eq!(
                    sqlx::query_scalar::<_, i64>(&format!(
                        "SELECT count(*) FROM {table} WHERE {col}=?"
                    ))
                    .bind(&a.id)
                    .fetch_one(&db)
                    .await
                    .unwrap(),
                    count
                );
            }
        }
        let mut album = crate::ytm::innertube::Album {
            release_type: String::new(),
            browse_id: "MPREb_alt".into(),
            title: "极限委托".into(),
            artist: "Chikoi The Maid".into(),
            artist_id: "UCchikoi".into(),
            year: None,
            thumbnail: String::new(),
            track_count: 0,
        };
        assert!(crate::ytm::remember_search_album(&db, &album)
            .await
            .is_err());
        assert_eq!(crate::ytm::albums(&db).await.unwrap().len(), 1);
        album.track_count = 1;
        crate::ytm::remember_search_album(&db, &album)
            .await
            .unwrap();
        assert_eq!(crate::ytm::albums(&db).await.unwrap().len(), 2);
    }
}
