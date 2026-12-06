
use std::collections::HashMap;
use serde::{Serialize, Deserialize};
use uuid::Uuid;

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct KeyValueRecord {
    pub table: String,
    pub key: String,
    pub value: Option<String>,
    pub duration_secs: Option<u64>,
    pub expiration_secs: Option<u64>,
    pub version: Uuid,
    pub table_version: Uuid,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TableRecord {
    pub table_name: String,
    pub table_version: Uuid,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ValueRecord {
    pub duration_secs: u64,
    pub expiration_secs: u64,
    pub version: Uuid,
    pub value: String,
}

const DEFAULT_TTL_SECS: u64 = 300; // 5 minutes

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct KeyValue {

    storage: HashMap<String, ValueRecord>,

    table_name: String, // represents the table name

    // represents the whole store today; will map 1:1 to a table once multi-table support lands
    table_version: Uuid,
}

impl KeyValue {
    pub fn new(table_name: String) -> Self {
        KeyValue {
            storage: HashMap::new(),
            table_name,
            table_version: Uuid::new_v4(),
        }
    }

    fn is_expired(record: &ValueRecord, now: u64) -> bool {
        now >= record.expiration_secs
    }

    fn is_forever(duration_secs: u64) -> bool {
        duration_secs == 0 || duration_secs == u64::MAX
    }

    fn live(&self, key: &str, now: u64) -> Option<&ValueRecord> {
        self.storage.get(key).filter(|r| !Self::is_expired(r, now))
    }

    pub fn clean(&mut self, current_time_secs: u64) {
        self.storage.retain(|_, r| !Self::is_expired(r, current_time_secs));
    }

    fn verify_empty(&self, version: Uuid) -> Result<(), String> {
        if version != Uuid::nil() {
            Err(format!("{}", Uuid::nil()))
        } else {
            Ok(())
        }
    }

    fn verify_version(&self, key: &str, version: Uuid, current_time_secs: u64) -> Result<(), String> {
        match self.live(key, current_time_secs) {
            Some(record) if record.version != version => Err(format!("{}", record.version)),
            Some(_) => Ok(()),
            None => self.verify_empty(version),
        }
    }

    pub fn set(&mut self, key: String, value_record: &KeyValueRecord, current_time_secs: u64) -> Result<KeyValueRecord, String> {
        let new_key_version = Uuid::new_v4();
        let new_table_version = Uuid::new_v4();
        if let Err(reason) = self.verify_version(&key, value_record.version, current_time_secs) {
            let record = self.live(&key, current_time_secs);
            let value = match record {
                Some(r) => r.value.clone(),
                None => String::new(),
            };
            return Err(format!("version mismatch for table '{}', key '{}', value '{}': expected {}, got {}", self.table_name, key, value, reason, value_record.version));
        }

        // Compute everything the response needs BEFORE key/record get moved into storage.
        let prior_record = self.live(&key, current_time_secs);
        let value = match (&value_record.value, prior_record) {
            (Some(v), _) if !v.is_empty() => v.clone(),
            (_, Some(p)) => p.value.clone(),
            _ => return Err(format!("new key '{}' requires a value on initialization", key)),
        };
        let setting_new_value = prior_record.is_none();
        let changing_existing_value = matches!((&value_record.value, prior_record), (Some(v), Some(p)) if !v.is_empty() && v != &p.value);

        let duration_secs = match (value_record.duration_secs, prior_record) {
            (Some(d), _) => d,
            (None, Some(p)) => p.duration_secs,
            (None, None) => DEFAULT_TTL_SECS,
        };
        let changing_duration_behavior = match (value_record.duration_secs, prior_record) {
            (_, None) => true,
            (Some(d), Some(p)) if Self::is_forever(d) != Self::is_forever(p.duration_secs) => true,
            _ => false,
        };
        let expiration_secs = if Self::is_forever(duration_secs) {u64::MAX} else { 
            current_time_secs.saturating_add(duration_secs)
        };
        let upserting_value = setting_new_value || changing_existing_value || changing_duration_behavior;
        let new_version = match (prior_record, upserting_value) {
            (Some(p), false) => p.version,
            _ => new_key_version,
        };
        let key_for_response = key.clone();

        let record = ValueRecord {
            duration_secs,
            expiration_secs,
            version: new_version,
            value: value.clone(),
        };
        self.storage.insert(key, record);
        if upserting_value {
            self.table_version = new_table_version;
        }
        let external_record = KeyValueRecord {
            table: self.table_name.clone(),
            key: key_for_response,
            value: Some(value),
            duration_secs: Some(duration_secs),
            expiration_secs: Some(expiration_secs),
            version: new_version,
            table_version: self.table_version,
        };
        Ok(external_record)
    }

    pub fn get(&self, key: &str, current_time_secs: u64) -> Result<KeyValueRecord, String> {
        let record = self.live(key, current_time_secs)
            .ok_or_else(|| format!("key '{}' not found", key))?;
        Ok(KeyValueRecord {
            table: self.table_name.clone(),
            key: key.to_string(),
            value: Some(record.value.clone()),
            duration_secs: Some(record.duration_secs),
            expiration_secs: Some(record.expiration_secs),
            version: record.version,
            table_version: self.table_version,
        })
    }

    pub fn delete(&mut self, key: &str, value_record: &KeyValueRecord, current_time_secs: u64) -> Result<KeyValueRecord, String> {
        let new_table_version = Uuid::new_v4();
        if self.live(key, current_time_secs).is_none() {
            return Err(format!("key '{}' not found", key));
        }
        if let Err(reason) = self.verify_version(key, value_record.version, current_time_secs) {
            return Err(format!("version mismatch for key '{}': expected {}, got {}", key, reason, value_record.version));
        }
        self.storage.remove(key);
        self.table_version = new_table_version;
        let external_record = KeyValueRecord {
            table: self.table_name.clone(),
            key: key.to_string(),
            value: None,
            duration_secs: None,
            expiration_secs: None,
            version: Uuid::nil(),
            table_version: self.table_version,
        };
        Ok(external_record)
    }

    pub fn clear(&mut self, value_record: &KeyValueRecord) -> Result<KeyValueRecord, String> {
        let new_table_version = Uuid::new_v4();
        if value_record.table_version != self.table_version {
            return Err(format!("table_version mismatch: expected {}, got {}", self.table_version, value_record.table_version));
        }
        self.storage.clear();
        self.table_version = new_table_version;
        let external_record = KeyValueRecord {
            table: self.table_name.clone(),
            key: "".to_string(),
            value: None,
            duration_secs: None,
            expiration_secs: None,
            version: Uuid::nil(),
            table_version: self.table_version,
        };
        Ok(external_record)
    }

    pub fn get_table_version(&self) -> Result<KeyValueRecord, String> {
        let external_record = KeyValueRecord {
            table: self.table_name.clone(),
            key: "".to_string(),
            value: None,
            duration_secs: None,
            expiration_secs: None,
            version: Uuid::nil(),
            table_version: self.table_version,
        };
        Ok(external_record)
    }

    pub fn keys(&self) -> Vec<String> {
        self.storage.iter()
            .map(|(k, _)| k.clone())
            .collect()
    }
}

pub fn persist_to_file(store: &HashMap<String, KeyValue>, path: &str) -> Result<(), String> {
    let serialized = serde_json::to_string(store).map_err(|e| format!("failed to serialize KeyValue: {}", e))?;
    std::fs::write(path, serialized).map_err(|e| format!("failed to write KeyValue to file {}: {}", path, e))?;
    Ok(())
}

pub fn load_from_file(path: &str) -> Result<HashMap<String, KeyValue>, String> {
    let data = std::fs::read_to_string(path).map_err(|e| format!("failed to read KeyValue from file {}: {}", path, e))?;
    let store: HashMap<String, KeyValue> = serde_json::from_str(&data).map_err(|e| format!("failed to deserialize KeyValue from file {}: {}", path, e))?;
    Ok(store)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(value: Option<String>, duration: Option<u64>, version: Option<Uuid>) -> KeyValueRecord {
        KeyValueRecord { value: value, duration_secs: duration, version: version.unwrap_or_else(Uuid::nil), ..Default::default() }
    }

    #[test]
    fn expired_key_is_absent_before_sweeper_runs() {
        let mut kv = KeyValue::new("table".into());
        kv.set("k".into(), &rec(Some("v".into()), Some(2), None), 1_000).unwrap();
        assert!(kv.get("k", 1_001).is_ok());
        assert!(kv.get("k", 1_002).is_err()); // expires exactly at 1002
        // recreate with a nil version without any clean() call
        assert!(kv.set("k".into(), &rec(Some("v2".into()), Some(2), None), 1_002).is_ok());
    }

    #[test]
    fn zero_duration_never_expires() {
        let mut kv = KeyValue::new("table".into());
        kv.set("k".into(), &rec(Some("v".into()), Some(0), None), 1_000).unwrap();
        assert!(kv.get("k", u64::MAX - 1).is_ok());
    }

    #[test]
    fn omitted_duration_nonexistent_uses_default_ttl() {
        let mut kv = KeyValue::new("table".into());
        let r = kv.set("k".into(), &rec(Some("v".into()), None, None), 1_000).unwrap();
        assert_eq!(r.duration_secs, Some(DEFAULT_TTL_SECS));
        assert!(kv.get("k", 1_000 + DEFAULT_TTL_SECS - 1).is_ok());
        assert!(kv.get("k", 1_000 + DEFAULT_TTL_SECS).is_err());
    }

    #[test]
    fn omitted_duration_existent_uses_prior_ttl() {
        let mut kv = KeyValue::new("table".into());
        let r0 = kv.set("k".into(), &rec(Some("v".into()), Some(100), None), 1_000).unwrap();
        let r = kv.set("k".into(), &rec(Some("v2".into()), None, Some(r0.version)), 1_005).unwrap();
        assert_eq!(r.duration_secs, Some(100));
        assert!(kv.get("k", 1_005 + 100 - 1).is_ok());
        assert!(kv.get("k", 1_005 + 100).is_err());
    }

    #[test]
    fn huge_duration_saturates_instead_of_overflowing() {
        let mut kv = KeyValue::new("table".into());
        let r = kv.set("k".into(), &rec(Some("v".into()), Some(u64::MAX), None), 1_000).unwrap();
        assert_eq!(r.expiration_secs, Some(u64::MAX));
    }

    #[test]
    fn omitted_value_on_create_is_error() {
        let mut kv = KeyValue::new("table".into());
        let r0 = kv.set("k".into(), &rec(None, Some(100), None), 1_000);
        assert!(r0.is_err());
    }

    #[test]
    fn empty_value_on_create_is_error() {
        let mut kv = KeyValue::new("table".into());
        let r = kv.set("k".into(), &rec(Some(String::new()), Some(100), None), 1_000);
        assert!(r.is_err());
    }

    #[test]
    fn omitted_value_on_update_preserves_value() {
        let mut kv = KeyValue::new("table".into());
        let r0 = kv.set("k".into(), &rec(Some("v".into()), Some(100), None), 1_000).unwrap();
        let r = kv.set("k".into(), &rec(None, Some(200), Some(r0.version)), 1_005).unwrap();
        assert_eq!(r.duration_secs, Some(200));
        assert_eq!(r.value, Some("v".into()));
        assert!(kv.get("k", 1_005 + 200 - 1).is_ok());
        assert!(kv.get("k", 1_005 + 200).is_err());
    }

    #[test]
    fn empty_value_on_update_preserves_value() {
        let mut kv = KeyValue::new("table".into());
        let r0 = kv.set("k".into(), &rec(Some("v".into()), Some(100), None), 1_000).unwrap();
        let r = kv.set("k".into(), &rec(Some(String::new()), Some(200), Some(r0.version)), 1_005).unwrap();
        assert_eq!(r.duration_secs, Some(200));
        assert_eq!(r.value, Some("v".into()));
        assert!(kv.get("k", 1_005 + 200 - 1).is_ok());
        assert!(kv.get("k", 1_005 + 200).is_err());
    }

    #[test]
    fn omitted_value_and_duration_on_update_renews() {
        let mut kv = KeyValue::new("table".into());
        let r0 = kv.set("k".into(), &rec(Some("v".into()), Some(100), None), 1_000).unwrap();
        let r = kv.set("k".into(), &rec(None, None, Some(r0.version)), 1_005).unwrap();
        assert_eq!(r.duration_secs, Some(100));
        assert_eq!(r.value, Some("v".into()));
        assert!(kv.get("k", 1_005 + 100 - 1).is_ok());
        assert!(kv.get("k", 1_005 + 100).is_err());
    }

    #[test]
    fn keep_warm_requires_current_version_and_preserves_it() {
        let mut kv = KeyValue::new("table".into());
        let r0 = kv.set("k".into(), &rec(Some("v".into()), Some(100), None), 1_000).unwrap();
        assert!(kv.set("k".into(), &rec(None, None, None), 1_005).is_err());               // missing version
        assert!(kv.set("k".into(), &rec(None, None, Some(Uuid::new_v4())), 1_005).is_err()); // wrong version
        let r1 = kv.set("k".into(), &rec(None, None, Some(r0.version)), 1_005).unwrap();
        assert_eq!(r0.version, r1.version);
        assert_eq!(r1.duration_secs, Some(100));
        assert_eq!(r1.value, Some("v".into()));
        assert!(kv.get("k", 1_005 + 100 - 1).is_ok());
        assert!(kv.get("k", 1_005 + 100).is_err());
        let r2 = kv.set("k".into(), &rec(Some("v".into()), None, Some(r1.version)), 1_030).unwrap();
        assert_eq!(r0.version, r2.version);
        assert_eq!(r2.duration_secs, Some(100));
        assert_eq!(r2.value, Some("v".into()));
        assert!(kv.get("k", 1_030 + 100 - 1).is_ok());
        assert!(kv.get("k", 1_030 + 100).is_err());

        let r3 = kv.set("k".into(), &rec(Some("v2".into()), Some(200), Some(r1.version)), 1_070).unwrap();
        assert_eq!(r3.duration_secs, Some(200));
        assert_eq!(r3.value, Some("v2".into()));
        assert_ne!(r1.version, r3.version);
        assert!(kv.get("k", 1_070 + 200 - 1).is_ok());
        assert!(kv.get("k", 1_070 + 200).is_err());
    }

    #[test]
    fn changing_duration_behavior_gives_new_version() {
        let mut kv = KeyValue::new("table".into());
        let r0 = kv.set("k".into(), &rec(Some("v".into()), Some(100), None), 1_000).unwrap();
        assert!(kv.set("k".into(), &rec(None, None, None), 1_005).is_err());               // missing version
        assert!(kv.set("k".into(), &rec(None, None, Some(Uuid::new_v4())), 1_005).is_err()); // wrong version
        let r1 = kv.set("k".into(), &rec(None, Some(0), Some(r0.version)), 1_005).unwrap();
        assert_ne!(r0.version, r1.version);
        assert_eq!(r1.duration_secs, Some(0));
        assert_eq!(r1.value, Some("v".into()));
        assert!(kv.get("k", 1_005 + 100).is_ok());
        assert!(kv.get("k", u64::MAX - 1).is_ok());
        let r2 = kv.set("k".into(), &rec(None, Some(150), Some(r1.version)), 1_030).unwrap();
        assert_ne!(r1.version, r2.version);
        assert_eq!(r2.duration_secs, Some(150));
        assert_eq!(r2.value, Some("v".into()));
        assert!(kv.get("k", 1_030 + 150 - 1).is_ok());
        assert!(kv.get("k", 1_030 + 150).is_err());
    }

    #[test]
    fn omitted_duration_keeps_never_expires() {
        let mut kv = KeyValue::new("table".into());
        let r0 = kv.set("k".into(), &rec(Some("v".into()), Some(0), None), 1_000).unwrap();
        let r1 = kv.set("k".into(), &rec(Some("v2".into()), None, Some(r0.version)), 1_005).unwrap();
        assert_eq!(r1.duration_secs, Some(0));
        assert_eq!(r1.expiration_secs, Some(u64::MAX));
    }

    #[test]
    fn omitted_fields_on_expired_key_are_treated_as_create() {
        let mut kv = KeyValue::new("table".into());
        let r0 = kv.set("k".into(), &rec(Some("v".into()), Some(10), None), 1_000).unwrap();
        assert!(kv.set("k".into(), &rec(None, None, Some(r0.version)), 1_010).is_err());
        assert!(kv.set("k".into(), &rec(None, None, None), 1_010).is_err());
        let r = kv.set("k".into(), &rec(Some("v2".into()), None, None), 1_010).unwrap();
        assert_eq!(r.duration_secs, Some(DEFAULT_TTL_SECS)); // not the old 10s
    }
}
