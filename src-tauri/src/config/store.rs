// 《铃·记忆体》配置存储与持久化（AI-7 任务 1）
//
// ⚠️ 架构债务（主人拍板）：本模块只负责 AI-7 的配置中心 ~/.铃记忆体/config.json。
// 其中 monitor_rules / toolbox_items 字段归 AI-6 所有，AI-7 不负责持久化
// （AI-6 运行时数据在 %APPDATA%/ling-memoria/）。此处仅保留字段作为未来统一入口。
//
// 变更通知：任何配置保存后 emit "config-changed" 事件，其他模块监听后重新读取。
use crate::config::{self, defaults::default_config, encryption, migration};
use crate::error::AppError;
use crate::types::AppConfig;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};
use serde_json::Value;

/// 全局配置缓存（进程内共享）
static CONFIG: Mutex<Option<AppConfig>> = Mutex::new(None);
/// 串行化读、修改、写入，避免并发设置互相覆盖。
static CONFIG_WRITE: Mutex<()> = Mutex::new(());
fn write_lock() -> std::sync::MutexGuard<'static, ()> {
    CONFIG_WRITE.lock().unwrap_or_else(|e| e.into_inner())
}
/// Tauri AppHandle（用于 emit 配置变更事件）
static APP: Mutex<Option<AppHandle>> = Mutex::new(None);

/// 初始化配置中心（lib.rs setup 时调用一次）
/// - 无配置文件 → 写默认配置
/// - 有配置文件 → 迁移后加载
/// - moon12：启动时先做旧版数据目录迁移（旧配置→新配置，配置就绪后旧记忆→新记忆）
pub fn init(app: AppHandle) {
    *APP.lock().unwrap_or_else(|e| e.into_inner()) = Some(app.clone());

    // moon12 ①：旧版配置迁移（仅当新配置不存在时复制，不覆盖用户数据）
    migration::migrate_legacy_config();

    let cfg = if !config::config_path().exists() {
        let d = default_config();
        let _ = save_config_file(&d);
        d
    } else {
        match load_from_file() {
            Ok(c) => c,
            Err(e) => {
                log::error!("[config] 配置加载失败，回退默认配置：{e}");
                default_config()
            }
        }
    };
    *CONFIG.lock().unwrap_or_else(|e| e.into_inner()) = Some(cfg);

    // moon12 ②：配置就绪后迁移旧记忆（依赖 data_path；幂等，只复制不覆盖）
    migration::migrate_legacy_memory(&app);

    // 通知前端初始配置就绪
    let _ = app.emit("config-changed", ());
}

/// 获取当前配置（克隆）
pub fn get_config() -> AppConfig {
    let mut cfg = get_runtime_config();
    cfg.migrate_model_slots();
    cfg
}

pub fn get_runtime_config() -> AppConfig {
    CONFIG.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_else(default_config)
}

/// 保存并广播（写文件 + 更新缓存 + emit 事件）
pub fn set_config(cfg: AppConfig) -> Result<(), AppError> {
    let _guard = write_lock();
    set_config_locked(cfg)
}

fn set_config_locked(cfg: AppConfig) -> Result<(), AppError> {
    save_config_file(&cfg)?;
    *CONFIG.lock().unwrap_or_else(|e| e.into_inner()) = Some(cfg.clone());
    notify_changed();
    Ok(())
}

/// 在写入锁内修改当前配置。
pub fn modify_config(f: impl FnOnce(&mut AppConfig) -> Result<(), AppError>) -> Result<(), AppError> {
    let _guard = write_lock();
    let mut cfg = get_config();
    f(&mut cfg)?;
    set_config_locked(cfg)
}

