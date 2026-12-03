use rusqlite::{params, Connection, Result};
use serde_json::Value;

pub struct InventoryStore;

impl InventoryStore {
    pub fn get_firearms(conn: &Connection) -> Result<Vec<Value>> {
        let mut stmt = conn.prepare("SELECT data FROM firearms ORDER BY id ASC")?;
        let rows = stmt.query_map([], |row| {
            let data_str: String = row.get(0)?;
            Ok(serde_json::from_str(&data_str).unwrap_or(Value::Null))
        })?;

        let mut list = Vec::new();
        for val in rows.flatten() {
            if !val.is_null() {
                list.push(val);
            }
        }
        Ok(list)
    }

    pub fn insert_firearm(conn: &Connection, mut firearm: Value) -> Result<i64> {
        let next_id = match firearm.get("id").and_then(|v| v.as_i64()) {
            Some(id) if id > 0 => id,
            _ => {
                let max_id: Option<i64> = conn.query_row("SELECT MAX(id) FROM firearms", [], |r| r.get(0)).unwrap_or(None);
                max_id.unwrap_or(0) + 1
            }
        };

        if let Some(obj) = firearm.as_object_mut() {
            obj.insert("id".to_string(), Value::Number(next_id.into()));
        }

        let make = firearm.get("make").and_then(|v| v.as_str());
        let model = firearm.get("model").and_then(|v| v.as_str());
        let serial = firearm.get("serial_number").and_then(|v| v.as_str());
        let caliber = firearm.get("caliber").and_then(|v| v.as_str());
        let data_str = serde_json::to_string(&firearm).unwrap_or_default();

        conn.execute(
            "INSERT INTO firearms (id, make, model, serial_number, caliber, data)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![next_id, make, model, serial, caliber, data_str],
        )?;

        Ok(next_id)
    }

    pub fn update_firearm(conn: &Connection, id: i64, mut firearm: Value) -> Result<i64> {
        if let Some(obj) = firearm.as_object_mut() {
            obj.insert("id".to_string(), Value::Number(id.into()));
        }
        let make = firearm.get("make").and_then(|v| v.as_str());
        let model = firearm.get("model").and_then(|v| v.as_str());
        let serial = firearm.get("serial_number").and_then(|v| v.as_str());
        let caliber = firearm.get("caliber").and_then(|v| v.as_str());
        let data_str = serde_json::to_string(&firearm).unwrap_or_default();

        conn.execute(
            "UPDATE firearms SET make = ?2, model = ?3, serial_number = ?4, caliber = ?5, data = ?6
             WHERE id = ?1",
            params![id, make, model, serial, caliber, data_str],
        )?;

        Ok(id)
    }

    pub fn delete_firearm(conn: &Connection, id: i64) -> Result<i64> {
        conn.execute("DELETE FROM firearms WHERE id = ?1", params![id])?;
        Ok(id)
    }

    pub fn get_ammo(conn: &Connection) -> Result<Vec<Value>> {
        let mut stmt = conn.prepare("SELECT data FROM ammo ORDER BY id ASC")?;
        let rows = stmt.query_map([], |row| {
            let data_str: String = row.get(0)?;
            Ok(serde_json::from_str(&data_str).unwrap_or(Value::Null))
        })?;

        let mut list = Vec::new();
        for val in rows.flatten() {
            if !val.is_null() {
                list.push(val);
            }
        }
        Ok(list)
    }

    pub fn insert_ammo(conn: &Connection, mut ammo: Value) -> Result<i64> {
        let next_id = match ammo.get("id").and_then(|v| v.as_i64()) {
            Some(id) if id > 0 => id,
            _ => {
                let max_id: Option<i64> = conn.query_row("SELECT MAX(id) FROM ammo", [], |r| r.get(0)).unwrap_or(None);
                max_id.unwrap_or(0) + 1
            }
        };

        if let Some(obj) = ammo.as_object_mut() {
            obj.insert("id".to_string(), Value::Number(next_id.into()));
        }

        let caliber = ammo.get("caliber").and_then(|v| v.as_str());
        let brand = ammo.get("brand").and_then(|v| v.as_str());
        let b_type = ammo.get("bulletType").and_then(|v| v.as_str());
        let data_str = serde_json::to_string(&ammo).unwrap_or_default();

        conn.execute(
            "INSERT INTO ammo (id, caliber, brand, bullet_type, data)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![next_id, caliber, brand, b_type, data_str],
        )?;

        Ok(next_id)
    }

    pub fn update_ammo(conn: &Connection, id: i64, mut ammo: Value) -> Result<i64> {
        if let Some(obj) = ammo.as_object_mut() {
            obj.insert("id".to_string(), Value::Number(id.into()));
        }
        let caliber = ammo.get("caliber").and_then(|v| v.as_str());
        let brand = ammo.get("brand").and_then(|v| v.as_str());
        let b_type = ammo.get("bulletType").and_then(|v| v.as_str());
        let data_str = serde_json::to_string(&ammo).unwrap_or_default();

        conn.execute(
            "UPDATE ammo SET caliber = ?2, brand = ?3, bullet_type = ?4, data = ?5
             WHERE id = ?1",
            params![id, caliber, brand, b_type, data_str],
        )?;

        Ok(id)
    }

    pub fn delete_ammo(conn: &Connection, id: i64) -> Result<i64> {
        conn.execute("DELETE FROM ammo WHERE id = ?1", params![id])?;
        Ok(id)
    }

    pub fn get_accessories(conn: &Connection) -> Result<Vec<Value>> {
        let mut stmt = conn.prepare("SELECT data FROM accessories ORDER BY id ASC")?;
        let rows = stmt.query_map([], |row| {
            let data_str: String = row.get(0)?;
            Ok(serde_json::from_str(&data_str).unwrap_or(Value::Null))
        })?;

        let mut list = Vec::new();
        for val in rows.flatten() {
            if !val.is_null() {
                list.push(val);
            }
        }
        Ok(list)
    }

