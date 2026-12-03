use rusqlite::{Connection, Result};
use serde_json::Value;
use std::path::Path;

pub struct Database;

impl Database {
    /// Initializes the in-memory working SQLite schema for the unlocked vault session.
    pub fn init(conn: &Connection) -> Result<()> {
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS kv_meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS firearms (
                id INTEGER PRIMARY KEY,
                make TEXT,
                model TEXT,
                serial_number TEXT,
                caliber TEXT,
                data TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_firearms_serial ON firearms(serial_number);
            CREATE INDEX IF NOT EXISTS idx_firearms_make_model ON firearms(make, model);

            CREATE TABLE IF NOT EXISTS ammo (
                id INTEGER PRIMARY KEY,
                caliber TEXT,
                brand TEXT,
                bullet_type TEXT,
                data TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_ammo_caliber ON ammo(caliber);

            CREATE TABLE IF NOT EXISTS accessories (
                id INTEGER PRIMARY KEY,
                name TEXT,
                category TEXT,
                data TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS components (
                id INTEGER PRIMARY KEY,
                type TEXT,
                caliber TEXT,
                data TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS storage_locations (
                id TEXT PRIMARY KEY,
                name TEXT,
                data TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS skus (
                id TEXT PRIMARY KEY,
                data TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS activity_log (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp TEXT,
                action TEXT,
                data TEXT NOT NULL
            );
            ",
        )?;

        Ok(())
    }

    pub fn import_json(conn: &mut Connection, root_json: &Value) -> Result<(), String> {
        super::importers::import_json(conn, root_json)
    }

    pub fn import_json_merge(conn: &mut Connection, root_json: &Value) -> Result<(), String> {
        super::importers::import_json_with_mode(conn, root_json, false)
    }

    pub fn import_from_sqlite(conn: &mut Connection, sqlite_path: &Path) -> Result<usize, String> {
        super::importers::import_sqlite(conn, sqlite_path)
    }

    pub fn import_csv(conn: &mut Connection, csv_path: &Path) -> Result<usize, String> {
        super::importers::import_csv(conn, csv_path)
    }

    pub fn import_csv_content(conn: &mut Connection, content: &str) -> Result<usize, String> {
        super::importers::import_csv_content(conn, content)
    }
}
