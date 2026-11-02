//! SQLCipher key handling and reversible conversion of the active database.
use super::*;

pub(super) fn initialize(db: &Database) -> DbResult<()> {
    recover_rotation(db)?;
    if encrypted_header(&db.db_path)? {
        #[cfg(feature = "encryption")]
        {
            let password = credential(db)?.get_password().map_err(|e| {
                error(format!(
                    "Cannot unlock encrypted database from OS credential store: {e}"
                ))
            })?;
            *db.encryption_key.lock() = Some(password);
        }
        #[cfg(not(feature = "encryption"))]
        {
            return Err(error("This database is encrypted. Open it using a ClipFlow build with SQLCipher encryption support."));
        }
    }
    Ok(())
}

fn encrypted_header(path: &Path) -> DbResult<bool> {
    use std::io::Read;
    if !path.exists() || fs::metadata(path)?.len() == 0 {
        return Ok(false);
    }
    let mut header = [0; 16];
    FileReader::open(path)?.read_exact(&mut header)?;
    Ok(&header != b"SQLite format 3\0")
}
use std::fs::File as FileReader;

pub(super) fn apply_key(db: &Database, conn: &Connection) -> DbResult<()> {
    #[cfg(feature = "encryption")]
    if let Some(key) = db.encryption_key.lock().as_ref() {
        conn.pragma_update(None, "key", sql_key(key))?;
        conn.query_row("SELECT COUNT(*) FROM sqlite_master", [], |r| {
            r.get::<_, i64>(0)
        })?;
    }
    #[cfg(not(feature = "encryption"))]
    let _ = (db, conn);
    Ok(())
}

pub(super) fn status(db: &Database) -> Value {
    #[cfg(feature = "encryption")]
    {
        json!({"available":true,"enabled":db.encryption_key.lock().is_some(),"scope":"Active SQLite database; image files, preserved migration/import inputs and JSON/ZIP backups are not encrypted"})
    }
    #[cfg(not(feature = "encryption"))]
    {
        let _ = db;
        json!({"available":false,"enabled":false,"scope":"This build does not include SQLCipher"})
    }
}

pub(super) fn set(db: &Database, p: &Value) -> DbResult<Value> {
    let enabled = p["enabled"]
        .as_bool()
        .ok_or_else(|| error("enabled must be boolean"))?;
    #[cfg(not(feature = "encryption"))]
    {
        let _ = (db, enabled);
        Err(error(
            "Database encryption requires a ClipFlow build with the SQLCipher encryption feature",
        ))
    }
    #[cfg(feature = "encryption")]
    {
        let _guard = db.gate.lock();
        let current = db.encryption_key.lock().is_some();
        if current == enabled {
            return Ok(json!({"message":"Encryption setting unchanged","enabled":enabled}));
        }
        let entry = credential(db)?;
        let key = if enabled {
            let key = match entry.get_password() {
                Ok(existing) => existing,
                Err(keyring::Error::NoEntry) => {
                    let material = format!(
                        "{}{}{}",
                        uuid::Uuid::new_v4(),
                        uuid::Uuid::new_v4(),
                        uuid::Uuid::new_v4()
                    );
                    let key = hex(Sha256::digest(material.as_bytes()));
                    entry.set_password(&key).map_err(|e| {
                        error(format!(
                            "OS credential store refused the encryption key: {e}"
                        ))
                    })?;
                    key
                }
                Err(e) => {
                    return Err(error(format!(
                        "Cannot access existing OS encryption credential: {e}"
                    )))
                }
            };
            // Reuse keys retained for preserved encrypted backups when encryption is re-enabled.
            if entry.get_password()? != key {
                return Err(error("OS credential store did not return the saved key"));
            }
            Some(key)
        } else {
            None
        };
        let backup = rotate(db, key)?;
        Ok(
            json!({"message":if enabled{"Active database encrypted with SQLCipher; keep the preserved original backup private"}else{"Active database decrypted; key retained in OS credential store for the encrypted backup"},"enabled":enabled,"preserved_database":backup,"notice":"Image files, preserved original database/imports and JSON/ZIP exports remain unencrypted unless already encrypted; backups are not encrypted by this setting"}),
        )
    }
}