    pub fn insert_accessory(conn: &Connection, mut acc: Value) -> Result<i64> {
        let next_id = match acc.get("id").and_then(|v| v.as_i64()) {
            Some(id) if id > 0 => id,
            _ => {
                let max_id: Option<i64> = conn.query_row("SELECT MAX(id) FROM accessories", [], |r| r.get(0)).unwrap_or(None);
                max_id.unwrap_or(0) + 1
            }
        };

        if let Some(obj) = acc.as_object_mut() {
            obj.insert("id".to_string(), Value::Number(next_id.into()));
        }

        let name = acc.get("name").and_then(|v| v.as_str());
        let cat = acc.get("category").and_then(|v| v.as_str());
        let data_str = serde_json::to_string(&acc).unwrap_or_default();

        conn.execute(
            "INSERT INTO accessories (id, name, category, data)
             VALUES (?1, ?2, ?3, ?4)",
            params![next_id, name, cat, data_str],
        )?;

        Ok(next_id)
    }

    pub fn update_accessory(conn: &Connection, id: i64, mut acc: Value) -> Result<i64> {
        if let Some(obj) = acc.as_object_mut() {
            obj.insert("id".to_string(), Value::Number(id.into()));
        }
        let name = acc.get("name").and_then(|v| v.as_str());
        let cat = acc.get("category").and_then(|v| v.as_str());
        let data_str = serde_json::to_string(&acc).unwrap_or_default();

        conn.execute(
            "UPDATE accessories SET name = ?2, category = ?3, data = ?4
             WHERE id = ?1",
            params![id, name, cat, data_str],
        )?;

        Ok(id)
    }

    pub fn delete_accessory(conn: &Connection, id: i64) -> Result<i64> {
        conn.execute("DELETE FROM accessories WHERE id = ?1", params![id])?;
        Ok(id)
    }

    pub fn get_components(conn: &Connection) -> Result<Vec<Value>> {
        let mut stmt = conn.prepare("SELECT data FROM components ORDER BY id ASC")?;
        let rows = stmt.query_map([], |row| {
            let data_str: String = row.get(0)?;
            Ok(serde_json::from_str(&data_str).unwrap_or(Value::Null))
        })?;

        let mut list = Vec::new();
        for val in rows.flatten() {
            if !val.is_null() {
                list.push(val);
            }
        }
        Ok(list)
    }

    pub fn insert_component(conn: &Connection, mut comp: Value) -> Result<i64> {
        let next_id = match comp.get("id").and_then(|v| v.as_i64()) {
            Some(id) if id > 0 => id,
            _ => {
                let max_id: Option<i64> = conn.query_row("SELECT MAX(id) FROM components", [], |r| r.get(0)).unwrap_or(None);
                max_id.unwrap_or(0) + 1
            }
        };

        if let Some(obj) = comp.as_object_mut() {
            obj.insert("id".to_string(), Value::Number(next_id.into()));
        }

        let c_type = comp.get("type").and_then(|v| v.as_str());
        let caliber = comp.get("caliber").and_then(|v| v.as_str());
        let data_str = serde_json::to_string(&comp).unwrap_or_default();

        conn.execute(
            "INSERT INTO components (id, type, caliber, data)
             VALUES (?1, ?2, ?3, ?4)",
            params![next_id, c_type, caliber, data_str],
        )?;

        Ok(next_id)
    }

    pub fn update_component(conn: &Connection, id: i64, mut comp: Value) -> Result<i64> {
        if let Some(obj) = comp.as_object_mut() {
            obj.insert("id".to_string(), Value::Number(id.into()));
        }
        let c_type = comp.get("type").and_then(|v| v.as_str());
        let caliber = comp.get("caliber").and_then(|v| v.as_str());
        let data_str = serde_json::to_string(&comp).unwrap_or_default();

        conn.execute(
            "UPDATE components SET type = ?2, caliber = ?3, data = ?4
             WHERE id = ?1",
            params![id, c_type, caliber, data_str],
        )?;

        Ok(id)
    }

    pub fn delete_component(conn: &Connection, id: i64) -> Result<i64> {
        conn.execute("DELETE FROM components WHERE id = ?1", params![id])?;
        Ok(id)
    }

    pub fn get_skus(conn: &Connection) -> Result<serde_json::Map<String, Value>> {
        let mut stmt = conn.prepare("SELECT id, data FROM skus")?;
        let rows = stmt.query_map([], |row| {
            let id: String = row.get(0)?;
            let data_str: String = row.get(1)?;
            Ok((id, serde_json::from_str(&data_str).unwrap_or(Value::Null)))
        })?;

        let mut map = serde_json::Map::new();
        for (id, val) in rows.flatten() {
            map.insert(id, val);
        }
        Ok(map)
    }

    pub fn save_skus(conn: &Connection, skus: serde_json::Map<String, Value>) -> Result<bool> {
        let tx = conn.unchecked_transaction()?;
        for (id, val) in skus {
            let data_str = serde_json::to_string(&val).unwrap_or_default();
            tx.execute("INSERT OR REPLACE INTO skus (id, data) VALUES (?1, ?2)", params![id, data_str])?;
        }
        tx.commit()?;
        Ok(true)
    }

    pub fn delete_sku(conn: &Connection, sku_id: &str) -> Result<String> {
        conn.execute("DELETE FROM skus WHERE id = ?1", params![sku_id])?;
        Ok(sku_id.to_string())
    }

    pub fn get_storage_locations(conn: &Connection) -> Result<Vec<Value>> {
        let mut stmt = conn.prepare("SELECT data FROM storage_locations ORDER BY name ASC")?;
        let rows = stmt.query_map([], |row| {
            let data_str: String = row.get(0)?;
            Ok(serde_json::from_str(&data_str).unwrap_or(Value::Null))
        })?;

        let mut list = Vec::new();
        for val in rows.flatten() {
            if !val.is_null() {
                list.push(val);
            }
        }
        Ok(list)
    }

