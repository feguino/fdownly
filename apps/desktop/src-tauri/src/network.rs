use crate::state::AppState;

#[tauri::command]
pub async fn set_network_blocked(
    state: tauri::State<'_, AppState>,
    blocked: bool,
) -> Result<(), String> {
    state
        .with_core_async(|core| async move { core.set_network_blocked(blocked).await })
        .await
}

#[tauri::command]
pub async fn network_adapters() -> Vec<fdownly_types::NetworkAdapter> {
    // The system can take a moment to list them.
    tauri::async_runtime::spawn_blocking(fdownly_core::network::adapters).await.unwrap_or_default()
}

/// The chosen adapter while it is not connected and downloads wait for it.
#[tauri::command]
pub async fn missing_network_adapter(state: tauri::State<'_, AppState>) -> Result<Option<String>, String> {
    state.with_core_async(|core| async move { Ok(core.missing_adapter()) }).await
}

/// Some platforms have no system cost signal. Leave the WebView's own
/// connection hints in effect there instead of guessing from Wi-Fi names.
#[tauri::command]
pub async fn network_cost() -> bool {
    #[cfg(windows)]
    {
        use windows::Networking::Connectivity::{NetworkCostType, NetworkInformation};
        if let Ok(profile) = NetworkInformation::GetInternetConnectionProfile() {
            if profile.IsWwanConnectionProfile().unwrap_or(false) {
                return true;
            }
            if let Ok(cost) = profile.GetConnectionCost() {
                return matches!(
                    cost.NetworkCostType(),
                    Ok(NetworkCostType::Fixed | NetworkCostType::Variable)
                ) || cost.Roaming().unwrap_or(false);
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        let output = tokio::process::Command::new("nmcli")
            .env("LC_ALL", "C")
            .args([
                "-t",
                "-f",
                "GENERAL.STATE,GENERAL.METERED",
                "device",
                "show",
            ])
            .kill_on_drop(true)
            .output();
        if let Ok(Ok(result)) =
            tokio::time::timeout(std::time::Duration::from_secs(3), output).await
        {
            let mut connected = false;
            for line in String::from_utf8_lossy(&result.stdout).lines() {
                if line.starts_with("GENERAL.STATE:") {
                    connected = line.starts_with("GENERAL.STATE:100");
                }
                if connected && line.starts_with("GENERAL.METERED:") && line.contains("yes") {
                    return true;
                }
            }
        }
    }
    false
}

#[tauri::command]
pub async fn temporary_speed(
    state: tauri::State<'_, AppState>,
    limit: u64,
    minutes: u32,
) -> Result<(), String> {
    if !matches!(minutes, 0 | 15 | 30 | 60) {
        return Err("Invalid duration".into());
    }
    state
        .with_core_async(|core| async move {
            core.temporary_speed(limit, minutes).await;
            Ok(())
        })
        .await
}
