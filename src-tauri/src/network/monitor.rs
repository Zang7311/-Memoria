// 《铃·记忆体》网络连通性监测（AI-8 任务 8）
//
// 每 30 秒检测网络连通性（ping 8.8.8.8 / reqwest HEAD 百度）。
// 状态变化时 emit "network-status-changed" 事件通知前端；
// 断网时自动通知对话引擎切换至脚本模式，联网后恢复用户设定模式。
use crate::config::store as config_store;
use crate::types::NetworkStatus;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

/// 监测间隔（秒，任务书 30 秒）
pub const MONITOR_INTERVAL_SECS: u64 = 30;
/// 单次探测超时（秒）
const PROBE_TIMEOUT_SECS: u64 = 5;

/// 当前网络状态（进程内缓存）
static STATUS: Mutex<NetworkStatus> = Mutex::new(NetworkStatus::Unknown);
/// 监测任务是否已启动（幂等）
static MONITOR_STARTED: AtomicBool = AtomicBool::new(false);

/// 读取当前网络状态
pub fn get_network_status() -> NetworkStatus {
    *STATUS.lock().unwrap()
}

/// 启动网络监测后台任务（lib.rs setup 调用，幂等）
pub fn spawn_monitor(app: AppHandle) {
    if MONITOR_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        log::info!("[network] 网络监测已启动（每 {MONITOR_INTERVAL_SECS} 秒）");
        loop {
            let new_status = probe().await;
            let old = *STATUS.lock().unwrap();
            if new_status != old {
                log::info!("[network] 网络状态变化：{old:?} → {new_status:?}");
                *STATUS.lock().unwrap() = new_status;
                let _ = app.emit("network-status-changed", serde_json::json!({
                    "status": match new_status {
                        NetworkStatus::Online => "online",
                        NetworkStatus::Offline => "offline",
                        NetworkStatus::Unknown => "unknown",
                    }
                }));
            }
            tokio::time::sleep(std::time::Duration::from_secs(MONITOR_INTERVAL_SECS)).await;
        }
    });
}

/// 探测连通性：优先 reqwest HEAD 百度（国内可用），失败则 ping 8.8.8.8
async fn probe() -> NetworkStatus {
    // 公网探测失败时，用户配置的 API 仍可能可达。
    let cfg = config_store::get_config();
    if cfg.model_mode == "api" {
        let targets: Vec<_> = cfg.api_base_url.iter()
            .chain(cfg.models.iter().filter(|slot| slot.enabled).filter_map(|slot| slot.base_url.as_ref()))
            .filter(|url| !url.trim().is_empty())
            .collect();
        if let Ok(client) = crate::engine::net::finish_client(
            crate::engine::net::client_builder(&cfg)
                .timeout(std::time::Duration::from_secs(PROBE_TIMEOUT_SECS))
                .redirect(reqwest::redirect::Policy::none())
        ) {
            let results = futures_util::future::join_all(
                targets.into_iter().map(|url| client.head(url.trim()).send())
            ).await;
            if results.iter().any(|result| result.is_ok()) {
                return NetworkStatus::Online;
            }
        }
    }
    // 方式 2：HEAD 请求（国内环境用百度）
    if reqwest_ok("https://www.baidu.com").await {
        return NetworkStatus::Online;
    }
    // 方式 1：ping 8.8.8.8（Windows）
    if ping_ok("8.8.8.8").await {
        return NetworkStatus::Online;
    }
    NetworkStatus::Offline
}

/// reqwest HEAD 探测（3 秒超时）
async fn reqwest_ok(url: &str) -> bool {
    let client = match crate::engine::net::finish_client(crate::engine::net::client_builder(&config_store::get_config())
        .timeout(std::time::Duration::from_secs(PROBE_TIMEOUT_SECS))
    ) {
        Ok(c) => c,
        Err(_) => return false,
    };
    match client.head(url).send().await {
        Ok(r) => r.status().is_success() || r.status().is_redirection(),
        Err(_) => false,
    }
}

/// ping 探测（Windows：ping -n 1 -w 3000）
async fn ping_ok(host: &str) -> bool {
    #[cfg(windows)]
    {
        let output = tokio::process::Command::new("ping")
            .args(["-n", "1", "-w", "3000", host])
            .output()
            .await;
        match output {
            Ok(o) => o.status.success(),
            Err(_) => false,
        }
    }
    #[cfg(not(windows))]
    {
        let _ = host;
        false
    }
}

/// 网络状态只影响当前请求的选择，用户配置始终保留。
pub fn effective_model_mode(cfg: &crate::types::AppConfig) -> &str {
    mode_for_status(cfg, get_network_status())
}

fn mode_for_status(cfg: &crate::types::AppConfig, status: NetworkStatus) -> &str {
    // 本机或局域网 API 仍可能在公网探测失败时正常使用。
    let addresses = cfg.api_base_url.iter()
        .chain(cfg.models.iter().filter(|slot| slot.enabled).filter_map(|slot| slot.base_url.as_ref()))
        .filter(|address| !address.trim().is_empty());
    let mut has_address = false;
    let mut has_local = false;
    for address in addresses {
        has_address = true;
        if let Ok(url) = reqwest::Url::parse(address.trim()) {
            if let Some(host) = url.host_str() {
                has_local |= host.eq_ignore_ascii_case("localhost") || host.ends_with(".local")
                    || host.trim_matches(['[', ']']).parse::<std::net::IpAddr>().is_ok_and(|ip| {
                        match ip {
                            std::net::IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
                            std::net::IpAddr::V6(v6) => v6.is_loopback() || v6.is_unique_local() || v6.is_unicast_link_local(),
                        }
                    });
            }
        }
    }
    if cfg.model_mode == "api" && status == NetworkStatus::Offline && has_address && !has_local {
        "script"
    } else {
        &cfg.model_mode
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_fallback_preserves_configured_mode_and_local_services() {
        let mut cfg = crate::config::defaults::default_config();
        cfg.model_mode = "api".into();
        cfg.api_base_url = Some("https://api.example.com".into());
        cfg.models.clear();
        assert_eq!(mode_for_status(&cfg, NetworkStatus::Offline), "script");
        assert_eq!(cfg.model_mode, "api");
        assert_eq!(mode_for_status(&cfg, NetworkStatus::Online), "api");
        for url in ["http://127.0.0.1:1234/v1", "http://192.168.1.2/v1", "http://[::1]:1234/v1"] {
            cfg.api_base_url = Some(url.into());
            assert_eq!(mode_for_status(&cfg, NetworkStatus::Offline), "api");
        }
        cfg.model_mode = "local".into();
        assert_eq!(mode_for_status(&cfg, NetworkStatus::Offline), "local");
    }

    #[test]
    fn status_starts_unknown() {
        assert_eq!(*STATUS.lock().unwrap(), NetworkStatus::Unknown);
    }
}
