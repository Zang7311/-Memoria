use crate::error::AppError;

#[tauri::command]
pub async fn network_diagnostic(
    proxy_enabled: Option<bool>,
    proxy_url: Option<String>,
) -> Result<String, AppError> {
    let mut config = crate::config::store::get_config();
    if let Some(enabled) = proxy_enabled {
        config.proxy_enabled = enabled;
        config.proxy_url = proxy_url;
    }
    crate::engine::net::diagnose(&config).await
}
