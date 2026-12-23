use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
use std::process::Command;

/// Single source of truth for platform capabilities shared across backend and frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformCapabilities {
    pub os: String,
    pub arch: String,
    pub is_mobile: bool,
    pub is_headless: bool,
    pub supports_sys_proxy: bool,
    pub supports_tun: bool,
    pub supports_android_vpn: bool,
    pub supports_outbound_subscription: bool,
    pub supports_local_listeners: bool,
}

pub fn current_capabilities() -> PlatformCapabilities {
    let os = std::env::consts::OS.to_string();
    let arch = std::env::consts::ARCH.to_string();
    let is_mobile = cfg!(any(target_os = "android", target_os = "ios"));
    let is_headless = cfg!(target_os = "linux");

    PlatformCapabilities {
        os,
        arch,
        is_mobile,
        is_headless,
        supports_sys_proxy: cfg!(any(target_os = "macos", target_os = "windows", target_os = "linux")),
        supports_tun: !is_mobile,
        supports_android_vpn: cfg!(target_os = "android"),
        // Mobile platforms never expose outbound subscription publishing.
        supports_outbound_subscription: !is_mobile,
        supports_local_listeners: true,
    }
}

pub fn validate_proxy_endpoint(host: &str, port: u16) -> Result<String> {
    let h = host.trim();
    if h.is_empty() || !h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']')) || port == 0 {
        bail!("Invalid proxy host or port");
    }
    Ok(h.to_string())
}

#[allow(unused_variables)]
pub fn apply_system_proxy(enable: bool, host: &str, port: u16) -> Result<String> {
    let clean_host = validate_proxy_endpoint(host, port)?;
    let caps = current_capabilities();
    if !caps.supports_sys_proxy {
        bail!("Current platform ({}) does not support desktop system proxy", caps.os);
    }

    #[cfg(target_os = "macos")]
    {
        let services = ["Wi-Fi", "Ethernet"];
        let port_str = port.to_string();
        for svc in services {
            if enable {
                let _ = Command::new("networksetup")
                    .args(["-setwebproxy", svc, &clean_host, &port_str])
                    .output();
                let _ = Command::new("networksetup")
                    .args(["-setsecurewebproxy", svc, &clean_host, &port_str])
                    .output();
                let _ = Command::new("networksetup")
                    .args(["-setsocksfirewallproxy", svc, &clean_host, &port_str])
                    .output();
            } else {
                let _ = Command::new("networksetup")
                    .args(["-setwebproxystate", svc, "off"])
                    .output();
                let _ = Command::new("networksetup")
                    .args(["-setsecurewebproxystate", svc, "off"])
                    .output();
                let _ = Command::new("networksetup")
                    .args(["-setsocksfirewallproxystate", svc, "off"])
                    .output();
            }
        }
        return Ok(if enable {
            format!("macOS system proxy enabled ({}:{})", clean_host, port)
        } else {
            "macOS system proxy disabled".into()
        });
    }

    #[cfg(target_os = "windows")]
    {
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings";
        if enable {
            let server = format!("{}:{}", clean_host, port);
            let _ = Command::new("reg")
                .args(["add", key, "/v", "ProxyEnable", "/t", "REG_DWORD", "/d", "1", "/f"])
                .output();
            let _ = Command::new("reg")
                .args(["add", key, "/v", "ProxyServer", "/t", "REG_SZ", "/d", &server, "/f"])
                .output();
        } else {
            let _ = Command::new("reg")
                .args(["add", key, "/v", "ProxyEnable", "/t", "REG_DWORD", "/d", "0", "/f"])
                .output();
        }
        return Ok(if enable {
            format!("Windows system proxy enabled ({}:{})", clean_host, port)
        } else {
            "Windows system proxy disabled".into()
        });
    }

    #[cfg(target_os = "linux")]
    {
        if enable {
            let _ = Command::new("gsettings")
                .args(["set", "org.gnome.system.proxy", "mode", "manual"])
                .output();
            let _ = Command::new("gsettings")
                .args(["set", "org.gnome.system.proxy.http", "host", &clean_host])
                .output();
            let _ = Command::new("gsettings")
                .args(["set", "org.gnome.system.proxy.http", "port", &port.to_string()])
                .output();
        } else {
            let _ = Command::new("gsettings")
                .args(["set", "org.gnome.system.proxy", "mode", "none"])
                .output();
        }
        return Ok(if enable {
            format!("Linux proxy configured ({}:{})", clean_host, port)
        } else {
            "Linux proxy disabled".into()
        });
    }

    #[allow(unreachable_code)]
    Ok("System proxy state recorded".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_endpoints_and_exposes_capabilities() {
        assert!(validate_proxy_endpoint("127.0.0.1", 7890).is_ok());
        assert!(validate_proxy_endpoint("", 7890).is_err());
        assert!(validate_proxy_endpoint("127.0.0.1", 0).is_err());
        assert!(validate_proxy_endpoint("127.0.0.1;id", 7890).is_err());
        let caps = current_capabilities();
        assert!(!caps.os.is_empty());
        assert_eq!(caps.supports_outbound_subscription, !caps.is_mobile);
    }
}
