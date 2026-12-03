#![allow(clippy::explicit_counter_loop)]

use rusqlite::{params, Connection, OpenFlags, Result};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

/// Normalizes a header or column name for resilient synonym matching across competitor schemas.
pub fn normalize_key(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
}

/// Helper to search a JSON map for a string value matching any given synonyms.
pub fn find_val_by_synonyms(map: &serde_json::Map<String, Value>, synonyms: &[&str]) -> Option<String> {
    for syn in synonyms {
        let norm_syn = normalize_key(syn);
        for (k, v) in map {
            if normalize_key(k) == norm_syn {
                if let Some(s) = v.as_str() {
                    let st = s.trim();
                    if !st.is_empty() {
                        return Some(st.to_string());
                    }
                } else if let Some(n) = v.as_i64() {
                    return Some(n.to_string());
                } else if let Some(f) = v.as_f64() {
                    return Some(f.to_string());
                } else if let Some(b) = v.as_bool() {
                    return Some(b.to_string());
                }
            }
        }
    }
    None
}

/// Helper to parse currency or numeric strings/values into f64.
pub fn find_num_by_synonyms(map: &serde_json::Map<String, Value>, synonyms: &[&str]) -> Option<f64> {
    for syn in synonyms {
        let norm_syn = normalize_key(syn);
        for (k, v) in map {
            if normalize_key(k) == norm_syn {
                if let Some(f) = v.as_f64() {
                    return Some(f);
                } else if let Some(n) = v.as_i64() {
                    return Some(n as f64);
                } else if let Some(s) = v.as_str() {
                    let cleaned = s.replace(['$', ','], "").trim().to_string();
                    if let Ok(val) = cleaned.parse::<f64>() {
                        return Some(val);
                    }
                }
            }
        }
    }
    None
}

/// Helper to find a table in SQLite master case-insensitively across multiple candidate synonyms.
pub fn find_matching_table(conn: &Connection, candidates: &[&str]) -> Option<String> {
    let mut stmt = match conn.prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'") {
        Ok(s) => s,
        Err(_) => return None,
    };
    let tables: Vec<String> = stmt
        .query_map([], |r| r.get(0))
        .ok()?
        .filter_map(|r| r.ok())
        .collect();

    for cand in candidates {
        if let Some(found) = tables.iter().find(|t| t.eq_ignore_ascii_case(cand)) {
            return Some(found.clone());
        }
    }
    None
}

/// Flexible ID parser handling JSON numbers, numeric strings, UUID strings, or fallback index
pub fn get_id_str(item: &Value, fallback_idx: usize) -> String {
    if let Some(s) = item.get("id").and_then(|v| v.as_str()) {
        if !s.is_empty() {
            return s.to_string();
        }
    }
    if let Some(n) = item.get("id").and_then(|v| v.as_i64()) {
        return n.to_string();
    }
    fallback_idx.to_string()
}

/// Helper to find array in JSON root matching candidate keys (e.g. "firearms", "guns", "weapons")
fn get_json_array<'a>(root: &'a Value, keys: &[&str]) -> Option<&'a Vec<Value>> {
    for k in keys {
        if let Some(arr) = root.get(*k).and_then(|v| v.as_array()) {
            return Some(arr);
        }
    }
    None
}

fn remap_id_array(val: &mut serde_json::Map<String, Value>, key: &str, id_map: &HashMap<i64, i64>) {
    if id_map.is_empty() {
        return;
    }
    if let Some(arr) = val.get_mut(key).and_then(|v| v.as_array_mut()) {
        for entry in arr.iter_mut() {
            if let Some(old_id) = entry.as_i64() {
                if let Some(&new_id) = id_map.get(&old_id) {
                    *entry = Value::Number(new_id.into());
                }
            }
        }
    }
}

fn remap_accessory_mounts(acc_obj: &mut serde_json::Map<String, Value>, firearm_id_map: &HashMap<i64, i64>) {
    if firearm_id_map.is_empty() {
        return;
    }
    if let Some(fid) = acc_obj.get("mountedOnFirearmId").and_then(|v| v.as_i64()) {
        if let Some(&new_fid) = firearm_id_map.get(&fid) {
            acc_obj.insert("mountedOnFirearmId".to_string(), Value::Number(new_fid.into()));
        }
    }
    if let Some(mounts) = acc_obj.get_mut("mounts").and_then(|v| v.as_array_mut()) {
        for m in mounts.iter_mut() {
            if let Some(mobj) = m.as_object_mut() {
                if let Some(fid) = mobj.get("firearmId").and_then(|v| v.as_i64()) {
                    if let Some(&new_fid) = firearm_id_map.get(&fid) {
                        mobj.insert("firearmId".to_string(), Value::Number(new_fid.into()));
                    }
                }
                if let Some(fid) = mobj.get("firearm_id").and_then(|v| v.as_i64()) {
                    if let Some(&new_fid) = firearm_id_map.get(&fid) {
                        mobj.insert("firearm_id".to_string(), Value::Number(new_fid.into()));
                    }
                }
            }
        }
    }
}