/// 增量更新配置（仅更新传入字段，null 表示清除该字段）
/// - 特殊字段 "api_key"（明文）：已解锁时加密；未解锁时沿用明文存储
pub fn update(updates: &HashMap<String, Value>) -> Result<AppConfig, AppError> {
    let _guard = write_lock();
    // 密钥与主密码状态只能通过专用命令修改。
    for field in [
        "api_key_plain", "api_key_encrypted", "cheap_api_key_plain",
        "cheap_api_key_encrypted", "has_master_password",
        "master_password_salt", "master_password_check",
    ] {
        if updates.contains_key(field) {
            return Err(AppError::ConfigSaveError("请使用专用密钥或主密码命令".into()));
        }
    }
    let mut cfg = get_runtime_config();
    if let Some(models) = updates.get("models") {
        cfg.models = merge_model_slots(&cfg, models)?;
    }

    // 处理明文 api_key（主密码可选：已解锁→加密存储；未设置主密码→明文存储）
    if let Some(v) = updates.get("api_key") {
        if cfg.has_master_password && !encryption::is_unlocked() {
            return Err(AppError::EncryptionError("请先解锁主密码再保存密钥".into()));
        }
        if v.is_null() {
            cfg.api_key_encrypted = None;
            cfg.api_key_plain = None;
        } else {
            let plain = v
                .as_str()
                .ok_or_else(|| AppError::EncryptionError("api_key 必须是字符串".into()))?;
            if plain.is_empty() {
                cfg.api_key_encrypted = None;
                cfg.api_key_plain = None;
            } else if encryption::is_unlocked() {
                // 已解锁：AES-256-GCM 加密存储（推荐）
                let key = encryption::get_key()?;
                cfg.api_key_encrypted = Some(encryption::encrypt_with_key(&key, plain)?);
                cfg.api_key_plain = None;
            } else {
                // 未设置/未解锁主密码：明文存储（前端会提示「未加密」，便于快速接入）
                cfg.api_key_encrypted = None;
                cfg.api_key_plain = Some(plain.to_string());
            }
        }
    }

    if let Some(value) = updates.get("cheap_api_key") {
        if cfg.has_master_password && !encryption::is_unlocked() {
            return Err(AppError::EncryptionError("请先解锁主密码再保存密钥".into()));
        }
        let key = if encryption::is_unlocked() {
            Some(encryption::get_key()?)
        } else {
            None
        };
        update_cheap_api_key(&mut cfg, value, key.as_ref())?;
    }

    let mut obj = serde_json::to_value(&cfg)
        .map_err(|e| AppError::ConfigSaveError(format!("配置序列化失败：{e}")))?;
    if let Value::Object(map) = &mut obj {
        for (k, v) in updates {
            if k == "api_key" || k == "cheap_api_key" || k == "models" {
                continue;
            }
            if v.is_null() {
                map.remove(k);
            } else {
                map.insert(k.clone(), v.clone());
            }
        }
    }
    // 容错：u8 整数型字段若前端误传字符串（如 "4"），转换为数字，避免反序列化失败
    if let Value::Object(map) = &mut obj {
        for k in [
            "context_length",
            "depth",
            "language_mix_rate",
            "ui_radius",
        ] {
            if let Some(v) = map.get_mut(k) {
                if let Value::String(s) = v {
                    if let Ok(n) = s.parse::<u8>() {
                        *v = Value::Number(n.into());
                    }
                }
            }
        }
    }
    let new_cfg: AppConfig = serde_json::from_value(obj)
        .map_err(|e| AppError::ConfigSaveError(format!("配置更新解析失败：{e}")))?;
    set_config_locked(new_cfg.clone())?;
    Ok(new_cfg)
}

fn merge_model_slots(cfg: &AppConfig, value: &Value) -> Result<Vec<crate::types::ModelSlot>, AppError> {
    let rows = value.as_array().ok_or_else(|| AppError::ConfigSaveError("模型列表必须是数组".into()))?;
    let mut previous = cfg.clone();
    previous.migrate_model_slots();
    let mut ids = std::collections::HashSet::new();
    let mut models = Vec::new();
    for row in rows {
        if row.get("api_key_plain").is_some() || row.get("api_key_encrypted").is_some() {
            return Err(AppError::ConfigSaveError("模型密钥必须单独保存".into()));
        }
        let mut slot: crate::types::ModelSlot = serde_json::from_value(row.clone())
            .map_err(|_| AppError::ConfigSaveError("模型槽位格式错误".into()))?;
        if slot.id.trim().is_empty() { slot.id = crate::utils::gen_id(); }
        if !ids.insert(slot.id.clone()) {
            return Err(AppError::ConfigSaveError("模型槽位 id 不能重复".into()));
        }
        if let Some(old) = previous.models.iter().find(|old| old.id == slot.id) {
            slot.api_key_plain = old.api_key_plain.clone();
            slot.api_key_encrypted = old.api_key_encrypted.clone();
        }
        models.push(slot);
    }
    Ok(models)
}