    pub fn save_storage_location(conn: &Connection, mut loc: Value) -> Result<Value> {
        let next_id: i64 = conn.query_row(
            "SELECT COALESCE(MAX(CAST(id AS INTEGER)), 0) + 1 FROM storage_locations",
            [],
            |r| r.get(0),
        ).unwrap_or(1);

        let id_num = if let Some(n) = loc.get("id").and_then(|v| v.as_i64()).filter(|&n| n > 0) {
            n
        } else if let Some(s) = loc.get("id").and_then(|v| v.as_str()) {
            s.parse::<i64>().ok().filter(|&n| n > 0).unwrap_or(next_id)
        } else {
            next_id
        };

        if let Some(obj) = loc.as_object_mut() {
            obj.insert("id".to_string(), Value::Number(serde_json::Number::from(id_num)));
        }

        let id_str = id_num.to_string();
        let name = loc.get("name").and_then(|v| v.as_str()).unwrap_or("Storage Space");
        let data_str = serde_json::to_string(&loc).unwrap_or_default();

        conn.execute(
            "INSERT OR REPLACE INTO storage_locations (id, name, data) VALUES (?1, ?2, ?3)",
            params![id_str, name, data_str],
        )?;

        Ok(loc)
    }

    pub fn update_storage_location(conn: &Connection, id: &str, mut loc: Value) -> Result<Value> {
        if let Some(obj) = loc.as_object_mut() {
            if let Ok(num) = id.parse::<i64>() {
                obj.insert("id".to_string(), Value::Number(serde_json::Number::from(num)));
            } else {
                obj.insert("id".to_string(), Value::String(id.to_string()));
            }
        }
        let name = loc.get("name").and_then(|v| v.as_str()).unwrap_or("Storage Space");
        let data_str = serde_json::to_string(&loc).unwrap_or_default();

        conn.execute(
            "INSERT OR REPLACE INTO storage_locations (id, name, data) VALUES (?1, ?2, ?3)",
            params![id, name, data_str],
        )?;

        Ok(loc)
    }

    pub fn delete_storage_location(conn: &Connection, id: &str) -> Result<String> {
        conn.execute("DELETE FROM storage_locations WHERE id = ?1", params![id])?;
        Ok(id.to_string())
    }

    pub fn get_activity_log(conn: &Connection) -> Result<Vec<Value>> {
        let mut stmt = conn.prepare("SELECT data FROM activity_log ORDER BY id DESC LIMIT 500")?;
        let rows = stmt.query_map([], |row| {
            let data_str: String = row.get(0)?;
            Ok(serde_json::from_str(&data_str).unwrap_or(Value::Null))
        })?;

        let mut list = Vec::new();
        for val in rows.flatten() {
            if !val.is_null() {
                list.push(val);
            }
        }
        Ok(list)
    }

    pub fn insert_activity_log(conn: &Connection, log: Value) -> Result<i64> {
        let ts = log.get("timestamp").and_then(|v| v.as_str());
        let action = log.get("action").and_then(|v| v.as_str());
        let data_str = serde_json::to_string(&log).unwrap_or_default();

        conn.execute(
            "INSERT INTO activity_log (timestamp, action, data) VALUES (?1, ?2, ?3)",
            params![ts, action, data_str],
        )?;

        Ok(conn.last_insert_rowid())
    }


    pub fn get_kv_meta_map(conn: &Connection) -> Result<serde_json::Map<String, Value>> {
        let mut stmt = conn.prepare("SELECT key, value FROM kv_meta")?;
        let rows = stmt.query_map([], |row| {
            let k: String = row.get(0)?;
            let v: String = row.get(1)?;
            Ok((k, v))
        })?;
        let mut map = serde_json::Map::new();
        for r in rows.flatten() {
            map.insert(r.0, Value::String(r.1));
        }
        Ok(map)
    }