/// Imports any external SQLite database into the active connection,
/// translating table names and column schemas from competitor software (MyGunDB, GunSafe, GunLog, Gun Tracker, etc.)
pub fn import_sqlite(dest_conn: &mut Connection, source_path: &Path) -> Result<usize, String> {
    if !source_path.exists() {
        return Err(format!("Source database file not found: {}", source_path.display()));
    }

    let src_conn = Connection::open_with_flags(source_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("Failed to open source SQLite database: {}", e))?;

    let mut total_imported = 0;
    let tx = dest_conn.transaction().map_err(|e| e.to_string())?;
    let mut firearm_id_map: HashMap<i64, i64> = HashMap::new();
    let mut ammo_id_map: HashMap<i64, i64> = HashMap::new();
    let mut acc_id_map: HashMap<i64, i64> = HashMap::new();
    let mut comp_id_map: HashMap<i64, i64> = HashMap::new();

    // 1. Firearms Table Detection & Migration
    let firearm_cands = &["firearms", "guns", "weapons", "firearm", "gun_inventory", "inventory", "armory", "arms"];
    if let Some(table_name) = find_matching_table(&src_conn, firearm_cands) {
        let mut cur_max_id: i64 = tx
            .query_row("SELECT COALESCE(MAX(id), 0) FROM firearms", [], |r| r.get(0))
            .unwrap_or(0);

        let query = format!("SELECT * FROM \"{}\"", table_name);
        let mut stmt = src_conn.prepare(&query).map_err(|e| e.to_string())?;
        let col_names: Vec<String> = stmt.column_names().map(|s| s.to_string()).collect();
        let data_idx = col_names.iter().position(|c| c.eq_ignore_ascii_case("data"));

        let mut rows_to_insert = Vec::new();

        let mut cursor = stmt.query([]).map_err(|e| e.to_string())?;
        while let Some(row) = cursor.next().map_err(|e| e.to_string())? {
            // Check if native ArmoryVault JSON 'data' column exists and is valid
            if let Some(idx) = data_idx {
                if let Ok(raw_str) = row.get::<_, String>(idx) {
                    if let Ok(mut parsed_obj) = serde_json::from_str::<Value>(&raw_str) {
                        if parsed_obj.is_object() {
                            let orig_id = parsed_obj.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
                            cur_max_id += 1;
                            let id = cur_max_id;
                            if orig_id > 0 {
                                firearm_id_map.insert(orig_id, id);
                            }
                            if let Some(obj) = parsed_obj.as_object_mut() {
                                obj.insert("id".to_string(), Value::Number(id.into()));
                            }
                            let make = parsed_obj.get("make").and_then(|v| v.as_str()).map(|s| s.to_string());
                            let model = parsed_obj.get("model").and_then(|v| v.as_str()).map(|s| s.to_string());
                            let serial = parsed_obj.get("serial_number").and_then(|v| v.as_str()).map(|s| s.to_string());
                            let caliber = parsed_obj.get("caliber").and_then(|v| v.as_str()).map(|s| s.to_string());
                            let data_str = serde_json::to_string(&parsed_obj).unwrap_or(raw_str);
                            rows_to_insert.push((id, make, model, serial, caliber, data_str));
                            continue;
                        }
                    }
                }
            }

            // Competitor table: extract every column into a JSON map
            let mut map = serde_json::Map::new();
            let mut row_id: i64 = 0;
            for (i, name) in col_names.iter().enumerate() {
                if let Ok(val) = row.get_ref(i) {
                    let jval = match val.data_type() {
                        rusqlite::types::Type::Null => Value::Null,
                        rusqlite::types::Type::Integer => {
                            let n: i64 = row.get(i).unwrap_or(0);
                            if name.eq_ignore_ascii_case("id") || name.eq_ignore_ascii_case("gun_id") || name.eq_ignore_ascii_case("firearm_id") {
                                row_id = n;
                            }
                            Value::Number(n.into())
                        }
                        rusqlite::types::Type::Real => {
                            let f: f64 = row.get(i).unwrap_or(0.0);
                            serde_json::Number::from_f64(f).map(Value::Number).unwrap_or(Value::Null)
                        }
                        rusqlite::types::Type::Text => {
                            let s: String = row.get(i).unwrap_or_default();
                            Value::String(s)
                        }
                        rusqlite::types::Type::Blob => Value::Null,
                    };
                    map.insert(name.clone(), jval);
                }
            }

            // Map competitor synonyms to canonical fields
            let make = find_val_by_synonyms(&map, &[
                "make", "manufacturer", "mfg", "brand", "builder", "maker",
                "manufacturer and/or importer", "importer", "gun manufacturer"
            ]);
            let model = find_val_by_synonyms(&map, &[
                "model", "model name", "firearm model", "gun model", "name",
                "item", "firearm name", "gun name", "item name", "firearm"
            ]);
            let serial = find_val_by_synonyms(&map, &[
                "serial number", "serial", "serial no", "serial no.", "serial #",
                "sn", "s n", "serialno", "serialnum", "serial_no", "ser no", "ser no.", "ser#"
            ]);
            let caliber = find_val_by_synonyms(&map, &[
                "caliber", "cal", "gauge", "chambering", "bore", "caliber / gauge",
                "caliber/gauge", "cal / gauge", "cal/gauge", "caliber or gauge"
            ]);
            let firearm_type = find_val_by_synonyms(&map, &["firearm type", "type", "category", "classification", "kind", "gun type", "weapon type"]);
            let action_type = find_val_by_synonyms(&map, &["action type", "action", "mechanism", "operating system"]);
            let barrel_length = find_val_by_synonyms(&map, &["barrel length", "barrel", "bbl", "barrel len", "length"]);
            let condition = find_val_by_synonyms(&map, &["condition", "grade", "state", "quality", "grading"]);
            let finish = find_val_by_synonyms(&map, &["finish", "color", "coating", "metal finish"]);
            let purchase_date = find_val_by_synonyms(&map, &["purchase date", "acquisition date", "acquired date", "date acquired", "date purchased", "buy date", "date of acquisition", "acquired on"]);
            let purchase_price = find_num_by_synonyms(&map, &["purchase price", "cost", "price", "acquisition cost", "amount paid", "purchase cost", "acquisition price", "acquired cost"]);
            let purchased_from = find_val_by_synonyms(&map, &["purchased from", "acquired from", "seller", "dealer", "vendor", "store", "shop", "ffl", "source", "name and address of person from whom acquired"]);
            let round_count = find_num_by_synonyms(&map, &["round count", "rounds fired", "rounds", "shot count", "total rounds", "shots fired"]).map(|f| f as i64);
            let notes = find_val_by_synonyms(&map, &["notes", "comments", "description", "remarks", "memo", "details"]);
            let is_sold = find_val_by_synonyms(&map, &["is sold", "sold", "disposed", "status"]).map(|s| s.to_lowercase() == "sold" || s.to_lowercase() == "true" || s == "1");
            let sold_date = find_val_by_synonyms(&map, &["sold date", "disposition date", "date sold", "date of disposition"]);
            let sold_price = find_num_by_synonyms(&map, &["sold price", "disposition price", "sale price", "amount received", "disposition amount", "transfer price"]);
            let sold_to_name = find_val_by_synonyms(&map, &["sold to name", "sold to", "buyer", "disposition to", "purchaser", "transferee", "name and address of person to whom transferred"]);

            cur_max_id += 1;
            let id = cur_max_id;
            if row_id > 0 {
                firearm_id_map.insert(row_id, id);
            }

            // Inject canonical attributes into map
            map.insert("id".to_string(), Value::Number(id.into()));
            if let Some(ref m) = make { map.insert("make".to_string(), Value::String(m.clone())); }
            if let Some(ref m) = model { map.insert("model".to_string(), Value::String(m.clone())); }
            if let Some(ref s) = serial { map.insert("serial_number".to_string(), Value::String(s.clone())); }
            if let Some(ref c) = caliber { map.insert("caliber".to_string(), Value::String(c.clone())); }
            if let Some(ref t) = firearm_type { map.insert("firearm_type".to_string(), Value::String(t.clone())); }
            if let Some(ref a) = action_type { map.insert("action_type".to_string(), Value::String(a.clone())); }
            if let Some(ref b) = barrel_length { map.insert("barrel_length".to_string(), Value::String(b.clone())); }
            if let Some(ref c) = condition { map.insert("condition".to_string(), Value::String(c.clone())); }
            if let Some(ref f) = finish { map.insert("finish".to_string(), Value::String(f.clone())); }
            if let Some(ref p) = purchase_date { map.insert("purchase_date".to_string(), Value::String(p.clone())); }
            if let Some(p) = purchase_price { map.insert("purchase_price".to_string(), serde_json::Number::from_f64(p).map(Value::Number).unwrap_or(Value::Null)); }
            if let Some(ref p) = purchased_from { map.insert("purchased_from".to_string(), Value::String(p.clone())); }
            if let Some(r) = round_count { map.insert("round_count".to_string(), Value::Number(r.into())); }
            if let Some(ref n) = notes { map.insert("notes".to_string(), Value::String(n.clone())); }
            if let Some(s) = is_sold { map.insert("is_sold".to_string(), Value::Bool(s)); }
            if let Some(ref d) = sold_date { map.insert("sold_date".to_string(), Value::String(d.clone())); }
            if let Some(p) = sold_price { map.insert("sold_price".to_string(), serde_json::Number::from_f64(p).map(Value::Number).unwrap_or(Value::Null)); }
            if let Some(ref b) = sold_to_name { map.insert("sold_to_name".to_string(), Value::String(b.clone())); }

            let data_str = serde_json::to_string(&Value::Object(map)).unwrap_or_default();
            rows_to_insert.push((id, make, model, serial, caliber, data_str));
        }

        for (id, make, model, serial, cal, data) in rows_to_insert {
            let _ = tx.execute(
                "INSERT OR REPLACE INTO firearms (id, make, model, serial_number, caliber, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, make, model, serial, cal, data],
            );
            total_imported += 1;
        }
    }

    // 2. Ammo Table Detection & Migration
    let ammo_cands = &["ammo", "ammunition", "ammo_inventory", "cartridges", "ammos", "ammunitions"];
    if let Some(table_name) = find_matching_table(&src_conn, ammo_cands) {
        let mut cur_max_id: i64 = tx
            .query_row("SELECT COALESCE(MAX(id), 0) FROM ammo", [], |r| r.get(0))
            .unwrap_or(0);

        let query = format!("SELECT * FROM \"{}\"", table_name);
        let mut stmt = src_conn.prepare(&query).map_err(|e| e.to_string())?;
        let col_names: Vec<String> = stmt.column_names().map(|s| s.to_string()).collect();
        let data_idx = col_names.iter().position(|c| c.eq_ignore_ascii_case("data"));

        let mut rows_to_insert = Vec::new();
        let mut cursor = stmt.query([]).map_err(|e| e.to_string())?;
        while let Some(row) = cursor.next().map_err(|e| e.to_string())? {
            if let Some(idx) = data_idx {
                if let Ok(raw_str) = row.get::<_, String>(idx) {
                    if let Ok(mut parsed_obj) = serde_json::from_str::<Value>(&raw_str) {
                        if parsed_obj.is_object() {
                            let orig_id = parsed_obj.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
                            cur_max_id += 1;
                            let id = cur_max_id;
                            if orig_id > 0 {
                                ammo_id_map.insert(orig_id, id);
                            }
                            if let Some(obj) = parsed_obj.as_object_mut() {
                                obj.insert("id".to_string(), Value::Number(id.into()));
                            }
                            let cal = parsed_obj.get("caliber").and_then(|v| v.as_str()).map(|s| s.to_string());
                            let brand = parsed_obj.get("brand").or_else(|| parsed_obj.get("manufacturer")).and_then(|v| v.as_str()).map(|s| s.to_string());
                            let btype = parsed_obj.get("bullet_type").or_else(|| parsed_obj.get("bulletType")).and_then(|v| v.as_str()).map(|s| s.to_string());
                            let data_str = serde_json::to_string(&parsed_obj).unwrap_or(raw_str);
                            rows_to_insert.push((id, cal, brand, btype, data_str));
                            continue;
                        }
                    }
                }
            }

            let mut map = serde_json::Map::new();
            let mut row_id: i64 = 0;
            for (i, name) in col_names.iter().enumerate() {
                if let Ok(val) = row.get_ref(i) {
                    let jval = match val.data_type() {
                        rusqlite::types::Type::Null => Value::Null,
                        rusqlite::types::Type::Integer => {
                            let n: i64 = row.get(i).unwrap_or(0);
                            if name.eq_ignore_ascii_case("id") { row_id = n; }
                            Value::Number(n.into())
                        }
                        rusqlite::types::Type::Real => {
                            let f: f64 = row.get(i).unwrap_or(0.0);
                            serde_json::Number::from_f64(f).map(Value::Number).unwrap_or(Value::Null)
                        }
                        rusqlite::types::Type::Text => Value::String(row.get(i).unwrap_or_default()),
                        rusqlite::types::Type::Blob => Value::Null,
                    };
                    map.insert(name.clone(), jval);
                }
            }

            let caliber = find_val_by_synonyms(&map, &["caliber", "cal", "gauge", "cartridge", "chambering", "caliber / gauge"]);
            let brand = find_val_by_synonyms(&map, &["brand", "manufacturer", "mfg", "make", "brand name", "ammo manufacturer"]);
            let bullet_type = find_val_by_synonyms(&map, &["bullet type", "bullet_type", "bulletType", "bullet style", "bullet design", "type"]);
            let round_count = find_num_by_synonyms(&map, &["quantity", "round count", "rounds", "count", "current stock", "inventory", "in stock rounds"]).map(|f| f as i64);

            cur_max_id += 1;
            let id = cur_max_id;
            if row_id > 0 {
                ammo_id_map.insert(row_id, id);
            }

            map.insert("id".to_string(), Value::Number(id.into()));
            if !map.contains_key("type") {
                map.insert("type".to_string(), Value::String("factory".to_string()));
            }
            if let Some(ref c) = caliber { map.insert("caliber".to_string(), Value::String(c.clone())); }
            if let Some(ref b) = brand {
                map.insert("brand".to_string(), Value::String(b.clone()));
                map.insert("manufacturer".to_string(), Value::String(b.clone()));
            }
            if let Some(ref bt) = bullet_type {
                map.insert("bulletType".to_string(), Value::String(bt.clone()));
                map.insert("bullet_type".to_string(), Value::String(bt.clone()));
                map.insert("projectile".to_string(), Value::String(bt.clone()));
            }
            if let Some(rc) = round_count {
                map.insert("count".to_string(), Value::Number(rc.into()));
                map.insert("roundCount".to_string(), Value::Number(rc.into()));
                map.insert("round_count".to_string(), Value::Number(rc.into()));
                map.insert("quantity".to_string(), Value::Number(rc.into()));
            }

            let data_str = serde_json::to_string(&Value::Object(map)).unwrap_or_default();
            rows_to_insert.push((id, caliber, brand, bullet_type, data_str));
        }

        for (id, cal, brand, btype, data) in rows_to_insert {
            let _ = tx.execute(
                "INSERT OR REPLACE INTO ammo (id, caliber, brand, bullet_type, data) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, cal, brand, btype, data],
            );
            total_imported += 1;
        }
    }

    // 3. Accessories Table Detection & Migration
    let acc_cands = &["accessories", "gear", "attachments", "optics", "accessory", "parts", "equipment"];
    if let Some(table_name) = find_matching_table(&src_conn, acc_cands) {
        let mut cur_max_id: i64 = tx
            .query_row("SELECT COALESCE(MAX(id), 0) FROM accessories", [], |r| r.get(0))
            .unwrap_or(0);

        let query = format!("SELECT * FROM \"{}\"", table_name);
        let mut stmt = src_conn.prepare(&query).map_err(|e| e.to_string())?;
        let col_names: Vec<String> = stmt.column_names().map(|s| s.to_string()).collect();
        let data_idx = col_names.iter().position(|c| c.eq_ignore_ascii_case("data"));

        let mut rows_to_insert = Vec::new();
        let mut cursor = stmt.query([]).map_err(|e| e.to_string())?;
        while let Some(row) = cursor.next().map_err(|e| e.to_string())? {
            if let Some(idx) = data_idx {
                if let Ok(raw_str) = row.get::<_, String>(idx) {
                    if let Ok(mut parsed_obj) = serde_json::from_str::<Value>(&raw_str) {
                        if parsed_obj.is_object() {
                            let orig_id = parsed_obj.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
                            cur_max_id += 1;
                            let id = cur_max_id;
                            if orig_id > 0 {
                                acc_id_map.insert(orig_id, id);
                            }
                            if let Some(obj) = parsed_obj.as_object_mut() {
                                obj.insert("id".to_string(), Value::Number(id.into()));
                                remap_accessory_mounts(obj, &firearm_id_map);
                            }
                            let name = parsed_obj.get("name").and_then(|v| v.as_str()).map(|s| s.to_string());
                            let cat = parsed_obj.get("category").or_else(|| parsed_obj.get("type")).and_then(|v| v.as_str()).map(|s| s.to_string());
                            let data_str = serde_json::to_string(&parsed_obj).unwrap_or(raw_str);
                            rows_to_insert.push((id, name, cat, data_str));
                            continue;
                        }
                    }
                }
            }

            let mut map = serde_json::Map::new();
            let mut row_id: i64 = 0;
            for (i, name) in col_names.iter().enumerate() {
                if let Ok(val) = row.get_ref(i) {
                    let jval = match val.data_type() {
                        rusqlite::types::Type::Null => Value::Null,
                        rusqlite::types::Type::Integer => {
                            let n: i64 = row.get(i).unwrap_or(0);
                            if name.eq_ignore_ascii_case("id") { row_id = n; }
                            Value::Number(n.into())
                        }
                        rusqlite::types::Type::Real => {
                            let f: f64 = row.get(i).unwrap_or(0.0);
                            serde_json::Number::from_f64(f).map(Value::Number).unwrap_or(Value::Null)
                        }
                        rusqlite::types::Type::Text => Value::String(row.get(i).unwrap_or_default()),
                        rusqlite::types::Type::Blob => Value::Null,
                    };
                    map.insert(name.clone(), jval);
                }
            }

            let name = find_val_by_synonyms(&map, &["name", "item name", "title", "description", "accessory name", "model"]);
            let cat = find_val_by_synonyms(&map, &["category", "type", "cat", "kind", "accessory type", "equipment type"]);

            cur_max_id += 1;
            let id = cur_max_id;
            if row_id > 0 {
                acc_id_map.insert(row_id, id);
            }

            map.insert("id".to_string(), Value::Number(id.into()));
            if let Some(ref n) = name { map.insert("name".to_string(), Value::String(n.clone())); }
            if let Some(ref c) = cat { map.insert("category".to_string(), Value::String(c.clone())); }
            remap_accessory_mounts(&mut map, &firearm_id_map);

            let data_str = serde_json::to_string(&Value::Object(map)).unwrap_or_default();
            rows_to_insert.push((id, name, cat, data_str));
        }

        for (id, name, cat, data) in rows_to_insert {
            let _ = tx.execute(
                "INSERT OR REPLACE INTO accessories (id, name, category, data) VALUES (?1, ?2, ?3, ?4)",
                params![id, name, cat, data],
            );
            total_imported += 1;
        }
    }

    // 4. Reloading Components Table Detection & Migration (before Storage Locations so IDs can be remapped)
    let comp_cands = &["components", "reloading", "reloading_components", "reloading_supplies", "supplies", "reload_components"];
    if let Some(table_name) = find_matching_table(&src_conn, comp_cands) {
        let mut cur_max_id: i64 = tx
            .query_row("SELECT COALESCE(MAX(id), 0) FROM components", [], |r| r.get(0))
            .unwrap_or(0);

        let query = format!("SELECT * FROM \"{}\"", table_name);
        let mut stmt = src_conn.prepare(&query).map_err(|e| e.to_string())?;
        let col_names: Vec<String> = stmt.column_names().map(|s| s.to_string()).collect();
        let data_idx = col_names.iter().position(|c| c.eq_ignore_ascii_case("data"));

        let mut rows_to_insert = Vec::new();
        let mut cursor = stmt.query([]).map_err(|e| e.to_string())?;
        while let Some(row) = cursor.next().map_err(|e| e.to_string())? {
            let orig_id = row.get::<_, i64>(0).unwrap_or(0);
            cur_max_id += 1;
            let id = cur_max_id;
            if orig_id > 0 {
                comp_id_map.insert(orig_id, id);
            }
            let ctype: Option<String> = col_names.iter().position(|c| c.eq_ignore_ascii_case("type")).and_then(|i| row.get(i).ok());
            let caliber: Option<String> = col_names.iter().position(|c| c.eq_ignore_ascii_case("caliber")).and_then(|i| row.get(i).ok());
            let data: String = if let Some(idx) = data_idx {
                if let Ok(raw) = row.get::<_, String>(idx) {
                    if let Ok(mut parsed) = serde_json::from_str::<Value>(&raw) {
                        if let Some(obj) = parsed.as_object_mut() {
                            obj.insert("id".to_string(), Value::Number(id.into()));
                        }
                        serde_json::to_string(&parsed).unwrap_or(raw)
                    } else {
                        raw
                    }
                } else {
                    serde_json::json!({ "id": id, "type": ctype, "caliber": caliber }).to_string()
                }
            } else {
                serde_json::json!({ "id": id, "type": ctype, "caliber": caliber }).to_string()
            };
            rows_to_insert.push((id, ctype, caliber, data));
        }

        for (id, ctype, cal, data) in rows_to_insert {
            let _ = tx.execute(
                "INSERT OR REPLACE INTO components (id, type, caliber, data) VALUES (?1, ?2, ?3, ?4)",
                params![id, ctype, cal, data],
            );
            total_imported += 1;
        }
    }

    // 5. Storage Locations Table Detection & Migration (remaps item references)
    let loc_cands = &["storage_locations", "locations", "safes", "storage", "vaults", "lockers"];
    if let Some(table_name) = find_matching_table(&src_conn, loc_cands) {
        let mut cur_max_loc_id: i64 = tx
            .query_row("SELECT COALESCE(MAX(CAST(id AS INTEGER)), 0) FROM storage_locations", [], |r| r.get(0))
            .unwrap_or(0);
        let query = format!("SELECT * FROM \"{}\"", table_name);
        let mut stmt = src_conn.prepare(&query).map_err(|e| e.to_string())?;
        let col_names: Vec<String> = stmt.column_names().map(|s| s.to_string()).collect();
        let data_idx = col_names.iter().position(|c| c.eq_ignore_ascii_case("data"));

        let mut rows_to_insert = Vec::new();
        let mut cursor = stmt.query([]).map_err(|e| e.to_string())?;
        while let Some(row) = cursor.next().map_err(|e| e.to_string())? {
            cur_max_loc_id += 1;
            let id_num = cur_max_loc_id;
            let id = id_num.to_string();

            let name: String = col_names.iter().position(|c| c.eq_ignore_ascii_case("name"))
                .and_then(|i| row.get(i).ok())
                .unwrap_or_else(|| "Storage Space".to_string());

            let data: String = if let Some(idx) = data_idx {
                if let Ok(raw) = row.get::<_, String>(idx) {
                    if let Ok(mut parsed) = serde_json::from_str::<Value>(&raw) {
                        if let Some(obj) = parsed.as_object_mut() {
                            obj.insert("id".to_string(), Value::Number(id_num.into()));
                            remap_id_array(obj, "firearmIds", &firearm_id_map);
                            remap_id_array(obj, "ammoIds", &ammo_id_map);
                            remap_id_array(obj, "accessoryIds", &acc_id_map);
                            remap_id_array(obj, "componentIds", &comp_id_map);
                        }
                        serde_json::to_string(&parsed).unwrap_or(raw)
                    } else {
                        raw
                    }
                } else {
                    serde_json::json!({ "id": id_num, "name": name }).to_string()
                }
            } else {
                serde_json::json!({ "id": id_num, "name": name }).to_string()
            };

            rows_to_insert.push((id, name, data));
        }

        for (id, name, data) in rows_to_insert {
            let _ = tx.execute(
                "INSERT OR REPLACE INTO storage_locations (id, name, data) VALUES (?1, ?2, ?3)",
                params![id, name, data],
            );
            total_imported += 1;
        }
    }

    // 6. Custom SKUs
    let sku_cands = &["skus", "barcodes", "custom_skus", "upcs"];
    if let Some(table_name) = find_matching_table(&src_conn, sku_cands) {
        let query = format!("SELECT * FROM \"{}\"", table_name);
        if let Ok(mut stmt) = src_conn.prepare(&query) {
            let col_names: Vec<String> = stmt.column_names().map(|s| s.to_string()).collect();
            if col_names.len() >= 2 {
                if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
                    for r in rows.flatten() {
                        let (id, data) = r;
                        let _ = tx.execute("INSERT OR REPLACE INTO skus (id, data) VALUES (?1, ?2)", params![id, data]);
                        total_imported += 1;
                    }
                }
            }
        }
    }

    // 7. Activity Log
    let log_cands = &["activity_log", "activity", "logs", "maintenance", "history", "audit_log"];
    if let Some(table_name) = find_matching_table(&src_conn, log_cands) {
        let query = format!("SELECT * FROM \"{}\"", table_name);
        if let Ok(mut stmt) = src_conn.prepare(&query) {
            let col_names: Vec<String> = stmt.column_names().map(|s| s.to_string()).collect();
            let data_idx = col_names.iter().position(|c| c.eq_ignore_ascii_case("data"));
            let ts_idx = col_names.iter().position(|c| c.eq_ignore_ascii_case("timestamp"));
            let act_idx = col_names.iter().position(|c| c.eq_ignore_ascii_case("action"));

            if let Ok(rows) = stmt.query_map([], |row| {
                let ts: String = ts_idx.and_then(|i| row.get(i).ok()).unwrap_or_default();
                let act: String = act_idx.and_then(|i| row.get(i).ok()).unwrap_or_else(|| "LOG".to_string());
                let data: String = data_idx.and_then(|i| row.get(i).ok()).unwrap_or_default();
                Ok((ts, act, data))
            }) {
                for r in rows.flatten() {
                    let (ts, act, data) = r;
                    let _ = tx.execute(
                        "INSERT INTO activity_log (timestamp, action, data) VALUES (?1, ?2, ?3)",
                        params![ts, act, data],
                    );
                    total_imported += 1;
                }
            }
        }
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(total_imported)
}

