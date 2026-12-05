use super::*;
pub(super) fn load_cache(path: &Path) -> Result<Cache> {
    let conn = rusqlite::Connection::open(path)?;
    conn.execute_batch("CREATE TABLE IF NOT EXISTS metadata (key TEXT PRIMARY KEY, value TEXT NOT NULL); CREATE TABLE IF NOT EXISTS records (path TEXT PRIMARY KEY, payload TEXT NOT NULL);")?;
    let version: String =
        conn.query_row("SELECT value FROM metadata WHERE key='version'", [], |r| {
            r.get(0)
        })?;
    let repo: String = conn.query_row("SELECT value FROM metadata WHERE key='repo'", [], |r| {
        r.get(0)
    })?;
    let mut query = conn.prepare("SELECT payload FROM records ORDER BY path")?;
    let rows = query.query_map([], |r| r.get::<_, String>(0))?;
    let mut records = Vec::new();
    for row in rows {
        records.push(serde_json::from_str(&row?)?);
    }
    let profile: Option<String> = conn
        .query_row("SELECT value FROM metadata WHERE key='profile'", [], |r| {
            r.get::<_, String>(0)
        })
        .ok()
        .filter(|v| !v.is_empty());
    Ok(Cache {
        version: version.parse()?,
        repo,
        profile,
        records,
    })
}
pub(super) fn save_cache(path: &Path, cache: &Cache) -> Result<()> {
    let mut conn = rusqlite::Connection::open(path)?;
    conn.execute_batch("CREATE TABLE IF NOT EXISTS metadata (key TEXT PRIMARY KEY, value TEXT NOT NULL); CREATE TABLE IF NOT EXISTS records (path TEXT PRIMARY KEY, payload TEXT NOT NULL);")?;
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT OR REPLACE INTO metadata VALUES ('version', ?1)",
        [cache.version.to_string()],
    )?;
    tx.execute(
        "INSERT OR REPLACE INTO metadata VALUES ('repo', ?1)",
        [&cache.repo],
    )?;
    tx.execute(
        "INSERT OR REPLACE INTO metadata VALUES ('profile', ?1)",
        [cache.profile.as_deref().unwrap_or("")],
    )?;
    tx.execute_batch("CREATE TEMP TABLE IF NOT EXISTS current_paths(path TEXT PRIMARY KEY); DELETE FROM current_paths;")?;
    for r in &cache.records {
        tx.execute("INSERT INTO current_paths VALUES (?1)", [&r.path])?;
        tx.execute("INSERT INTO records VALUES (?1, ?2) ON CONFLICT(path) DO UPDATE SET payload=excluded.payload WHERE records.payload != excluded.payload", rusqlite::params![r.path, serde_json::to_string(r)?])?;
    }
    tx.execute(
        "DELETE FROM records WHERE path NOT IN (SELECT path FROM current_paths)",
        [],
    )?;
    tx.commit()?;
    Ok(())
}