    pub fn complete_maintenance_task(
        conn: &Connection,
        firearm_id: i64,
        task_id: &str,
        log_data: Value,
    ) -> Result<bool> {
        let firearm_json_res: Result<String, _> = conn.query_row(
            "SELECT data FROM firearms WHERE id = ?1",
            params![firearm_id],
            |r| r.get(0),
        );

        let firearm_json = match firearm_json_res {
            Ok(json) => json,
            Err(_) => return Ok(false),
        };

        let mut firearm: Value = serde_json::from_str(&firearm_json).unwrap_or(Value::Null);
        let obj = match firearm.as_object_mut() {
            Some(o) => o,
            None => return Ok(false),
        };

        // 1. Calculate current total rounds from Range logs
        let current_rounds = obj
            .get("logs")
            .and_then(|v| v.as_array())
            .map(|logs| {
                logs.iter()
                    .filter(|l| l.get("type").and_then(|t| t.as_str()) == Some("Range"))
                    .map(|l| l.get("rounds_fired").and_then(|r| r.as_i64()).unwrap_or(0))
                    .sum::<i64>()
            })
            .unwrap_or(0);

        // 2. Next log ID
        let next_log_id = obj
            .get("logs")
            .and_then(|v| v.as_array())
            .map(|logs| {
                logs.iter()
                    .filter_map(|l| l.get("id").and_then(|id| id.as_i64()))
                    .max()
                    .unwrap_or(0)
                    + 1
            })
            .unwrap_or(1);

        let date_str = log_data
            .get("date")
            .and_then(|d| d.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(current_date_string);

        let service_type = if task_id.starts_with("legacy_") {
            "Cleaning"
        } else {
            log_data
                .get("type")
                .or_else(|| log_data.get("service_type"))
                .and_then(|t| t.as_str())
                .unwrap_or("Repair")
        };

        let action = log_data
            .get("action_performed")
            .and_then(|s| s.as_str())
            .unwrap_or("");

        let part_details = log_data
            .get("part_details")
            .and_then(|s| s.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(action);

        let cost = log_data
            .get("cost")
            .and_then(|c| c.as_f64())
            .unwrap_or(0.0);

        let notes = log_data
            .get("notes")
            .and_then(|n| n.as_str())
            .unwrap_or("");

        let new_log = serde_json::json!({
            "id": next_log_id,
            "date": date_str,
            "type": service_type,
            "installed_part_details": part_details,
            "repaired_part": action,
            "cost": cost,
            "notes": notes,
        });

        // Append to logs
        if let Some(logs) = obj.get_mut("logs").and_then(|l| l.as_array_mut()) {
            logs.push(new_log);
        } else {
            obj.insert("logs".to_string(), Value::Array(vec![new_log]));
        }

        // 3. Update maintenance schedule item if task_id provided
        if !task_id.trim().is_empty() {
            if let Some(schedules) = obj.get_mut("maintenance_schedules").and_then(|s| s.as_array_mut()) {
                for task in schedules.iter_mut() {
                    if task.get("id").and_then(|id| id.as_str()) == Some(task_id) {
                        if let Some(task_obj) = task.as_object_mut() {
                            task_obj.insert("last_performed_rounds".to_string(), serde_json::json!(current_rounds));
                            task_obj.insert("last_performed_date".to_string(), serde_json::json!(date_str));
                        }
                        break;
                    }
                }
            }
        }

        // Save back
        Self::update_firearm(conn, firearm_id, firearm)?;

        // Audit log
        let _ = Self::insert_activity_log(
            conn,
            serde_json::json!({
                "timestamp": current_iso_timestamp(),
                "action": "complete_maintenance_task",
                "entityType": "firearm",
                "entityId": firearm_id,
                "detail": format!("Completed task: {}", if !action.is_empty() { action } else { task_id }),
                "source": "desktop"
            }),
        );

        Ok(true)
    }

    pub fn log_range_session(conn: &Connection, session_data: Value) -> Result<Value> {
        let firearm_id = session_data.get("firearm_id").and_then(|v| v.as_i64()).unwrap_or(0);
        let ammo_id = session_data.get("ammo_id").and_then(|v| v.as_i64());
        let rounds = session_data.get("rounds_fired").and_then(|v| v.as_i64()).unwrap_or(0);

        if rounds <= 0 {
            return Ok(serde_json::json!({
                "success": false,
                "error": "Rounds fired must be greater than 0"
            }));
        }

        let date_str = session_data
            .get("date")
            .and_then(|d| d.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(current_date_string);

        let notes = session_data.get("notes").and_then(|s| s.as_str()).unwrap_or("");
        let location = session_data.get("location").and_then(|s| s.as_str()).unwrap_or("");
        let cost = session_data.get("cost").and_then(|c| c.as_f64()).unwrap_or(0.0);

        let tx = conn.unchecked_transaction()?;

        let mut firearm_rounds = 0;
        let mut ammo_remaining = None;
        let mut ammo_name = session_data.get("ammo_name").and_then(|s| s.as_str()).unwrap_or("").to_string();

        // 1. Deduct ammo if ammo_id provided
        if let Some(aid) = ammo_id {
            if aid > 0 {
                let ammo_json_res: Result<String, _> = tx.query_row(
                    "SELECT data FROM ammo WHERE id = ?1",
                    params![aid],
                    |r| r.get(0),
                );
                if let Ok(ajson) = ammo_json_res {
                    if let Ok(mut ammo_val) = serde_json::from_str::<Value>(&ajson) {
                        if let Some(aobj) = ammo_val.as_object_mut() {
                            if ammo_name.is_empty() {
                                let mfg = aobj.get("manufacturer").and_then(|v| v.as_str()).unwrap_or("");
                                let cal = aobj.get("caliber").and_then(|v| v.as_str()).unwrap_or("");
                                let gr = match aobj.get("grain") {
                                    Some(Value::Number(n)) => format!(" {}gr", n),
                                    Some(Value::String(s)) if !s.trim().is_empty() => format!(" {}gr", s.trim()),
                                    _ => String::new(),
                                };
                                ammo_name = format!("{} {}{}", mfg, cal, gr).trim().to_string();
                            }
                            let count = aobj.get("count").and_then(|v| v.as_i64()).unwrap_or(0);
                            let new_count = (count - rounds).max(0);
                            aobj.insert("count".to_string(), serde_json::json!(new_count));
                            ammo_remaining = Some(new_count);
                            Self::update_ammo(&tx, aid, ammo_val)?;
                        }
                    }
                }
            }
        }

        // 2. Append Range log to firearm
        if firearm_id > 0 {
            let firearm_json_res: Result<String, _> = tx.query_row(
                "SELECT data FROM firearms WHERE id = ?1",
                params![firearm_id],
                |r| r.get(0),
            );
            if let Ok(fjson) = firearm_json_res {
                if let Ok(mut firearm_val) = serde_json::from_str::<Value>(&fjson) {
                    if let Some(fobj) = firearm_val.as_object_mut() {
                        let prior_range_sum = fobj
                            .get("logs")
                            .and_then(|v| v.as_array())
                            .map(|logs| {
                                logs.iter()
                                    .filter(|l| l.get("type").and_then(|t| t.as_str()) == Some("Range"))
                                    .map(|l| l.get("rounds_fired").and_then(|r| r.as_i64()).unwrap_or(0))
                                    .sum::<i64>()
                            })
                            .unwrap_or(0);
                        let existing_round_count =
                            fobj.get("round_count").and_then(|v| v.as_i64()).unwrap_or(0);

                        let next_log_id = fobj
                            .get("logs")
                            .and_then(|v| v.as_array())
                            .map(|logs| {
                                logs.iter()
                                    .filter_map(|l| l.get("id").and_then(|id| id.as_i64()))
                                    .max()
                                    .unwrap_or(0)
                                    + 1
                            })
                            .unwrap_or(1);

                        let notes_combined = [
                            if !location.is_empty() { format!("Location: {}", location) } else { String::new() },
                            notes.to_string(),
                        ]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" - ");

                        let new_log = serde_json::json!({
                            "id": next_log_id,
                            "date": date_str,
                            "type": "Range",
                            "rounds_fired": rounds,
                            "ammo_used": ammo_name,
                            "cost": cost,
                            "notes": notes_combined,
                        });

                        if let Some(logs) = fobj.get_mut("logs").and_then(|l| l.as_array_mut()) {
                            logs.push(new_log);
                        } else {
                            fobj.insert("logs".to_string(), Value::Array(vec![new_log]));
                        }

                        firearm_rounds = existing_round_count.max(prior_range_sum) + rounds;

                        fobj.insert("round_count".to_string(), serde_json::json!(firearm_rounds));
                        Self::update_firearm(&tx, firearm_id, firearm_val)?;
                    }
                }
            }
        }

        // 3. Increment round_count on all accessories mounted to this firearm
        if firearm_id > 0 {
            let accessories = Self::get_accessories(&tx)?;
            for mut acc in accessories {
                let mut updated = false;
                if let Some(acc_obj) = acc.as_object_mut() {
                    let is_mounted = acc_obj
                        .get("mounts")
                        .and_then(|m| m.as_array())
                        .map(|mounts| {
                            mounts.iter().any(|m| {
                                m.get("firearmId").and_then(|id| id.as_i64()) == Some(firearm_id)
                                    || m.get("firearm_id").and_then(|id| id.as_i64()) == Some(firearm_id)
                            })
                        })
                        .unwrap_or(false);

                    if is_mounted {
                        let current_acc_rounds = acc_obj.get("round_count").and_then(|r| r.as_i64()).unwrap_or(0);
                        acc_obj.insert("round_count".to_string(), serde_json::json!(current_acc_rounds + rounds));
                        updated = true;
                    }
                }
                if updated {
                    if let Some(acc_id) = acc.get("id").and_then(|id| id.as_i64()) {
                        Self::update_accessory(&tx, acc_id, acc)?;
                    }
                }
            }
        }

        // 4. Activity Log
        Self::insert_activity_log(
            &tx,
            serde_json::json!({
                "timestamp": current_iso_timestamp(),
                "action": "range_session",
                "entityType": "firearm",
                "entityId": firearm_id,
                "detail": format!("{} rounds fired", rounds),
                "source": "desktop"
            }),
        )?;

        tx.commit()?;

        Ok(serde_json::json!({
            "success": true,
            "firearm_rounds": firearm_rounds,
            "ammo_remaining": ammo_remaining
        }))
    }

    pub fn import_firearms_batch(
        conn: &Connection,
        firearms_list: Vec<Value>,
        updates_list: Option<Vec<Value>>,
    ) -> Result<Value> {
        let tx = conn.unchecked_transaction()?;
        let mut updated_count = 0;
        if let Some(updates) = updates_list {
            for item in updates {
                if let Some(existing_id) = item.get("existingId").and_then(|id| id.as_i64()) {
                    let updated_val = item.get("updatedItem").cloned().unwrap_or(item);
                    Self::update_firearm(&tx, existing_id, updated_val)?;
                    updated_count += 1;
                }
            }
        }

        let mut inserted_count = 0;
        for firearm in firearms_list {
            Self::insert_firearm(&tx, firearm)?;
            inserted_count += 1;
        }
        tx.commit()?;

        Ok(serde_json::json!({
            "insertedCount": inserted_count,
            "updatedCount": updated_count
        }))
    }

    pub fn import_ammo_batch(
        conn: &Connection,
        ammo_list: Vec<Value>,
        updates_list: Option<Vec<Value>>,
    ) -> Result<Value> {
        let tx = conn.unchecked_transaction()?;
        let mut updated_count = 0;
        if let Some(updates) = updates_list {
            for item in updates {
                if let Some(existing_id) = item.get("existingId").and_then(|id| id.as_i64()) {
                    let updated_val = item.get("updatedItem").cloned().unwrap_or(item);
                    Self::update_ammo(&tx, existing_id, updated_val)?;
                    updated_count += 1;
                }
            }
        }

        let mut inserted_count = 0;
        for ammo in ammo_list {
            Self::insert_ammo(&tx, ammo)?;
            inserted_count += 1;
        }
        tx.commit()?;

        Ok(serde_json::json!({
            "insertedCount": inserted_count,
            "updatedCount": updated_count
        }))
    }

    pub fn import_accessories_batch(conn: &Connection, accessories_list: Vec<Value>) -> Result<Value> {
        let tx = conn.unchecked_transaction()?;
        let mut inserted_count = 0;
        for acc in accessories_list {
            Self::insert_accessory(&tx, acc)?;
            inserted_count += 1;
        }
        tx.commit()?;
        Ok(serde_json::json!({ "insertedCount": inserted_count }))
    }

    pub fn import_components_batch(conn: &Connection, components_list: Vec<Value>) -> Result<Value> {
        let tx = conn.unchecked_transaction()?;
        let mut inserted_count = 0;
        for comp in components_list {
            Self::insert_component(&tx, comp)?;
            inserted_count += 1;
        }
        tx.commit()?;
        Ok(serde_json::json!({ "insertedCount": inserted_count }))
    }


    pub fn get_config(conn: &Connection, key: &str) -> Result<Option<Value>> {
        let mut stmt = conn.prepare("SELECT value FROM kv_meta WHERE key = ?1")?;
        let mut rows = stmt.query(params![key])?;
        if let Some(row) = rows.next()? {
            let val_str: String = row.get(0)?;
            let val: Value = serde_json::from_str(&val_str).unwrap_or(Value::Null);
            Ok(Some(val))
        } else {
            Ok(None)
        }
    }

    pub fn set_config(conn: &Connection, key: &str, value: &Value) -> Result<()> {
        let val_str = serde_json::to_string(value).unwrap_or_default();
        conn.execute(
            "INSERT OR REPLACE INTO kv_meta (key, value) VALUES (?1, ?2)",
            params![key, val_str],
        )?;
        Ok(())
    }

    pub fn get_custom_schedule_presets(conn: &Connection) -> Result<Value, String> {
        if let Ok(Some(val)) = Self::get_config(conn, "custom_schedule_presets") {
            return Ok(val);
        }
        Ok(serde_json::json!([]))
    }

    pub fn save_custom_schedule_presets(conn: &Connection, presets: Value) -> Result<bool, String> {
        Self::set_config(conn, "custom_schedule_presets", &presets).map_err(|e| e.to_string())?;
        Ok(true)
    }

    /// Adds `quantity` manufactured handload rounds to `ammo_id` and deducts matched
    /// reloading components using exact powder weight-unit conversion (lbs/oz/grains).
    pub fn manufacture_handload_batch(
        conn: &Connection,
        ammo_id: i64,
        quantity: i64,
        deductions: Value,
    ) -> Result<Value> {
        if quantity <= 0 {
            return Ok(serde_json::json!({
                "success": false,
                "error": "Batch quantity must be greater than 0"
            }));
        }
        if ammo_id <= 0 {
            return Ok(serde_json::json!({
                "success": false,
                "error": "Target ammunition lot not found"
            }));
        }

        let tx = conn.unchecked_transaction()?;

        let ammo_str: String = match tx.query_row(
            "SELECT data FROM ammo WHERE id = ?1",
            params![ammo_id],
            |r| r.get(0),
        ) {
            Ok(s) => s,
            Err(rusqlite::Error::QueryReturnedNoRows) => {
                return Ok(serde_json::json!({
                    "success": false,
                    "error": "Target ammunition lot not found"
                }));
            }
            Err(e) => return Err(e),
        };

        let mut ammo_val: Value = serde_json::from_str(&ammo_str).unwrap_or(Value::Null);
        let new_ammo_count = if let Some(aobj) = ammo_val.as_object_mut() {
            let current = aobj.get("count").and_then(|v| v.as_i64()).unwrap_or(0);
            let next = (current + quantity).max(0);
            aobj.insert("count".to_string(), serde_json::json!(next));
            Self::update_ammo(&tx, ammo_id, ammo_val)?;
            next
        } else {
            return Ok(serde_json::json!({
                "success": false,
                "error": "Invalid ammunition record"
            }));
        };

        let deduct_component = |cid: i64, amount: f64, is_powder_grains: bool| -> Result<()> {
            if cid <= 0 || amount <= 0.0 {
                return Ok(());
            }
            let comp_res: Result<String, _> = tx.query_row(
                "SELECT data FROM components WHERE id = ?1",
                params![cid],
                |r| r.get(0),
            );
            if let Ok(comp_str) = comp_res {
                if let Ok(mut comp_val) = serde_json::from_str::<Value>(&comp_str) {
                    if let Some(cobj) = comp_val.as_object_mut() {
                        let field_key = if cobj.contains_key("quantity") {
                            "quantity"
                        } else {
                            "count"
                        };
                        let current = cobj
                            .get(field_key)
                            .and_then(|v| v.as_f64())
                            .unwrap_or(0.0);

                        let deduction_in_comp_unit = if is_powder_grains {
                            let unit = cobj
                                .get("weightUnit")
                                .and_then(|v| v.as_str())
                                .unwrap_or("lbs")
                                .to_lowercase();
                            match unit.as_str() {
                                "grains" | "gr" => amount,
                                "oz" | "ounces" => amount / 437.5,
                                _ => amount / 7000.0,
                            }
                        } else {
                            amount
                        };

                        let next_val = ((current - deduction_in_comp_unit).max(0.0) * 10000.0)
                            .round()
                            / 10000.0;
                        cobj.insert(field_key.to_string(), serde_json::json!(next_val));
                        Self::update_component(&tx, cid, comp_val)?;
                    }
                }
            }
            Ok(())
        };

        if let Some(obj) = deductions.as_object() {
            if let Some(pid) = obj.get("powderId").and_then(|v| v.as_i64()) {
                let total_grains = if let Some(per_round_gr) =
                    obj.get("powderAmountGrains").and_then(|v| v.as_f64())
                {
                    per_round_gr * (quantity as f64)
                } else if let Some(amt) = obj.get("powderAmount").and_then(|v| v.as_f64()) {
                    let unit = obj
                        .get("powderUnit")
                        .and_then(|v| v.as_str())
                        .unwrap_or("grains")
                        .to_lowercase();
                    match unit.as_str() {
                        "lbs" | "lb" => amt * 7000.0,
                        "oz" => amt * 437.5,
                        _ => amt,
                    }
                } else {
                    0.0
                };
                deduct_component(pid, total_grains, true)?;
            }

            if let Some(id) = obj.get("primerId").and_then(|v| v.as_i64()) {
                let cnt = obj
                    .get("primerCount")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(quantity as f64);
                deduct_component(id, cnt, false)?;
            }
            if let Some(id) = obj.get("brassId").and_then(|v| v.as_i64()) {
                let cnt = obj
                    .get("brassCount")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(quantity as f64);
                deduct_component(id, cnt, false)?;
            }
            if let Some(id) = obj.get("bulletId").and_then(|v| v.as_i64()) {
                let cnt = obj
                    .get("bulletCount")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(quantity as f64);
                deduct_component(id, cnt, false)?;
            }
        } else if let Some(arr) = deductions.as_array() {
            for d in arr {
                let cid = d
                    .get("componentId")
                    .or_else(|| d.get("component_id"))
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                let qty_used = d
                    .get("quantityUsed")
                    .or_else(|| d.get("quantity_used"))
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                deduct_component(cid, qty_used, false)?;
            }
        }

        let iso_ts = current_iso_timestamp();
        Self::insert_activity_log(
            &tx,
            serde_json::json!({
                "timestamp": iso_ts,
                "action": "manufacture",
                "entityType": "ammo",
                "entityId": ammo_id,
                "detail": format!("Manufactured {} handload rounds (stock: {})", quantity, new_ammo_count),
                "source": "desktop"
            }),
        )?;

        tx.commit()?;

        Ok(serde_json::json!({
            "success": true,
            "newAmmoCount": new_ammo_count,
        }))
    }

    pub fn get_all_activity_logs_for_export(conn: &Connection) -> Result<Vec<Value>> {
        let mut stmt = conn.prepare(
            "SELECT data FROM (SELECT id, data FROM activity_log ORDER BY id DESC LIMIT 2000) ORDER BY id ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let data_str: String = row.get(0)?;
            Ok(serde_json::from_str(&data_str).unwrap_or(Value::Null))
        })?;

        let mut list = Vec::new();
        for r in rows.flatten() {
            if !r.is_null() {
                list.push(r);
            }
        }
        Ok(list)
    }

    /// Exports the entire unlocked vault into the unified v4 JSON document.
    pub fn export_vault_json(conn: &Connection) -> Result<String, String> {
        let firearms = Self::get_firearms(conn).map_err(|e| e.to_string())?;
        let ammo = Self::get_ammo(conn).map_err(|e| e.to_string())?;
        let accessories = Self::get_accessories(conn).map_err(|e| e.to_string())?;
        let storage_locations = Self::get_storage_locations(conn).map_err(|e| e.to_string())?;
        let components = Self::get_components(conn).map_err(|e| e.to_string())?;
        let skus = Self::get_skus(conn).map_err(|e| e.to_string())?;
        let activity_log = Self::get_all_activity_logs_for_export(conn).unwrap_or_default();
        let kv_meta = Self::get_kv_meta_map(conn).unwrap_or_default();

        let root = serde_json::json!({
            "schemaVersion": 4,
            "_lastModified": std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis(),
            "firearms": firearms,
            "ammo": ammo,
            "accessories": accessories,
            "storage_locations": storage_locations,
            "components": components,
            "skus": skus,
            "activity_log": activity_log,
            "kv_meta": kv_meta,
        });

        serde_json::to_string_pretty(&root).map_err(|e| e.to_string())
    }
}

fn current_date_string() -> String {
    chrono::Utc::now().format("%Y-%m-%d").to_string()
}

fn current_iso_timestamp() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Database;