#[cfg(feature = "encryption")]
fn credential(db: &Database) -> DbResult<keyring::Entry> {
    let canonical = db.base_dir.canonicalize()?;
    let name = format!(
        "db-{}",
        hex(Sha256::digest(canonical.to_string_lossy().as_bytes()))
    );
    Ok(keyring::Entry::new(
        "com.clipflow.desktop.sqlcipher",
        &name,
    )?)
}

#[cfg(feature = "encryption")]
fn rotate(db: &Database, new_key: Option<String>) -> DbResult<PathBuf> {
    let _guard = db.gate.lock();
    db.invalidate_connections();
    let old_key = db.encryption_key.lock().clone();
    let token = uuid::Uuid::new_v4();
    let temporary = db
        .base_dir
        .join("data")
        .join(format!("encryption-{token}.tmp"));
    let previous = db
        .base_dir
        .join("data")
        .join(format!("clipboard.before-encryption-{token}.db"));
    let conn = db.open_connection()?;
    let cipher: Option<String> = conn
        .query_row("PRAGMA cipher_version", [], |r| r.get(0))
        .optional()?;
    if cipher.is_none() {
        return Err(error(
            "SQLite was built without SQLCipher; encryption was not changed",
        ));
    }
    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM clips", [], |r| r.get(0))?;
    let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let conversion = (|| -> DbResult<()> {
        conn.execute(
            "ATTACH DATABASE ? AS rotated KEY ?",
            params![
                temporary.to_string_lossy().as_ref(),
                sql_key(new_key.as_deref().unwrap_or(""))
            ],
        )?;
        conn.query_row("SELECT sqlcipher_export('rotated')", [], |_| Ok(()))?;
        conn.execute_batch(&format!(
            "PRAGMA rotated.user_version={version}; DETACH DATABASE rotated;"
        ))?;
        let verify = Connection::open(&temporary)?;
        if let Some(key) = &new_key {
            verify.pragma_update(None, "key", sql_key(key))?;
        }
        let integrity: String = verify.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        let copied: i64 = verify.query_row("SELECT COUNT(*) FROM clips", [], |r| r.get(0))?;
        if integrity != "ok" || copied != count {
            return Err(error("Converted database failed integrity validation"));
        }
        verify.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
        Ok(())
    })();
    drop(conn);
    db.invalidate_connections();
    if let Err(e) = conversion {
        let _ = fs::remove_file(&temporary);
        return Err(e);
    }
    let journal = db.base_dir.join("data/encryption-rotation.json");
    let mut journal_file = fs::File::create(&journal)?;
    use std::io::Write;
    journal_file.write_all(&serde_json::to_vec(
        &json!({"previous":previous.file_name(),"temporary":temporary.file_name()}),
    )?)?;
    journal_file.sync_all()?;
    drop(journal_file);
    if let Err(e) = fs::rename(&db.db_path, &previous) {
        let _ = fs::remove_file(&temporary);
        let _ = fs::remove_file(&journal);
        return Err(e.into());
    }
    if let Err(e) = fs::rename(&temporary, &db.db_path) {
        fs::rename(&previous, &db.db_path)?;
        let _ = fs::remove_file(&journal);
        return Err(e.into());
    }
    *db.encryption_key.lock() = new_key;
    if let Err(e) = db.open_connection() {
        db.invalidate_connections();
        *db.encryption_key.lock() = old_key;
        fs::rename(&db.db_path, &temporary)?;
        fs::rename(&previous, &db.db_path)?;
        let _ = fs::remove_file(&temporary);
        let _ = fs::remove_file(&journal);
        return Err(e);
    }
    fs::remove_file(journal)?;
    Ok(previous)
}

