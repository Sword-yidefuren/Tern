use windows::{
    core::{w, HRESULT},
    Win32::{
        Foundation::{ERROR_CANCELLED, HWND},
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
            COINIT_APARTMENTTHREADED,
        },
        UI::Shell::{
            FileOpenDialog, IFileOpenDialog, FOS_DONTADDTORECENT, FOS_FORCEFILESYSTEM,
            FOS_NODEREFERENCELINKS, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
        },
    },
};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // Only constructed after CoInitializeEx succeeds, dropped on that same thread.
        unsafe { CoUninitialize() }
    }
}

pub(super) fn choose(owner: isize) -> Result<Option<String>, String> {
    // Keep the COM apartment and its interfaces on one STA thread, off the UI thread.
    // The owner is the Tauri window handle, not a value supplied by JavaScript.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|_| "无法初始化系统文件夹选择器")?;
        let _apartment = Apartment;
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
            .map_err(|_| "无法创建系统文件夹选择器")?;
        let flags = dialog.GetOptions().map_err(|_| "无法获取文件夹选择选项")?;
        dialog
            .SetOptions(
                flags
                    | FOS_PICKFOLDERS
                    | FOS_FORCEFILESYSTEM
                    | FOS_PATHMUSTEXIST
                    | FOS_NODEREFERENCELINKS
                    | FOS_DONTADDTORECENT,
            )
            .map_err(|_| "无法设置文件夹选择选项")?;
        dialog
            .SetTitle(w!("选择校园公文通日报文件夹（仅在本机读取日报）"))
            .map_err(|_| "无法设置文件夹选择标题")?;
        if let Err(err) = dialog.Show(Some(HWND(owner as _))) {
            if err.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                return Ok(None);
            }
            return Err("无法打开文件夹选择器".into());
        }
        let path = dialog
            .GetResult()
            .and_then(|item| item.GetDisplayName(SIGDN_FILESYSPATH))
            .map_err(|_| "请选择本机文件夹")?;
        let value = path.to_string();
        CoTaskMemFree(Some(path.0.cast()));
        value
            .map(Some)
            .map_err(|_| "文件夹名称包含无法识别的字符".into())
    }
}