pub fn save_model_slot_key(slot_id: &str, plain: &str) -> Result<(), AppError> {
    let _guard = write_lock();
    let mut cfg = get_config();
    let has_master_password = cfg.has_master_password;
    let slot = cfg.models.iter_mut().find(|slot| slot.id == slot_id)
        .ok_or_else(|| AppError::ConfigSaveError("模型槽位不存在，请先保存模型设置".into()))?;
    store_slot_key(slot, plain, has_master_password)?;
    set_config_locked(cfg)
}

fn store_slot_key(slot: &mut crate::types::ModelSlot, plain: &str, has_master_password: bool) -> Result<(), AppError> {
    if plain.is_empty() {
        slot.api_key_plain = None;
        slot.api_key_encrypted = None;
    } else if has_master_password {
        let key = encryption::get_key()?;
        slot.api_key_encrypted = Some(encryption::encrypt_with_key(&key, plain)?);
        slot.api_key_plain = None;
    } else {
        slot.api_key_plain = Some(plain.into());
        slot.api_key_encrypted = None;
    }
    Ok(())
}

fn update_cheap_api_key(
    cfg: &mut AppConfig,
    value: &Value,
    unlocked_key: Option<&[u8; encryption::KEY_LEN]>,
) -> Result<(), AppError> {
    if value.is_null() {
        cfg.cheap_api_key_encrypted = None;
        cfg.cheap_api_key_plain = None;
    } else {
        let plain = value
            .as_str()
            .ok_or_else(|| AppError::EncryptionError("cheap_api_key 必须是字符串".into()))?;
        if plain.is_empty() {
            cfg.cheap_api_key_encrypted = None;
            cfg.cheap_api_key_plain = None;
        } else if let Some(key) = unlocked_key {
            cfg.cheap_api_key_encrypted = Some(encryption::encrypt_with_key(key, plain)?);
            cfg.cheap_api_key_plain = None;
        } else {
            cfg.cheap_api_key_encrypted = None;
            cfg.cheap_api_key_plain = Some(plain.to_string());
        }
    }
    Ok(())
}

/// 重置所有配置为默认值（保留 master_password 与 api_key_encrypted？任务书：重置全部。
/// 这里重置非加密字段，保留主密码盐 + 已加密的 api_key，避免误清密钥）
pub fn reset() -> Result<AppConfig, AppError> {
    let _guard = write_lock();
    let mut d = default_config();
    // 保留主密码与已加密 key（重置不应清掉用户凭据，避免数据无法恢复）
    let old = get_config();
    d.has_master_password = old.has_master_password;
    d.master_password_salt = old.master_password_salt;
    d.master_password_check = old.master_password_check;
    d.api_key_encrypted = old.api_key_encrypted;
    set_config_locked(d.clone())?;
    Ok(d)
}

// ==================== 主密码管理 ====================

/// 设置主密码（首次引导 / 修改）：生成盐 → 派生密钥 → 加密校验段 → 存内存 → 持久化
pub fn set_master_password(password: &str) -> Result<(), AppError> {
    let _guard = write_lock();
    if password.is_empty() {
        return Err(AppError::EncryptionError("主密码不能为空".into()));
    }
    let mut cfg = get_runtime_config();
    let previous_key = if cfg.has_master_password { Some(encryption::get_key()?) } else { None };
    let salt_b64 = encryption::generate_salt_b64();
    let salt = encryption::decode_salt(&salt_b64)?;
    let key = encryption::derive_key(password, &salt);
    // 用派生密钥加密固定校验明文，后续 unlock 时用于验证密码是否正确
    let check = encryption::encrypt_with_key(&key, "ling-check-v1")?;
    reencrypt_api_keys(&mut cfg, previous_key.as_ref(), &key)?;
    cfg.master_password_salt = Some(salt_b64);
    cfg.has_master_password = true;
    cfg.master_password_check = Some(check);
    set_config_locked(cfg)?;
    encryption::set_key(key);
    Ok(())
}