fn recover_rotation(db: &Database) -> DbResult<()> {
    let journal = db.base_dir.join("data/encryption-rotation.json");
    if !journal.exists() {
        return Ok(());
    }
    let value: Value = serde_json::from_slice(&fs::read(&journal)?)?;
    let checked = |key: &str| -> DbResult<PathBuf> {
        let name = value[key]
            .as_str()
            .ok_or_else(|| error("Invalid encryption recovery journal"))?;
        if name.contains(['/', '\\', ':'])
            || name == ".."
            || !name.starts_with(if key == "previous" {
                "clipboard.before-encryption-"
            } else {
                "encryption-"
            })
        {
            return Err(error("Unsafe encryption recovery journal"));
        }
        Ok(db.base_dir.join("data").join(name))
    };
    let previous = checked("previous")?;
    let temporary = checked("temporary")?;
    if !db.db_path.exists() {
        if previous.exists() {
            fs::rename(&previous, &db.db_path)?;
        } else {
            return Err(error("Interrupted encryption conversion needs manual recovery; original database is missing"));
        }
    }
    if temporary.exists() {
        fs::remove_file(temporary)?;
    }
    fs::remove_file(journal)?;
    Ok(())
}

#[cfg(feature = "encryption")]
fn sql_key(key: &str) -> String {
    if key.len() == 64 && key.bytes().all(|c| c.is_ascii_hexdigit()) {
        format!("x'{key}'")
    } else {
        key.to_owned()
    }
}

#[cfg(all(test, feature = "encryption"))]
mod tests {
    use super::*;
    #[test]
    fn sqlcipher_conversion_preserves_fts_and_can_decrypt() {
        let db = Database::open(
            std::env::temp_dir().join(format!("clipflow-cipher-{}", uuid::Uuid::new_v4())),
        )
        .unwrap();
        db.capture(json!({"content_text":"encrypted search fixture"}))
            .unwrap();
        let original = rotate(&db, Some("test-only-secret".to_owned())).unwrap();
        assert!(encrypted_header(&db.db_path).unwrap());
        assert!(!encrypted_header(&original).unwrap());
        assert_eq!(
            db.execute("list_clips", json!({"query":"fixture"}))
                .unwrap()["total"],
            1
        );
        assert!(Connection::open(&db.db_path)
            .unwrap()
            .query_row("SELECT COUNT(*) FROM clips", [], |r| r.get::<_, i64>(0))
            .is_err());
        rotate(&db, None).unwrap();
        assert!(!encrypted_header(&db.db_path).unwrap());
        rotate(&db, Some("test-only-secret".to_owned())).unwrap();
        assert_eq!(
            db.execute("list_clips", json!({"query":"fixture"}))
                .unwrap()["total"],
            1
        );
        rotate(&db, None).unwrap();
        assert!(!encrypted_header(&db.db_path).unwrap());
        assert_eq!(
            db.execute("list_clips", json!({"query":"fixture"}))
                .unwrap()["total"],
            1
        );
    }
    #[test]
    fn os_keyring_roundtrip_reopens_encrypted_database() {
        let base = std::env::temp_dir().join(format!("clipflow-keyring-{}", uuid::Uuid::new_v4()));
        let db = Database::open(base.clone()).unwrap();
        db.capture(json!({"content_text":"credential fixture"}))
            .unwrap();
        set(&db, &json!({"enabled":true})).unwrap();
        let retained = credential(&db).unwrap().get_password().unwrap();
        set(&db, &json!({"enabled":false})).unwrap();
        set(&db, &json!({"enabled":true})).unwrap();
        assert_eq!(credential(&db).unwrap().get_password().unwrap(), retained);
        drop(db);
        let reopened = Database::open(base).unwrap();
        assert_eq!(
            reopened.execute("list_clips", json!({})).unwrap()["total"],
            1
        );
        set(&reopened, &json!({"enabled":false})).unwrap();
        credential(&reopened).unwrap().delete_credential().unwrap();
    }

    #[test]
    fn invalidated_connection_lease_does_not_return_old_session_to_pool() {
        let db = Database::open(
            std::env::temp_dir().join(format!("clipflow-lease-{}", uuid::Uuid::new_v4())),
        )
        .unwrap();
        let old = db.connection().unwrap();
        old.execute_batch("CREATE TEMP TABLE old_key_session(marker TEXT);")
            .unwrap();
        db.invalidate_connections();
        drop(old);
        let current = db.connection().unwrap();
        let leaked: i64 = current
            .query_row(
                "SELECT COUNT(*) FROM sqlite_temp_master WHERE name='old_key_session'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(leaked, 0);
    }
}