/// Auto-detects delimiter from the first line of CSV/TSV content.
pub fn detect_delimiter(first_line: &str) -> char {
    let commas = first_line.chars().filter(|&c| c == ',').count();
    let tabs = first_line.chars().filter(|&c| c == '\t').count();
    let semis = first_line.chars().filter(|&c| c == ';').count();
    let pipes = first_line.chars().filter(|&c| c == '|').count();

    if tabs > commas && tabs > semis {
        '\t'
    } else if semis > commas && semis > tabs {
        ';'
    } else if pipes > commas && pipes > tabs {
        '|'
    } else {
        ','
    }
}

/// Tokenizes CSV/TSV text adhering to RFC 4180 with support for escaped quotes and multiline cells.
pub fn parse_csv_records(content: &str) -> (Vec<String>, Vec<Vec<String>>) {
    let clean = content.strip_prefix('\u{feff}').unwrap_or(content);

    let first_line = clean.lines().next().unwrap_or("");
    let delimiter = detect_delimiter(first_line);

    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut current_field = String::new();
    let mut in_quotes = false;

    let chars: Vec<char> = clean.chars().collect();
    let len = chars.len();
    let mut i = 0;

    while i < len {
        let ch = chars[i];
        let next_ch = if i + 1 < len { Some(chars[i + 1]) } else { None };

        if in_quotes {
            if ch == '"' {
                if next_ch == Some('"') {
                    current_field.push('"');
                    i += 2;
                    continue;
                } else {
                    in_quotes = false;
                    i += 1;
                    continue;
                }
            } else {
                current_field.push(ch);
                i += 1;
                continue;
            }
        } else {
            if ch == '"' && current_field.trim().is_empty() {
                current_field.clear();
                in_quotes = true;
                i += 1;
                continue;
            } else if ch == delimiter {
                current_row.push(current_field.trim().to_string());
                current_field.clear();
                i += 1;
                continue;
            } else if ch == '\r' || ch == '\n' {
                if ch == '\r' && next_ch == Some('\n') {
                    i += 1;
                }
                current_row.push(current_field.trim().to_string());
                current_field.clear();
                if current_row.iter().any(|field| !field.is_empty()) {
                    rows.push(current_row);
                }
                current_row = Vec::new();
                i += 1;
                continue;
            } else {
                current_field.push(ch);
                i += 1;
                continue;
            }
        }
    }

    if !current_field.is_empty() || !current_row.is_empty() {
        current_row.push(current_field.trim().to_string());
        if current_row.iter().any(|field| !field.is_empty()) {
            rows.push(current_row);
        }
    }

    if rows.is_empty() {
        return (Vec::new(), Vec::new());
    }

    let headers = rows.remove(0);
    (headers, rows)
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum CsvEntity {
    Firearms,
    Ammo,
    Components,
    Accessories,
}

/// Detects the target inventory entity from header columns across all competitor formats.
pub fn detect_csv_entity(headers: &[String]) -> CsvEntity {
    let norm_headers: Vec<String> = headers.iter().map(|h| normalize_key(h)).collect();

    let mut firearm_score = 0;
    let mut ammo_score = 0;
    let mut comp_score = 0;
    let mut acc_score = 0;

    for h in &norm_headers {
        if h.contains("serial") || h.contains("barrel") || h.contains("action") || h == "model" || h == "model name" || h.contains("firearm") || h.contains("gun") || h.contains("disposition") || h.contains("importer") || h == "make" || h.contains("weapon") {
            firearm_score += 4;
        }

        if h.contains("bullet") || h.contains("round") || h.contains("powder") || h.contains("primer") || h.contains("brass") || h.contains("ammo") || h.contains("cartridge") || h.contains("grain") || h.contains("cpr") || h == "inventory" || h == "current stock" || h == "in stock rounds" {
            ammo_score += 4;
        }

        if h.contains("component") || h.contains("reloading") || h.contains("powder weight") || h.contains("primer size") {
            comp_score += 5;
        }

        if h.contains("accessory") || h.contains("optic") || h.contains("scope") || h.contains("holster") || h.contains("suppressor") || h.contains("mount") {
            acc_score += 5;
        }
    }

    if ammo_score > firearm_score && ammo_score >= comp_score && ammo_score >= acc_score {
        CsvEntity::Ammo
    } else if firearm_score >= ammo_score && firearm_score >= comp_score && firearm_score >= acc_score && firearm_score > 0 {
        CsvEntity::Firearms
    } else if comp_score > firearm_score && comp_score > ammo_score && comp_score > acc_score {
        CsvEntity::Components
    } else if acc_score > firearm_score && acc_score > ammo_score && acc_score > comp_score {
        CsvEntity::Accessories
    } else {
        CsvEntity::Firearms
    }
}


/// Imports CSV or TSV file content directly into destination SQLite connection.
pub fn import_csv(dest_conn: &mut Connection, csv_path: &Path) -> Result<usize, String> {
    if !csv_path.exists() {
        return Err(format!("File not found: {}", csv_path.display()));
    }
    let content = std::fs::read_to_string(csv_path)
        .map_err(|e| format!("Failed to read CSV/spreadsheet: {}", e))?;
    import_csv_content(dest_conn, &content)
}

/// Ingests CSV, TSV, or spreadsheet text content directly into the destination SQLite connection.
pub fn import_csv_content(dest_conn: &mut Connection, content: &str) -> Result<usize, String> {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return Ok(0);
    }

    // Support direct ingestion of JSON database or array passed through CSV pipeline
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
            import_json_with_mode(dest_conn, &val, false)?;
            let count: i64 = dest_conn.query_row("SELECT COUNT(*) FROM firearms", [], |r| r.get(0)).unwrap_or(0);
            return Ok(count as usize);
        }
    }

    let (headers, rows) = parse_csv_records(trimmed);
    if headers.is_empty() || rows.is_empty() {
        return Ok(0);
    }

    let entity = detect_csv_entity(&headers);
    let tx = dest_conn.transaction().map_err(|e| e.to_string())?;
    let mut imported = 0;

    match entity {
        CsvEntity::Firearms => {
            let mut cur_max_id: i64 = tx
                .query_row("SELECT COALESCE(MAX(id), 0) FROM firearms", [], |r| r.get(0))
                .unwrap_or(0);

            for row in rows {
                let mut map = serde_json::Map::new();
                for (idx, header) in headers.iter().enumerate() {
                    let val = row.get(idx).map(|s| s.as_str()).unwrap_or("");
                    map.insert(header.clone(), Value::String(val.to_string()));
                }

                let make = find_val_by_synonyms(&map, &[
                    "make", "manufacturer", "mfg", "brand", "builder", "maker",
                    "manufacturer and/or importer", "importer", "gun manufacturer"
                ]);
                let model = find_val_by_synonyms(&map, &[
                    "model", "model name", "firearm model", "gun model", "name",
                    "item", "firearm name", "gun name", "item name", "firearm"
                ]);

                // Require at least a make or model to prevent importing blank trailing lines
                if make.is_none() && model.is_none() {
                    continue;
                }

                let serial = find_val_by_synonyms(&map, &[
                    "serial number", "serial", "serial no", "serial no.", "serial #",
                    "sn", "s n", "serialno", "serialnum", "serial_no", "ser no", "ser no.", "ser#"
                ]);
                let caliber = find_val_by_synonyms(&map, &[
                    "caliber", "cal", "gauge", "chambering", "bore", "caliber / gauge",
                    "caliber/gauge", "cal / gauge", "cal/gauge", "caliber or gauge"
                ]);
                let firearm_type = find_val_by_synonyms(&map, &["firearm type", "type", "category", "classification", "kind", "gun type", "weapon type"]);
                let action_type = find_val_by_synonyms(&map, &["action type", "action", "mechanism", "operating system"]);
                let barrel_length = find_val_by_synonyms(&map, &["barrel length", "barrel", "bbl", "barrel len", "length"]);
                let condition = find_val_by_synonyms(&map, &["condition", "grade", "state", "quality", "grading"]);
                let finish = find_val_by_synonyms(&map, &["finish", "color", "coating", "metal finish"]);
                let purchase_date = find_val_by_synonyms(&map, &["purchase date", "acquisition date", "acquired date", "date acquired", "date purchased", "buy date", "date of acquisition", "acquired on"]);
                let purchase_price = find_num_by_synonyms(&map, &["purchase price", "cost", "price", "acquisition cost", "amount paid", "purchase cost", "acquisition price", "acquired cost"]);
                let purchased_from = find_val_by_synonyms(&map, &["purchased from", "acquired from", "seller", "dealer", "vendor", "store", "shop", "ffl", "source", "name and address of person from whom acquired"]);
                let round_count = find_num_by_synonyms(&map, &["round count", "rounds fired", "rounds", "shot count", "total rounds", "shots fired"]).map(|f| f as i64);
                let notes = find_val_by_synonyms(&map, &["notes", "comments", "description", "remarks", "memo", "details"]);
                let is_sold = find_val_by_synonyms(&map, &["is sold", "sold", "disposed", "status"]).map(|s| s.to_lowercase() == "sold" || s.to_lowercase() == "true" || s == "1");
                let sold_date = find_val_by_synonyms(&map, &["sold date", "disposition date", "date sold", "date of disposition"]);
                let sold_price = find_num_by_synonyms(&map, &["sold price", "disposition price", "sale price", "amount received", "disposition amount", "transfer price"]);
                let sold_to_name = find_val_by_synonyms(&map, &["sold to name", "sold to", "buyer", "disposition to", "purchaser", "transferee", "name and address of person to whom transferred"]);

                cur_max_id += 1;
                let id = cur_max_id;

                map.insert("id".to_string(), Value::Number(id.into()));
                if let Some(ref m) = make { map.insert("make".to_string(), Value::String(m.clone())); }
                if let Some(ref m) = model { map.insert("model".to_string(), Value::String(m.clone())); }
                if let Some(ref s) = serial { map.insert("serial_number".to_string(), Value::String(s.clone())); }
                if let Some(ref c) = caliber { map.insert("caliber".to_string(), Value::String(c.clone())); }
                if let Some(ref t) = firearm_type { map.insert("firearm_type".to_string(), Value::String(t.clone())); }
                if let Some(ref a) = action_type { map.insert("action_type".to_string(), Value::String(a.clone())); }
                if let Some(ref b) = barrel_length { map.insert("barrel_length".to_string(), Value::String(b.clone())); }
                if let Some(ref c) = condition { map.insert("condition".to_string(), Value::String(c.clone())); }
                if let Some(ref f) = finish { map.insert("finish".to_string(), Value::String(f.clone())); }
                if let Some(ref p) = purchase_date { map.insert("purchase_date".to_string(), Value::String(p.clone())); }
                if let Some(p) = purchase_price { map.insert("purchase_price".to_string(), serde_json::Number::from_f64(p).map(Value::Number).unwrap_or(Value::Null)); }
                if let Some(ref p) = purchased_from { map.insert("purchased_from".to_string(), Value::String(p.clone())); }
                if let Some(r) = round_count { map.insert("round_count".to_string(), Value::Number(r.into())); }
                if let Some(ref n) = notes { map.insert("notes".to_string(), Value::String(n.clone())); }
                if let Some(s) = is_sold { map.insert("is_sold".to_string(), Value::Bool(s)); }
                if let Some(ref d) = sold_date { map.insert("sold_date".to_string(), Value::String(d.clone())); }
                if let Some(p) = sold_price { map.insert("sold_price".to_string(), serde_json::Number::from_f64(p).map(Value::Number).unwrap_or(Value::Null)); }
                if let Some(ref b) = sold_to_name { map.insert("sold_to_name".to_string(), Value::String(b.clone())); }

                let data_str = serde_json::to_string(&Value::Object(map)).unwrap_or_default();
                let _ = tx.execute(
                    "INSERT INTO firearms (id, make, model, serial_number, caliber, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![id, make, model, serial, caliber, data_str],
                );
                imported += 1;
            }
        }
        CsvEntity::Ammo => {
            let mut cur_max_id: i64 = tx
                .query_row("SELECT COALESCE(MAX(id), 0) FROM ammo", [], |r| r.get(0))
                .unwrap_or(0);

            for row in rows {
                let mut map = serde_json::Map::new();
                for (idx, header) in headers.iter().enumerate() {
                    let val = row.get(idx).map(|s| s.as_str()).unwrap_or("");
                    map.insert(header.clone(), Value::String(val.to_string()));
                }

                let caliber = find_val_by_synonyms(&map, &["caliber", "cal", "gauge", "cartridge", "chambering", "caliber / gauge"]);
                let brand = find_val_by_synonyms(&map, &["brand", "manufacturer", "mfg", "make", "brand name", "ammo manufacturer"]);
                let bullet_type = find_val_by_synonyms(&map, &["bullet type", "bullet_type", "bulletType", "bullet style", "bullet design", "type"]);
                let round_count = find_num_by_synonyms(&map, &["quantity", "round count", "rounds", "count", "current stock", "inventory", "in stock rounds"]).map(|f| f as i64);

                if caliber.is_none() && brand.is_none() {
                    continue;
                }

                cur_max_id += 1;
                let id = cur_max_id;

                map.insert("id".to_string(), Value::Number(id.into()));
                if !map.contains_key("type") {
                    map.insert("type".to_string(), Value::String("factory".to_string()));
                }
                if let Some(ref c) = caliber { map.insert("caliber".to_string(), Value::String(c.clone())); }
                if let Some(ref b) = brand {
                    map.insert("brand".to_string(), Value::String(b.clone()));
                    map.insert("manufacturer".to_string(), Value::String(b.clone()));
                }
                if let Some(ref bt) = bullet_type {
                    map.insert("bulletType".to_string(), Value::String(bt.clone()));
                    map.insert("bullet_type".to_string(), Value::String(bt.clone()));
                    map.insert("projectile".to_string(), Value::String(bt.clone()));
                }
                if let Some(rc) = round_count {
                    map.insert("count".to_string(), Value::Number(rc.into()));
                    map.insert("roundCount".to_string(), Value::Number(rc.into()));
                    map.insert("round_count".to_string(), Value::Number(rc.into()));
                    map.insert("quantity".to_string(), Value::Number(rc.into()));
                }

                let data_str = serde_json::to_string(&Value::Object(map)).unwrap_or_default();
                let _ = tx.execute(
                    "INSERT INTO ammo (id, caliber, brand, bullet_type, data) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![id, caliber, brand, bullet_type, data_str],
                );
                imported += 1;
            }
        }
        CsvEntity::Components => {
            let mut cur_max_id: i64 = tx
                .query_row("SELECT COALESCE(MAX(id), 0) FROM components", [], |r| r.get(0))
                .unwrap_or(0);

            for row in rows {
                let mut map = serde_json::Map::new();
                for (idx, header) in headers.iter().enumerate() {
                    let val = row.get(idx).map(|s| s.as_str()).unwrap_or("");
                    map.insert(header.clone(), Value::String(val.to_string()));
                }

                let ctype = find_val_by_synonyms(&map, &["type", "component type", "comp type", "category"]);
                let caliber = find_val_by_synonyms(&map, &["caliber", "cal", "size"]);

                cur_max_id += 1;
                let id = cur_max_id;
                map.insert("id".to_string(), Value::Number(id.into()));

                let data_str = serde_json::to_string(&Value::Object(map)).unwrap_or_default();
                let _ = tx.execute(
                    "INSERT INTO components (id, type, caliber, data) VALUES (?1, ?2, ?3, ?4)",
                    params![id, ctype, caliber, data_str],
                );
                imported += 1;
            }
        }
        CsvEntity::Accessories => {
            let mut cur_max_id: i64 = tx
                .query_row("SELECT COALESCE(MAX(id), 0) FROM accessories", [], |r| r.get(0))
                .unwrap_or(0);

            for row in rows {
                let mut map = serde_json::Map::new();
                for (idx, header) in headers.iter().enumerate() {
                    let val = row.get(idx).map(|s| s.as_str()).unwrap_or("");
                    map.insert(header.clone(), Value::String(val.to_string()));
                }

                let name = find_val_by_synonyms(&map, &["name", "item name", "title", "description", "accessory name", "model"]);
                let category = find_val_by_synonyms(&map, &["category", "type", "cat", "kind", "accessory type", "equipment type"]);

                if name.is_none() {
                    continue;
                }

                cur_max_id += 1;
                let id = cur_max_id;
                map.insert("id".to_string(), Value::Number(id.into()));

                let data_str = serde_json::to_string(&Value::Object(map)).unwrap_or_default();
                let _ = tx.execute(
                    "INSERT INTO accessories (id, name, category, data) VALUES (?1, ?2, ?3, ?4)",
                    params![id, name, category, data_str],
                );
                imported += 1;
            }
        }
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(imported)
}