fn reencrypt_api_keys(
    cfg: &mut AppConfig,
    previous_key: Option<&[u8; encryption::KEY_LEN]>,
    key: &[u8; encryption::KEY_LEN],
) -> Result<(), AppError> {
    fn reencrypt(
        plain: &mut Option<String>, encrypted: &mut Option<String>,
        previous_key: Option<&[u8; encryption::KEY_LEN]>, key: &[u8; encryption::KEY_LEN],
    ) -> Result<(), AppError> {
        let value = if let Some(value) = encrypted.as_deref().filter(|value| !value.is_empty()) {
            Some(encryption::decrypt_with_key(previous_key.ok_or(AppError::Locked)?, value)?)
        } else { plain.as_deref().filter(|value| !value.is_empty()).map(str::to_string) };
        if let Some(value) = value {
            *encrypted = Some(encryption::encrypt_with_key(key, &value)?);
            *plain = None;
        }
        Ok(())
    }
    reencrypt(&mut cfg.api_key_plain, &mut cfg.api_key_encrypted, previous_key, key)?;
    reencrypt(&mut cfg.cheap_api_key_plain, &mut cfg.cheap_api_key_encrypted, previous_key, key)?;
    for slot in &mut cfg.models {
        reencrypt(&mut slot.api_key_plain, &mut slot.api_key_encrypted, previous_key, key)?;
    }
    Ok(())
}

/// 解锁：用主密码 + 已存盐派生密钥，先解密校验段验证密码正确性，再持有密钥
pub fn unlock(password: &str) -> Result<bool, AppError> {
    let _guard = write_lock();
    let cfg = get_config();
    let salt_b64 = cfg
        .master_password_salt
        .clone()
        .ok_or_else(|| AppError::MasterPasswordNotSet("尚未设置主密码".into()))?;
    let salt = encryption::decode_salt(&salt_b64)?;
    let key = encryption::derive_key(password, &salt);

    // 优先用校验段验证密码（set_master_password 时写入）
    if let Some(check) = &cfg.master_password_check {
        encryption::decrypt_with_key(&key, check)
            .map_err(|_| AppError::MasterPasswordWrong("主密码不正确".into()))?;
    } else if let Some(enc) = &cfg.api_key_encrypted {
        // 旧数据：无校验段，退回用 api_key 验证（兼容）
        encryption::decrypt_with_key(&key, enc)
            .map_err(|_| AppError::MasterPasswordWrong("主密码不正确".into()))?;
    } else if cfg.has_master_password {
        // 有主密码标记但既无校验段又无加密 key，说明数据损坏，拒绝接受
        return Err(AppError::MasterPasswordWrong(
            "主密码校验数据丢失，无法验证密码（配置可能已损坏）".into(),
        ));
    }
    // has_master_password 为假且无任何校验材料：首次兼容旧数据，直接接受
    encryption::set_key(key);
    Ok(true)
}

/// 当前主密码状态（是否设置过 + 是否已解锁）
pub fn master_password_status() -> crate::types::MasterPasswordStatus {
    let cfg = get_config();
    crate::types::MasterPasswordStatus {
        has_master_password: cfg.has_master_password,
        unlocked: encryption::is_unlocked(),
    }
}

// ==================== 文件读写 ====================

/// 从文件加载并迁移配置
fn load_from_file() -> Result<AppConfig, AppError> {
    let path = config::config_path();
    let s = std::fs::read_to_string(&path)
        .map_err(|e| AppError::ConfigLoadError(format!("读取 {} 失败：{e}", path.display())))?;
    let raw: Value =
        serde_json::from_str(&s).map_err(|e| AppError::ConfigLoadError(format!("JSON 解析失败：{e}")))?;
    migration::migrate(raw)
}

/// 保存配置到文件（先确保目录存在）
fn save_config_file(cfg: &AppConfig) -> Result<(), AppError> {
    config::ensure_data_dir()
        .map_err(|e| AppError::ConfigSaveError(format!("创建配置目录失败：{e}")))?;
    let s = serde_json::to_string_pretty(cfg)
        .map_err(|e| AppError::ConfigSaveError(format!("序列化失败：{e}")))?;
    // 同目录临时文件写完后替换，避免中断时留下截断的配置。
    use std::io::Write;
    let path = config::config_path();
    let temporary = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&temporary)?;
        file.write_all(s.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temporary, &path)
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&temporary);
        return Err(AppError::ConfigSaveError(format!("写入失败：{e}")));
    }
    Ok(())
}

/// 广播配置变更事件
fn notify_changed() {
    if let Some(app) = APP.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        let _ = app.emit("config-changed", ());
    }
}

#[cfg(test)]
mod concurrent_write_tests {
    use super::*;

