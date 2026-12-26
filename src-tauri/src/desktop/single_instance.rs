//! 防止重复启动主程序后各自显示一套桌宠。
#[cfg(windows)]
mod windows {
    use std::ptr::{null, null_mut};
    use winapi::shared::winerror::ERROR_ALREADY_EXISTS;
    use winapi::um::errhandlingapi::GetLastError;
    use winapi::um::handleapi::CloseHandle;
    use winapi::um::synchapi::CreateMutexW;
    use winapi::um::winuser::{FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE};

    pub struct InstanceGuard(isize);

    impl Drop for InstanceGuard {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0 as _); }
        }
    }

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(Some(0)).collect()
    }

    pub fn acquire() -> Option<InstanceGuard> {
        unsafe {
            let name = wide("Local\\LingMemoria.MainApp");
            let handle = CreateMutexW(null_mut(), 0, name.as_ptr());
            let error = GetLastError();
            if handle.is_null() {
                eprintln!("无法创建主程序单实例锁：{error}");
                return None;
            }
            if error == ERROR_ALREADY_EXISTS {
                CloseHandle(handle);
                // 已创建主窗口时尝试恢复它，窗口尚在启动时由原进程继续初始化。
                let title = wide("铃·记忆体");
                let window = FindWindowW(null(), title.as_ptr());
                if !window.is_null() {
                    ShowWindow(window, SW_RESTORE);
                    SetForegroundWindow(window);
                }
                return None;
            }
            Some(InstanceGuard(handle as isize))
        }
    }
}

#[cfg(windows)]
pub use windows::acquire;