/// Seeds the unlocked in-memory vault database from decrypted JSON or third-party JSON exports.
pub fn import_json(conn: &mut Connection, root_json: &Value) -> Result<(), String> {
    import_json_with_mode(conn, root_json, true)
}

/// Imports a JSON vault or export document; when `preserve_ids` is `false`, allocates fresh IDs
/// above existing rows and remaps mounted accessory and storage-location references to avoid overwriting active records.
pub fn import_json_with_mode(
    conn: &mut Connection,
    root_json: &Value,
    preserve_ids: bool,
) -> Result<(), String> {
    // Handle raw JSON arrays directly
    if let Some(arr) = root_json.as_array() {
        if let Some(first) = arr.first() {
            if first.get("make").is_some() || first.get("model").is_some() || first.get("serial_number").is_some() || first.get("manufacturer").is_some() {
                let wrapped = serde_json::json!({ "firearms": arr });
                return import_json_with_mode(conn, &wrapped, preserve_ids);
            } else if first.get("bulletType").is_some() || first.get("bullet_type").is_some() || (first.get("caliber").is_some() && (first.get("roundCount").is_some() || first.get("quantity").is_some())) {
                let wrapped = serde_json::json!({ "ammo": arr });
                return import_json_with_mode(conn, &wrapped, preserve_ids);
            } else if (first.get("category").is_some() || first.get("type").is_some()) && first.get("name").is_some() {
                let wrapped = serde_json::json!({ "accessories": arr });
                return import_json_with_mode(conn, &wrapped, preserve_ids);
            } else if first.get("type").is_some() && (first.get("count").is_some() || first.get("quantity").is_some()) {
                let wrapped = serde_json::json!({ "components": arr });
                return import_json_with_mode(conn, &wrapped, preserve_ids);
            }
        }
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let mut firearm_id_map: HashMap<i64, i64> = HashMap::new();
    let mut ammo_id_map: HashMap<i64, i64> = HashMap::new();
    let mut acc_id_map: HashMap<i64, i64> = HashMap::new();
    let mut comp_id_map: HashMap<i64, i64> = HashMap::new();

    // 1. Firearms (Core)
    let firearm_keys = &["firearms", "guns", "weapons", "gun_inventory", "inventory", "armory", "arms"];
    if let Some(list) = get_json_array(root_json, firearm_keys) {
        let mut cur_max_id: i64 = tx
            .query_row("SELECT COALESCE(MAX(id), 0) FROM firearms", [], |r| r.get(0))
            .unwrap_or(0);

        for item in list {
            let orig_id = item.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
            let id = if preserve_ids && orig_id > 0 {
                cur_max_id = cur_max_id.max(orig_id);
                orig_id
            } else {
                cur_max_id += 1;
                if orig_id > 0 {
                    firearm_id_map.insert(orig_id, cur_max_id);
                }
                cur_max_id
            };

            let make = item.get("make")
                .or_else(|| item.get("manufacturer"))
                .or_else(|| item.get("mfg"))
                .or_else(|| item.get("brand"))
                .and_then(|v| v.as_str());

            let model = item.get("model")
                .or_else(|| item.get("model_name"))
                .or_else(|| item.get("name"))
                .and_then(|v| v.as_str());

            let serial = item.get("serial_number")
                .or_else(|| item.get("serial"))
                .or_else(|| item.get("serialNumber"))
                .or_else(|| item.get("sn"))
                .and_then(|v| v.as_str());

            let caliber = item.get("caliber")
                .or_else(|| item.get("cal"))
                .or_else(|| item.get("gauge"))
                .and_then(|v| v.as_str());

            let mut item_clone = item.clone();
            if let Some(obj) = item_clone.as_object_mut() {
                obj.insert("id".to_string(), Value::Number(id.into()));
                if let Some(m) = make { if !obj.contains_key("make") { obj.insert("make".to_string(), Value::String(m.to_string())); } }
                if let Some(m) = model { if !obj.contains_key("model") { obj.insert("model".to_string(), Value::String(m.to_string())); } }
                if let Some(s) = serial { if !obj.contains_key("serial_number") { obj.insert("serial_number".to_string(), Value::String(s.to_string())); } }
                if let Some(c) = caliber { if !obj.contains_key("caliber") { obj.insert("caliber".to_string(), Value::String(c.to_string())); } }
            }

            let data = serde_json::to_string(&item_clone).unwrap_or_default();

            tx.execute(
                "INSERT OR REPLACE INTO firearms (id, make, model, serial_number, caliber, data)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, make, model, serial, caliber, data],
            ).map_err(|e| e.to_string())?;
        }
    }

    // 2. Ammo (Core)
    let ammo_keys = &["ammo", "ammunition", "cartridges", "ammo_inventory"];
    if let Some(list) = get_json_array(root_json, ammo_keys) {
        let mut cur_max_id: i64 = tx
            .query_row("SELECT COALESCE(MAX(id), 0) FROM ammo", [], |r| r.get(0))
            .unwrap_or(0);

        for item in list {
            let orig_id = item.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
            let id = if preserve_ids && orig_id > 0 {
                cur_max_id = cur_max_id.max(orig_id);
                orig_id
            } else {
                cur_max_id += 1;
                if orig_id > 0 {
                    ammo_id_map.insert(orig_id, cur_max_id);
                }
                cur_max_id
            };

            let caliber = item.get("caliber").or_else(|| item.get("cal")).and_then(|v| v.as_str());
            let brand = item.get("brand").or_else(|| item.get("manufacturer")).and_then(|v| v.as_str());
            let b_type = item.get("bulletType").or_else(|| item.get("bullet_type")).and_then(|v| v.as_str());

            let mut item_clone = item.clone();
            if let Some(obj) = item_clone.as_object_mut() {
                obj.insert("id".to_string(), Value::Number(id.into()));
            }
            let data = serde_json::to_string(&item_clone).unwrap_or_default();

            tx.execute(
                "INSERT OR REPLACE INTO ammo (id, caliber, brand, bullet_type, data)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, caliber, brand, b_type, data],
            ).map_err(|e| e.to_string())?;
        }
    }

    // 3. Accessories (Core, with mountedOnFirearmId -> mounts migration)
    let acc_keys = &["accessories", "gear", "attachments", "optics"];
    if let Some(list) = get_json_array(root_json, acc_keys) {
        let mut cur_max_id: i64 = tx
            .query_row("SELECT COALESCE(MAX(id), 0) FROM accessories", [], |r| r.get(0))
            .unwrap_or(0);

        for item in list {
            let orig_id = item.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
            let id = if preserve_ids && orig_id > 0 {
                cur_max_id = cur_max_id.max(orig_id);
                orig_id
            } else {
                cur_max_id += 1;
                if orig_id > 0 {
                    acc_id_map.insert(orig_id, cur_max_id);
                }
                cur_max_id
            };

            let mut acc = item.clone();
            if let Some(obj) = acc.as_object_mut() {
                obj.insert("id".to_string(), Value::Number(id.into()));
                if let Some(fid) = obj.get("mountedOnFirearmId").and_then(|v| v.as_i64()) {
                    if !obj.contains_key("mounts") {
                        let mapped_fid = if preserve_ids {
                            fid
                        } else {
                            *firearm_id_map.get(&fid).unwrap_or(&fid)
                        };
                        let qty = obj.get("quantity").and_then(|v| v.as_i64()).unwrap_or(1);
                        obj.insert("mounts".to_string(), serde_json::json!([{ "firearmId": mapped_fid, "quantity": qty }]));
                    }
                    obj.remove("mountedOnFirearmId");
                }
                if !preserve_ids {
                    remap_accessory_mounts(obj, &firearm_id_map);
                }
            }
            let name = acc.get("name").or_else(|| acc.get("item_name")).and_then(|v| v.as_str());
            let cat = acc.get("category").or_else(|| acc.get("type")).and_then(|v| v.as_str());
            let data = serde_json::to_string(&acc).unwrap_or_default();

            tx.execute(
                "INSERT OR REPLACE INTO accessories (id, name, category, data)
                 VALUES (?1, ?2, ?3, ?4)",
                params![id, name, cat, data],
            ).map_err(|e| e.to_string())?;
        }
    }

    // 4. Reloading Components (Core, before storage_locations so componentIds can remap)
    let comp_keys = &["components", "reloading", "reloading_components", "reloading_supplies"];
    if let Some(list) = get_json_array(root_json, comp_keys) {
        let mut cur_max_id: i64 = tx
            .query_row("SELECT COALESCE(MAX(id), 0) FROM components", [], |r| r.get(0))
            .unwrap_or(0);

        for item in list {
            let orig_id = item.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
            let id = if preserve_ids && orig_id > 0 {
                cur_max_id = cur_max_id.max(orig_id);
                orig_id
            } else {
                cur_max_id += 1;
                if orig_id > 0 {
                    comp_id_map.insert(orig_id, cur_max_id);
                }
                cur_max_id
            };

            let mut comp_clone = item.clone();
            if let Some(obj) = comp_clone.as_object_mut() {
                obj.insert("id".to_string(), Value::Number(id.into()));
            }
            let c_type = comp_clone.get("type").and_then(|v| v.as_str());
            let caliber = comp_clone.get("caliber").and_then(|v| v.as_str());
            let data = serde_json::to_string(&comp_clone).unwrap_or_default();

            tx.execute(
                "INSERT OR REPLACE INTO components (id, type, caliber, data) VALUES (?1, ?2, ?3, ?4)",
                params![id, c_type, caliber, data],
            ).map_err(|e| e.to_string())?;
        }
    }

    // 5. Storage Locations (Core)
    let loc_keys = &["storage_locations", "locations", "safes", "storage"];
    if let Some(list) = get_json_array(root_json, loc_keys) {
        let mut cur_max_loc_id: i64 = tx
            .query_row("SELECT COALESCE(MAX(CAST(id AS INTEGER)), 0) FROM storage_locations", [], |r| r.get(0))
            .unwrap_or(0);
        for (idx, item) in list.iter().enumerate() {
            let id_str = if preserve_ids {
                get_id_str(item, idx + 1)
            } else {
                cur_max_loc_id += 1;
                cur_max_loc_id.to_string()
            };
            let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("Storage Space");
            let mut loc_clone = item.clone();
            if let Some(obj) = loc_clone.as_object_mut() {
                if let Ok(num) = id_str.parse::<i64>() {
                    obj.insert("id".to_string(), Value::Number(serde_json::Number::from(num)));
                } else {
                    obj.insert("id".to_string(), Value::String(id_str.clone()));
                }
                if !preserve_ids {
                    remap_id_array(obj, "firearmIds", &firearm_id_map);
                    remap_id_array(obj, "ammoIds", &ammo_id_map);
                    remap_id_array(obj, "accessoryIds", &acc_id_map);
                    remap_id_array(obj, "componentIds", &comp_id_map);
                }
            }
            let data = serde_json::to_string(&loc_clone).unwrap_or_default();

            tx.execute(
                "INSERT OR REPLACE INTO storage_locations (id, name, data) VALUES (?1, ?2, ?3)",
                params![id_str, name, data],
            ).map_err(|e| e.to_string())?;
        }
    }

    // 5. Custom SKUs (Core)
    let sku_keys = &["skus", "barcodes", "custom_skus"];
    for k in sku_keys {
        if let Some(skus_map) = root_json.get(*k).and_then(|v| v.as_object()) {
            for (id, val) in skus_map {
                let data = serde_json::to_string(val).unwrap_or_default();
                let _ = tx.execute(
                    "INSERT OR REPLACE INTO skus (id, data) VALUES (?1, ?2)",
                    params![id, data],
                );
            }
        }
    }

    // 6. Activity Log (Core)
    let act_keys = &["activity_log", "activity", "logs", "history"];
    if let Some(list) = get_json_array(root_json, act_keys) {
        for item in list {
            let timestamp = item.get("timestamp").and_then(|v| v.as_str()).unwrap_or("");
            let action = item.get("action").and_then(|v| v.as_str()).unwrap_or("LOG");
            let data = serde_json::to_string(item).unwrap_or_default();
            let _ = tx.execute(
                "INSERT INTO activity_log (timestamp, action, data) VALUES (?1, ?2, ?3)",
                params![timestamp, action, data],
            );
        }
    }

    // 7. KV Meta & Custom Schedule Presets
    let kv_keys = &["kv_meta", "meta", "metadata"];
    for k in kv_keys {
        if let Some(meta_map) = root_json.get(*k).and_then(|v| v.as_object()) {
            for (key, val) in meta_map {
                let val_str = if let Some(s) = val.as_str() {
                    s.to_string()
                } else {
                    val.to_string()
                };
                let _ = tx.execute(
                    "INSERT OR REPLACE INTO kv_meta (key, value) VALUES (?1, ?2)",
                    params![key, val_str],
                );
            }
        }
    }

    if let Some(presets) = root_json.get("custom_schedule_presets") {
        let data = serde_json::to_string(presets).unwrap_or_default();
        let _ = tx.execute(
            "INSERT OR REPLACE INTO kv_meta (key, value) VALUES ('custom_schedule_presets', ?1)",
            params![data],
        );
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{Database, InventoryStore};

    #[test]
    fn test_csv_mid_field_quote_and_json_merge_remapping() {
        let mut conn = Connection::open_in_memory().unwrap();
        Database::init(&conn).unwrap();

        // Mid-field quote in barrel spec should parse cleanly as a single field
        let csv = "Make,Model,Serial,Caliber\nGlock,19 4\" Barrel,SN-QUOTE-1,9mm Luger";
        let imported = Database::import_csv_content(&mut conn, csv).unwrap();
        assert_eq!(imported, 1);

        let firearms = InventoryStore::get_firearms(&conn).unwrap();
        assert_eq!(firearms.len(), 1);
        assert_eq!(firearms[0]["model"], "19 4\" Barrel");

        // Pre-seed storage location id=1 and ammo id=1 before merging JSON with colliding IDs
        InventoryStore::insert_ammo(
            &conn,
            serde_json::json!({ "id": 1, "caliber": "9mm Luger", "manufacturer": "Federal", "count": 100 }),
        )
        .unwrap();
        InventoryStore::save_storage_location(
            &conn,
            serde_json::json!({ "id": 1, "name": "Existing Safe", "firearmIds": [1], "ammoIds": [1] }),
        )
        .unwrap();

        let incoming_json = serde_json::json!({
            "firearms": [
                { "id": 1, "make": "Sig Sauer", "model": "P226", "serial_number": "SIG-999", "caliber": "9mm Luger" }
            ],
            "ammo": [
                { "id": 1, "caliber": ".308 Win", "manufacturer": "Hornady", "count": 40 }
            ],
            "accessories": [
                { "id": 1, "type": "Optic", "manufacturer": "Trijicon", "model": "RMR", "mounts": [{ "firearmId": 1, "quantity": 1 }] }
            ],
            "storage_locations": [
                { "id": 1, "name": "Imported Safe", "firearmIds": [1], "ammoIds": [1], "accessoryIds": [1] }
            ]
        });

        Database::import_json_merge(&mut conn, &incoming_json).unwrap();

        let all_firearms = InventoryStore::get_firearms(&conn).unwrap();
        assert_eq!(all_firearms.len(), 2);
        let sig = all_firearms.iter().find(|f| f["serial_number"] == "SIG-999").unwrap();
        let new_sig_id = sig["id"].as_i64().unwrap();
        assert_ne!(new_sig_id, 1);

        let all_ammo = InventoryStore::get_ammo(&conn).unwrap();
        assert_eq!(all_ammo.len(), 2);
        let win308 = all_ammo.iter().find(|a| a["caliber"] == ".308 Win").unwrap();
        let new_ammo_id = win308["id"].as_i64().unwrap();
        assert_ne!(new_ammo_id, 1);

        let all_acc = InventoryStore::get_accessories(&conn).unwrap();
        assert_eq!(all_acc.len(), 1);
        let new_acc_id = all_acc[0]["id"].as_i64().unwrap();
        assert_eq!(all_acc[0]["mounts"][0]["firearmId"].as_i64().unwrap(), new_sig_id);

        let all_locs = InventoryStore::get_storage_locations(&conn).unwrap();
        assert_eq!(all_locs.len(), 2);
        let imported_safe = all_locs.iter().find(|l| l["name"] == "Imported Safe").unwrap();
        assert_eq!(imported_safe["firearmIds"][0].as_i64().unwrap(), new_sig_id);
        assert_eq!(imported_safe["ammoIds"][0].as_i64().unwrap(), new_ammo_id);
        assert_eq!(imported_safe["accessoryIds"][0].as_i64().unwrap(), new_acc_id);
    }
}