    #[test]
    fn concurrent_updates_preserve_both_fields_and_valid_file() {
        const CHILD: &str = "MEM_CONFIG_CONCURRENT_TEST_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let dir = std::env::temp_dir().join(format!("mem-concurrent-test-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&dir).unwrap();
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "config::store::concurrent_write_tests::concurrent_updates_preserve_both_fields_and_valid_file"])
                .env(CHILD, "1").env("USERPROFILE", &dir).output().unwrap();
            std::fs::remove_dir_all(dir).unwrap();
            assert!(output.status.success(), "{} {}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
            return;
        }
        set_config(default_config()).unwrap();
        for field in ["api_key_plain", "api_key_encrypted", "cheap_api_key_plain",
            "cheap_api_key_encrypted", "has_master_password", "master_password_salt", "master_password_check"] {
            assert!(update(&HashMap::from([(field.into(), Value::Null)])).is_err());
        }
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let threads: Vec<_> = [
            ("theme", Value::String("light".into())),
            ("proxy_enabled", Value::Bool(true)),
        ].into_iter().map(|(key, value)| {
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                barrier.wait();
                for _ in 0..20 {
                    update(&HashMap::from([(key.to_string(), value.clone())])).unwrap();
                }
            })
        }).collect();
        for thread in threads { thread.join().unwrap(); }
        for cfg in [get_runtime_config(), load_from_file().unwrap()] {
            assert_eq!(cfg.theme, "light");
            assert!(cfg.proxy_enabled);
        }
    }
}

#[cfg(test)]
mod model_slot_tests {
    use super::*;
    use crate::types::ModelSlot;

    #[test]
    fn metadata_save_preserves_keys_by_id_not_by_name_and_removes_deleted_slots() {
        let mut cfg = default_config();
        cfg.models = vec![
            ModelSlot { id: "one".into(), name: "same".into(), api_key_plain: Some("one-secret".into()), enabled: true, ..ModelSlot::default() },
            ModelSlot { id: "two".into(), name: "same".into(), api_key_encrypted: Some("two-ciphertext".into()), enabled: true, ..ModelSlot::default() },
        ];
        let slots = merge_model_slots(&cfg, &serde_json::json!([
            {"id":"two", "name":"renamed", "roles":["main"], "enabled":true},
            {"id":"", "name":"same", "roles":["cheap"], "enabled":true}
        ])).unwrap();
        assert_eq!(slots.len(), 2);
        assert_eq!(slots[0].api_key_encrypted.as_deref(), Some("two-ciphertext"));
        assert_eq!(slots[0].api_key_plain, None);
        assert_eq!(slots[1].api_key_plain, None);
        assert_eq!(slots[1].api_key_encrypted, None);
        assert!(!slots[1].id.is_empty());
        assert_ne!(slots[0].id, slots[1].id);
    }

    #[test]
    fn metadata_save_generates_unique_ids_for_multiple_empty_slots() {
        let slots = merge_model_slots(&default_config(), &serde_json::json!([
            {"id":"", "name":"one"}, {"id":"", "name":"two"}
        ])).unwrap();
        assert!(!slots[0].id.is_empty());
        assert_ne!(slots[0].id, slots[1].id);
    }

    #[test]
    fn metadata_save_rejects_embedded_keys_and_duplicate_ids_without_echoing_secrets() {
        for field in ["api_key_plain", "api_key_encrypted"] {
            let value = serde_json::json!([{"id":"one", "name":"one", field:"never-echo-secret"}]);
            let error = merge_model_slots(&default_config(), &value).unwrap_err().to_string();
            assert!(!error.contains("never-echo-secret"));
        }
        assert!(merge_model_slots(&default_config(), &serde_json::json!([
            {"id":"same", "name":"one"}, {"id":"same", "name":"two"}
        ])).is_err());
    }

    #[test]
    fn metadata_save_carries_legacy_credentials_only_for_matching_migrated_ids() {
        let mut cfg = default_config();
        cfg.api_key_plain = Some("legacy-secret".into());
        let slots = merge_model_slots(&cfg, &serde_json::json!([
            {"id":"legacy-main", "name":"new-main", "roles":["main"]}
        ])).unwrap();
        assert_eq!(slots[0].api_key_plain.as_deref(), Some("legacy-secret"));
        assert!(cfg.models.is_empty());
    }

