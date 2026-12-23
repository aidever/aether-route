use crate::composer::compose_runtime_yaml;
use crate::models::{AppState, LogEntry};
use crate::platform::{apply_system_proxy, current_capabilities};
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KernelStatus {
    pub running: bool,
    pub pid: Option<u32>,
    pub binary_path: Option<String>,
    pub config_path: Option<String>,
    pub version: Option<String>,
}

struct RunningKernel {
    child: Child,
    binary_path: PathBuf,
    config_path: PathBuf,
}

pub struct KernelManager {
    inner: Mutex<Option<RunningKernel>>,
}

impl Default for KernelManager {
    fn default() -> Self {
        Self::new()
    }
}

impl KernelManager {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
        }
    }

    pub fn find_mihomo_binary() -> Option<PathBuf> {
        if let Ok(env_bin) = std::env::var("AETHER_MIHOMO_BIN") {
            let p = PathBuf::from(env_bin);
            if p.is_file() {
                return Some(p);
            }
        }

        let candidates = [
            "mihomo",
            "mihomo.exe",
            "mihomo-aarch64-apple-darwin",
            "mihomo-x86_64-pc-windows-msvc.exe",
            "mihomo-x86_64-unknown-linux-gnu",
            "libmihomo.so",
        ];

        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                for name in candidates {
                    let p = dir.join(name);
                    if p.is_file() {
                        return Some(p);
                    }
                    let res = dir.join("binaries").join(name);
                    if res.is_file() {
                        return Some(res);
                    }
                }
            }
        }

        if let Ok(path_var) = std::env::var("PATH") {
            for dir in std::env::split_paths(&path_var) {
                for name in ["mihomo", "mihomo.exe"] {
                    let p = dir.join(name);
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }
        None
    }

    pub fn status(&self) -> KernelStatus {
        let mut guard = self.inner.lock().unwrap();
        if let Some(rk) = guard.as_mut() {
            if let Ok(Some(_)) = rk.child.try_wait() {
                *guard = None;
            }
        }
        match guard.as_ref() {
            Some(rk) => KernelStatus {
                running: true,
                pid: Some(rk.child.id()),
                binary_path: Some(rk.binary_path.display().to_string()),
                config_path: Some(rk.config_path.display().to_string()),
                version: None,
            },
            None => KernelStatus {
                running: false,
                pid: None,
                binary_path: Self::find_mihomo_binary().map(|p| p.display().to_string()),
                config_path: None,
                version: None,
            },
        }
    }

    pub fn write_runtime_config(data_dir: &Path, state: &AppState) -> Result<PathBuf> {
        let runtime_dir = data_dir.join("runtime");
        std::fs::create_dir_all(&runtime_dir)?;
        let config_path = runtime_dir.join("config.yaml");
        let yaml = compose_runtime_yaml(state)?;
        std::fs::write(&config_path, yaml)?;
        Ok(config_path)
    }

    pub fn start(&self, data_dir: &Path, state: &mut AppState) -> Result<KernelStatus> {
        let mut guard = self.inner.lock().unwrap();
        if let Some(rk) = guard.as_mut() {
            if rk.child.try_wait()?.is_none() {
                state.running = true;
                return Ok(KernelStatus {
                    running: true,
                    pid: Some(rk.child.id()),
                    binary_path: Some(rk.binary_path.display().to_string()),
                    config_path: Some(rk.config_path.display().to_string()),
                    version: None,
                });
            }
            *guard = None;
        }

        let bin = Self::find_mihomo_binary()
            .ok_or_else(|| anyhow!("未找到 Mihomo 内核二进制（请确认安装包完整或设置 AETHER_MIHOMO_BIN）"))?;

        let runtime_dir = data_dir.join("runtime");
        let config_path = Self::write_runtime_config(data_dir, state)?;

        let mut cmd = Command::new(&bin);
        cmd.arg("-d")
            .arg(&runtime_dir)
            .arg("-f")
            .arg(&config_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn().map_err(|e| anyhow!("启动 Mihomo 失败: {}", e))?;
        std::thread::sleep(Duration::from_millis(250));

        if let Some(exit) = child.try_wait()? {
            let mut err_text = String::new();
            if let Some(mut stderr) = child.stderr.take() {
                use std::io::Read;
                let _ = stderr.read_to_string(&mut err_text);
            }
            state.running = false;
            bail!(
                "Mihomo 启动后立即退出 (code={}): {}",
                exit,
                err_text.lines().take(5).collect::<Vec<_>>().join(" | ")
            );
        }

        let pid = child.id();
        state.running = true;
        state.logs.push(LogEntry {
            time: now_hms(),
            level: "info".into(),
            msg: format!("Mihomo 内核已启动 (PID {}, 端口 :{})", pid, state.settings.mixed_port),
        });
        if state.logs.len() > 200 {
            let drain = state.logs.len() - 200;
            state.logs.drain(0..drain);
        }

        if state.settings.sys_proxy && current_capabilities().supports_sys_proxy {
            let _ = apply_system_proxy(true, &state.settings.bind_address, state.settings.mixed_port);
        }

        let status = KernelStatus {
            running: true,
            pid: Some(pid),
            binary_path: Some(bin.display().to_string()),
            config_path: Some(config_path.display().to_string()),
            version: None,
        };
        *guard = Some(RunningKernel {
            child,
            binary_path: bin,
            config_path,
        });
        Ok(status)
    }

    pub fn stop(&self, state: &mut AppState) -> Result<KernelStatus> {
        let mut guard = self.inner.lock().unwrap();
        if let Some(mut rk) = guard.take() {
            let _ = rk.child.kill();
            let _ = rk.child.wait();
        }
        if state.settings.sys_proxy && current_capabilities().supports_sys_proxy {
            let _ = apply_system_proxy(false, &state.settings.bind_address, state.settings.mixed_port);
        }
        state.running = false;
        state.logs.push(LogEntry {
            time: now_hms(),
            level: "info".into(),
            msg: "Mihomo 内核已停止".into(),
        });
        Ok(KernelStatus {
            running: false,
            pid: None,
            binary_path: Self::find_mihomo_binary().map(|p| p.display().to_string()),
            config_path: None,
            version: None,
        })
    }

    pub fn shutdown_silently(&self, restore_sys_proxy: bool, host: &str, port: u16) {
        let mut guard = self.inner.lock().unwrap();
        if let Some(mut rk) = guard.take() {
            let _ = rk.child.kill();
            let _ = rk.child.wait();
        }
        if restore_sys_proxy && current_capabilities().supports_sys_proxy {
            let _ = apply_system_proxy(false, host, port);
        }
    }
}

impl Drop for KernelManager {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(mut rk) = guard.take() {
                let _ = rk.child.kill();
                let _ = rk.child.wait();
            }
        }
    }
}

fn now_hms() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{:02}:{:02}:{:02}", (secs / 3600) % 24, (secs / 60) % 60, secs % 60)
}