    #[test]
    fn test_complete_maintenance_task_updates_schedule_and_adds_log() {
        let conn = Connection::open_in_memory().unwrap();
        Database::init(&conn).unwrap();

        let firearm = serde_json::json!({
            "id": 1,
            "make": "Glock",
            "model": "19 Gen 5",
            "serial_number": "ABC1234",
            "caliber": "9mm",
            "logs": [
                { "id": 1, "type": "Range", "rounds_fired": 250, "date": "2026-09-01" },
                { "id": 2, "type": "Range", "rounds_fired": 150, "date": "2026-09-10" }
            ],
            "maintenance_schedules": [
                {
                    "id": "task_recoil_spring",
                    "task_name": "Replace Recoil Spring",
                    "interval_rounds": 3000,
                    "last_performed_rounds": 0,
                    "last_performed_date": "2026-01-01"
                }
            ]
        });

        InventoryStore::insert_firearm(&conn, firearm).unwrap();

        let log_data = serde_json::json!({
            "action_performed": "Replaced recoil spring assembly",
            "part_details": "OEM Glock RSA",
            "cost": 18.50,
            "date": "2026-09-15",
            "notes": "Standard preventive maintenance"
        });

        let success =
            InventoryStore::complete_maintenance_task(&conn, 1, "task_recoil_spring", log_data)
                .unwrap();
        assert!(success);

        let firearms = InventoryStore::get_firearms(&conn).unwrap();
        let updated = &firearms[0];
        assert_eq!(updated["maintenance_schedules"][0]["last_performed_rounds"], 400);
        assert_eq!(updated["maintenance_schedules"][0]["last_performed_date"], "2026-09-15");
        assert_eq!(updated["logs"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn test_log_range_session_updates_firearm_and_deducts_ammo() {
        let conn = Connection::open_in_memory().unwrap();
        Database::init(&conn).unwrap();

        InventoryStore::insert_ammo(
            &conn,
            serde_json::json!({
                "id": 10,
                "manufacturer": "Federal",
                "caliber": "9mm",
                "grain": "124",
                "count": 500
            }),
        )
        .unwrap();

        InventoryStore::insert_firearm(
            &conn,
            serde_json::json!({
                "id": 1,
                "make": "Sig Sauer",
                "model": "P320",
                "caliber": "9mm",
                "logs": []
            }),
        )
        .unwrap();

        let res = InventoryStore::log_range_session(
            &conn,
            serde_json::json!({
                "firearm_id": 1,
                "ammo_id": 10,
                "rounds_fired": 150,
                "date": "2026-09-15",
                "location": "Local Range",
                "notes": "Practice"
            }),
        )
        .unwrap();

        assert_eq!(res["success"], true);
        assert_eq!(res["firearm_rounds"], 150);
        assert_eq!(res["ammo_remaining"], 350);
        assert_eq!(InventoryStore::get_ammo(&conn).unwrap()[0]["count"], 350);
    }

    #[test]
    fn test_config_kv_storage() {
        let conn = Connection::open_in_memory().unwrap();
        Database::init(&conn).unwrap();

        let test_val = serde_json::json!({ "mode": "dark", "density": "compact" });
        InventoryStore::set_config(&conn, "theme_config", &test_val).unwrap();

        let retrieved = InventoryStore::get_config(&conn, "theme_config").unwrap();
        assert_eq!(retrieved, Some(test_val));
        assert_eq!(InventoryStore::get_config(&conn, "missing").unwrap(), None);
    }

    #[test]
    fn test_manufacture_handload_batch_with_powder_unit_conversion() {
        let conn = Connection::open_in_memory().unwrap();
        Database::init(&conn).unwrap();

        InventoryStore::insert_ammo(
            &conn,
            serde_json::json!({
                "id": 5,
                "caliber": ".308 Win",
                "brand": "Handload",
                "count": 50
            }),
        )
        .unwrap();

        InventoryStore::insert_component(
            &conn,
            serde_json::json!({
                "id": 19,
                "type": "Powder",
                "name": "Varget",
                "quantity": 1.0,
                "weightUnit": "lbs"
            }),
        )
        .unwrap();

        InventoryStore::insert_component(
            &conn,
            serde_json::json!({
                "id": 20,
                "type": "Primer",
                "quantity": 500
            }),
        )
        .unwrap();

        InventoryStore::insert_component(
            &conn,
            serde_json::json!({
                "id": 21,
                "type": "Bullet",
                "quantity": 250
            }),
        )
        .unwrap();

        // 100 rounds * 35 grains = 3500 grains = 0.5 lbs deducted from 1.0 lb powder.
        let deductions = serde_json::json!({
            "powderId": 19,
            "powderAmountGrains": 35.0,
            "primerId": 20,
            "primerCount": 100,
            "bulletId": 21,
            "bulletCount": 100
        });

        let res = InventoryStore::manufacture_handload_batch(&conn, 5, 100, deductions).unwrap();
        assert_eq!(res["success"], true);
        assert_eq!(res["newAmmoCount"], 150);

        let comps = InventoryStore::get_components(&conn).unwrap();
        let powder = comps.iter().find(|c| c["id"] == 19).unwrap();
        let primer = comps.iter().find(|c| c["id"] == 20).unwrap();
        let bullet = comps.iter().find(|c| c["id"] == 21).unwrap();
        assert_eq!(powder["quantity"], 0.5);
        assert_eq!(primer["quantity"], 400.0);
        assert_eq!(bullet["quantity"], 150.0);
    }

    #[test]
    fn test_export_unified_v4_vault_json() {
        let conn = Connection::open_in_memory().unwrap();
        Database::init(&conn).unwrap();

        InventoryStore::insert_firearm(
            &conn,
            serde_json::json!({ "id": 1, "make": "Colt", "model": "Python", "caliber": ".357 Mag" }),
        )
        .unwrap();
        InventoryStore::insert_ammo(
            &conn,
            serde_json::json!({ "id": 1, "brand": "Federal", "caliber": ".357 Mag", "count": 100 }),
        )
        .unwrap();
        InventoryStore::save_storage_location(
            &conn,
            serde_json::json!({ "id": "safe-1", "name": "Main Safe" }),
        )
        .unwrap();

        let mut skus = serde_json::Map::new();
        skus.insert("0123456789".to_string(), serde_json::json!({ "name": "Test SKU" }));
        InventoryStore::save_skus(&conn, skus).unwrap();

        InventoryStore::insert_activity_log(
            &conn,
            serde_json::json!({ "timestamp": "2026-09-18T22:00:00Z", "action": "TEST" }),
        )
        .unwrap();

        let vault_json = InventoryStore::export_vault_json(&conn).unwrap();
        let val: Value = serde_json::from_str(&vault_json).unwrap();
        assert_eq!(val["schemaVersion"], 4);
        assert_eq!(val["firearms"].as_array().unwrap().len(), 1);
        assert_eq!(val["ammo"].as_array().unwrap().len(), 1);
        assert_eq!(val["storage_locations"].as_array().unwrap().len(), 1);
        assert!(val["skus"].get("0123456789").is_some());
        assert_eq!(val["activity_log"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn test_competitor_sqlite_and_csv_import() {
        let mut conn = Connection::open_in_memory().unwrap();
        Database::init(&conn).unwrap();

        let temp_sqlite =
            std::env::temp_dir().join(format!("test_competitor_{}.db", rand::random::<u32>()));
        {
            let src = Connection::open(&temp_sqlite).unwrap();
            src.execute_batch(
                "CREATE TABLE guns (gun_id INTEGER PRIMARY KEY, manufacturer TEXT, model_name TEXT, serial_no TEXT, cal TEXT, amount_paid REAL);
                 INSERT INTO guns VALUES (501, 'Colt', 'Python', 'PY998877', '.357 Magnum', 1499.99);
                 CREATE TABLE ammunition (ammo_id INTEGER PRIMARY KEY, brand_name TEXT, cartridge TEXT, bullet_style TEXT, current_stock INTEGER);
                 INSERT INTO ammunition VALUES (601, 'Winchester', '.357 Mag', 'JHP', 150);",
            )
            .unwrap();
        }

        let imported = Database::import_from_sqlite(&mut conn, &temp_sqlite).unwrap();
        assert_eq!(imported, 2);
        let _ = std::fs::remove_file(&temp_sqlite);

        let csv = "Manufacturer and/or Importer,Model,Serial #,Caliber / Gauge,Purchase Price
                   Glock,19 Gen 5,BKWD123,9mm Luger,$549.99";
        let csv_count = Database::import_csv_content(&mut conn, csv).unwrap();
        assert_eq!(csv_count, 1);

        let firearms = InventoryStore::get_firearms(&conn).unwrap();
        assert_eq!(firearms.len(), 2);
    }

    #[test]
    fn test_manufacture_validation_legacy_cleaning_and_range_round_count() {
        let conn = Connection::open_in_memory().unwrap();
        Database::init(&conn).unwrap();

        // 1. manufacture_handload_batch rejects quantity <= 0 and missing ammo_id
        let missing_res =
            InventoryStore::manufacture_handload_batch(&conn, 9999, 50, serde_json::json!({}))
                .unwrap();
        assert_eq!(missing_res["success"], false);
        let zero_res =
            InventoryStore::manufacture_handload_batch(&conn, 1, 0, serde_json::json!({}))
                .unwrap();
        assert_eq!(zero_res["success"], false);
        let neg_res =
            InventoryStore::manufacture_handload_batch(&conn, 1, -5, serde_json::json!({}))
                .unwrap();
        assert_eq!(neg_res["success"], false);

        // 2. complete_maintenance_task records "Cleaning" for legacy_* tasks
        InventoryStore::insert_firearm(
            &conn,
            serde_json::json!({
                "id": 1,
                "make": "Ruger",
                "model": "10/22",
                "caliber": ".22 LR",
                "round_count": 500
            }),
        )
        .unwrap();

        let done = InventoryStore::complete_maintenance_task(
            &conn,
            1,
            "legacy_1",
            serde_json::json!({
                "date": "2026-10-01",
                "type": "Repair",
                "action_performed": "Standard Cleaning & Inspection"
            }),
        )
        .unwrap();
        assert!(done);

        // 3. log_range_session preserves baseline round_count (500 + 100 = 600)
        InventoryStore::log_range_session(
            &conn,
            serde_json::json!({
                "firearm_id": 1,
                "rounds_fired": 100,
                "date": "2026-10-02",
                "notes": "Range verification"
            }),
        )
        .unwrap();

        let firearms = InventoryStore::get_firearms(&conn).unwrap();
        let f = firearms.iter().find(|item| item["id"] == 1).unwrap();
        assert_eq!(f["round_count"], 600);
        let logs = f["logs"].as_array().unwrap();
        assert_eq!(logs[0]["type"], "Cleaning");
        assert_eq!(logs[1]["type"], "Range");
    }
}