    #[test]
    fn master_password_rewraps_all_keys_with_existing_algorithm() {
        let previous_key = [1; encryption::KEY_LEN];
        let key = [2; encryption::KEY_LEN];
        let mut cfg = default_config();
        cfg.api_key_plain = Some("global-secret".into());
        cfg.cheap_api_key_encrypted = Some(encryption::encrypt_with_key(&previous_key, "cheap-secret").unwrap());
        cfg.models = vec![ModelSlot {
            id: "slot".into(), name: "slot".into(), api_key_encrypted: Some(encryption::encrypt_with_key(&previous_key, "slot-secret").unwrap()),
            ..ModelSlot::default()
        }];
        reencrypt_api_keys(&mut cfg, Some(&previous_key), &key).unwrap();
        assert_eq!(cfg.api_key_plain, None);
        assert_eq!(encryption::decrypt_with_key(&key, cfg.api_key_encrypted.as_deref().unwrap()).unwrap(), "global-secret");
        assert_eq!(encryption::decrypt_with_key(&key, cfg.cheap_api_key_encrypted.as_deref().unwrap()).unwrap(), "cheap-secret");
        assert_eq!(encryption::decrypt_with_key(&key, cfg.models[0].api_key_encrypted.as_deref().unwrap()).unwrap(), "slot-secret");
    }

    #[test]
    fn slot_keys_migration_persistence_locking_rotation_and_exports_are_isolated() {
        const CHILD_MARKER: &str = "MEM_MODEL_SLOT_TEST_CHILD";
        if std::env::var_os(CHILD_MARKER).is_none() {
            let directory = std::env::temp_dir().join(format!("mem-model-slot-test-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&directory).unwrap();
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "config::store::model_slot_tests::slot_keys_migration_persistence_locking_rotation_and_exports_are_isolated", "--nocapture"])
                .env(CHILD_MARKER, "1").env("USERPROFILE", &directory).output().unwrap();
            std::fs::remove_dir_all(&directory).unwrap();
            assert!(output.status.success(), "isolated slot test failed: {} {}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
            return;
        }
        encryption::clear_key();
        let mut cfg = default_config();
        cfg.api_key_plain = Some("global-secret".into());
        cfg.cheap_model = Some("cheap-text".into());
        cfg.cheap_api_key_plain = Some("cheap-secret".into());
        set_config(cfg).unwrap();
        let before = std::fs::read(config::config_path()).unwrap();
        let migrated = get_config();
        assert_eq!(migrated.models.len(), 2);
        assert_eq!(get_config().models[0].id, migrated.models[0].id);
        assert!(get_runtime_config().models.is_empty());
        assert_eq!(std::fs::read(config::config_path()).unwrap(), before);
        update(&HashMap::from([("theme".into(), Value::String("light".into()))])).unwrap();
        assert!(get_runtime_config().models.is_empty());
        assert!(save_model_slot_key("missing", "secret").is_err());
        let public_models = migrated.to_public().unwrap()["models"].clone();
        update(&HashMap::from([("models".into(), public_models)])).unwrap();
        save_model_slot_key("legacy-cheap", "slot-secret").unwrap();
        assert_eq!(get_runtime_config().models[1].api_key_plain.as_deref(), Some("slot-secret"));
        set_master_password("first-password").unwrap();
        assert_eq!(get_runtime_config().models[1].api_key_plain, None);
        save_model_slot_key("legacy-cheap", "encrypted-slot-secret").unwrap();
        let encrypted = get_runtime_config().models[1].api_key_encrypted.clone().unwrap();
        assert_ne!(encrypted, "encrypted-slot-secret");
        let rows = get_config().to_public().unwrap()["models"].clone();
        update(&HashMap::from([("models".into(), rows)])).unwrap();
        assert_eq!(get_runtime_config().models[1].api_key_encrypted.as_deref(), Some(encrypted.as_str()));
        encryption::clear_key();
        assert!(save_model_slot_key("legacy-cheap", "locked-write").is_err());
        assert_eq!(get_runtime_config().models[1].api_key_encrypted.as_deref(), Some(encrypted.as_str()));
        assert!(update(&HashMap::from([("api_key".into(), Value::String("locked-write".into()))])).is_err());
        assert!(set_master_password("locked-reset").is_err());
        unlock("first-password").unwrap();
        set_master_password("second-password").unwrap();
        encryption::clear_key();
        assert!(unlock("first-password").is_err());
        unlock("second-password").unwrap();
        let cfg = get_runtime_config();
        assert_eq!(crate::engine::api::slot_api_credentials(&cfg, Some(&cfg.models[1])).unwrap().1.as_deref(), Some("encrypted-slot-secret"));
        let secret_line = format!("global-secret cheap-secret encrypted-slot-secret {}", cfg.models[1].api_key_encrypted.as_deref().unwrap());
        let redacted = cfg.redact_api_secrets(&secret_line);
        for secret in ["global-secret", "cheap-secret", "encrypted-slot-secret", cfg.models[1].api_key_encrypted.as_deref().unwrap()] {
            assert!(!redacted.contains(secret));
        }
        crate::logs::init();
        log::info!("{secret_line}");
        assert!(!std::fs::read_to_string(crate::logs::app_log_path()).unwrap().contains("encrypted-slot-secret"));
        std::fs::write(crate::logs::app_log_path(), &secret_line).unwrap();
        let exported = crate::commands::config_export::export_config().unwrap();
        let exported_text = std::fs::read_to_string(exported.path.unwrap()).unwrap();
        assert!(!exported_text.contains("api_key_plain"));
        assert!(!exported_text.contains("api_key_encrypted"));
        for secret in ["global-secret", "cheap-secret", "encrypted-slot-secret", encrypted.as_str(), cfg.models[1].api_key_encrypted.as_deref().unwrap()] {
            assert!(!exported_text.contains(secret));
        }
        let diagnostic = crate::diagnostic::export::export(crate::types::ExportDiagnosticRequest {
            include_logs: true, include_config: true, include_system_info: false,
        }).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(diagnostic.file_path.unwrap()).unwrap()).unwrap();
        let mut diagnostic_text = String::new();
        std::io::Read::read_to_string(&mut archive.by_name("config.json").unwrap(), &mut diagnostic_text).unwrap();
        assert!(!diagnostic_text.contains("api_key_plain"));
        assert!(!diagnostic_text.contains("api_key_encrypted"));
        assert!(!diagnostic_text.contains("global-secret"));
        assert!(!diagnostic_text.contains("encrypted-slot-secret"));
        assert!(!diagnostic_text.contains(cfg.models[1].api_key_encrypted.as_deref().unwrap()));
        let mut diagnostic_log = String::new();
        std::io::Read::read_to_string(&mut archive.by_name("logs/app.log").unwrap(), &mut diagnostic_log).unwrap();
        assert_eq!(diagnostic_log, redacted);
        save_model_slot_key("legacy-cheap", "").unwrap();
        assert_eq!(get_runtime_config().models[1].api_key_encrypted, None);
        assert_eq!(get_runtime_config().models[1].api_key_plain, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_keys_update_persists_without_losing_other_fields() {
        const CHILD_MARKER: &str = "MEM_CONFIG_UPDATE_TEST_CHILD";
        if std::env::var_os(CHILD_MARKER).is_none() {
            // 子进程隔离全局配置与主密码状态，绝不改写用户配置或干扰并行测试。
            let directory = std::env::temp_dir().join(format!("mem-config-test-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&directory).expect("test directory");
            let output = std::process::Command::new(std::env::current_exe().expect("test executable"))
                .args(["--exact", "config::store::tests::api_keys_update_persists_without_losing_other_fields", "--nocapture"])
                .env(CHILD_MARKER, "1")
                .env("USERPROFILE", &directory)
                .output().expect("isolated config test");
            std::fs::remove_dir_all(&directory).expect("remove test directory");
            assert!(output.status.success(), "isolated config test failed: {}", String::from_utf8_lossy(&output.stderr));
            return;
        }

        encryption::clear_key();
        set_config(default_config()).expect("initial config");
        update(&HashMap::from([("api_key".into(), Value::String("sk-test".into()))])).expect("save main key");
        assert_eq!(get_config().api_key_plain.as_deref(), Some("sk-test"));
        update(&HashMap::from([("cheap_api_key".into(), Value::String("sk-cheap-test".into()))])).expect("save cheap key");
        assert_eq!(get_config().cheap_api_key_plain.as_deref(), Some("sk-cheap-test"));

        let updates = HashMap::from([
            ("api_key".into(), Value::String("sk-new-main".into())),
            ("cheap_api_key".into(), Value::String("sk-new-cheap".into())),
            ("api_model".into(), Value::String("new-model".into())),
        ]);
        update(&updates).expect("save combined update");
        for cfg in [get_config(), load_from_file().expect("persisted config")] {
            assert_eq!(cfg.api_key_plain.as_deref(), Some("sk-new-main"));
            assert_eq!(cfg.cheap_api_key_plain.as_deref(), Some("sk-new-cheap"));
            assert_eq!(cfg.api_model, "new-model");
            assert!(cfg.api_key_encrypted.is_none());
            assert!(cfg.cheap_api_key_encrypted.is_none());
            let response = serde_json::to_string(&crate::types::GetConfigResponse::from_config(&cfg).expect("public config")).expect("serialize public config");
            assert!(!response.contains("sk-new-main"));
            assert!(!response.contains("sk-new-cheap"));
        }

        let key = [42; encryption::KEY_LEN];
        encryption::set_key(key);
        update(&updates).expect("save encrypted update");
        let cfg = load_from_file().expect("encrypted config");
        assert!(cfg.api_key_plain.is_none());
        assert!(cfg.cheap_api_key_plain.is_none());
        assert_eq!(encryption::decrypt_with_key(&key, cfg.api_key_encrypted.as_deref().expect("main ciphertext")).expect("decrypt main"), "sk-new-main");
        assert_eq!(encryption::decrypt_with_key(&key, cfg.cheap_api_key_encrypted.as_deref().expect("cheap ciphertext")).expect("decrypt cheap"), "sk-new-cheap");
        encryption::clear_key();
        for value in [Value::Null, Value::String(String::new())] {
            update(&HashMap::from([("api_key".into(), value.clone()), ("cheap_api_key".into(), value)])).expect("clear keys");
            let cfg = get_config();
            assert!(cfg.api_key_plain.is_none() && cfg.api_key_encrypted.is_none());
            assert!(cfg.cheap_api_key_plain.is_none() && cfg.cheap_api_key_encrypted.is_none());
        }
    }

    #[test]
    fn cheap_key_locked_saves_plaintext_and_clears_ciphertext() {
        let mut cfg = default_config();
        cfg.api_key_plain = Some("main-secret".into());
        cfg.cheap_api_key_encrypted = Some("old-ciphertext".into());
        update_cheap_api_key(&mut cfg, &Value::String("cheap-secret".into()), None).expect("save key");
        assert_eq!(cfg.cheap_api_key_plain.as_deref(), Some("cheap-secret"));
        assert!(cfg.cheap_api_key_encrypted.is_none());
        assert_eq!(cfg.api_key_plain.as_deref(), Some("main-secret"));
    }

    #[test]
    fn cheap_key_unlocked_encrypts_and_clears_plaintext() {
        let mut cfg = default_config();
        cfg.cheap_api_key_plain = Some("old-secret".into());
        let key = [42; encryption::KEY_LEN];
        update_cheap_api_key(&mut cfg, &Value::String("cheap-secret".into()), Some(&key)).expect("save key");
        assert!(cfg.cheap_api_key_plain.is_none());
        let encrypted = cfg.cheap_api_key_encrypted.as_deref().expect("ciphertext");
        assert!(!encrypted.contains("cheap-secret"));
        assert_eq!(encryption::decrypt_with_key(&key, encrypted).expect("decrypt key"), "cheap-secret");
    }

    #[test]
    fn cheap_key_null_and_empty_clear_both_storage_fields() {
        for value in [Value::Null, Value::String(String::new())] {
            let mut cfg = default_config();
            cfg.cheap_api_key_plain = Some("old-secret".into());
            cfg.cheap_api_key_encrypted = Some("old-ciphertext".into());
            update_cheap_api_key(&mut cfg, &value, None).expect("clear key");
            assert!(cfg.cheap_api_key_plain.is_none());
            assert!(cfg.cheap_api_key_encrypted.is_none());
        }
    }

    #[test]
    fn cheap_key_invalid_type_is_rejected_without_changes() {
        let mut cfg = default_config();
        cfg.cheap_api_key_plain = Some("old-secret".into());
        assert!(matches!(
            update_cheap_api_key(&mut cfg, &Value::Bool(true), None),
            Err(AppError::EncryptionError(_))
        ));
        assert_eq!(cfg.cheap_api_key_plain.as_deref(), Some("old-secret"));
    }
}
