//! Open the system share sheet with the selected files.
use super::*;
use windows::{
    ApplicationModel::DataTransfer::{DataRequestedEventArgs, DataTransferManager},
    Foundation::TypedEventHandler,
    Storage::{IStorageItem, StorageFile, StorageFolder},
    Win32::{Foundation::HWND as ComHwnd, System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
        UI::Shell::IDataTransferManagerInterop},
    core::{HSTRING, Interface, factory},
};
use windows_collections::IIterable;

thread_local! {
    static REGISTRATION: RefCell<Option<(DataTransferManager, i64)>> = const { RefCell::new(None) };
}

pub fn label() -> &'static str {
    t!("Поделиться", "Share", ja: "共有", pt: "Compartilhar", zh: "共享")
}

pub fn available(paths: &[PathBuf]) -> bool {
    !paths.is_empty() && paths.iter().all(|p| p.is_absolute() && p.file_name().is_some() && zipx::split_zip(p).is_none())
}

pub fn show(hwnd: HWND, paths: Vec<PathBuf>) -> windows::core::Result<()> {
    let interop = factory::<DataTransferManager, IDataTransferManagerInterop>()?;
    let owner = ComHwnd(hwnd);
    let manager: DataTransferManager = unsafe { interop.GetForWindow(owner)? };
    revoke();
    let handler = TypedEventHandler::<DataTransferManager, DataRequestedEventArgs>::new(move |_, args| {
        let request = args.ok()?.Request()?;
        let deferral = request.GetDeferral()?;
        let paths = paths.clone();
        std::thread::spawn(move || {
            let initialized = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
            let result = (|| {
                initialized.as_ref().map_err(Clone::clone)?;
                let mut items = Vec::new();
                for path in paths {
                    let folder = std::fs::metadata(&path).is_ok_and(|m| m.is_dir());
                    let path = HSTRING::from(path.as_os_str());
                    let item: IStorageItem = if folder {
                        StorageFolder::GetFolderFromPathAsync(&path)?.join()?.cast()?
                    } else {
                        StorageFile::GetFileFromPathAsync(&path)?.join()?.cast()?
                    };
                    items.push(Some(item));
                }
                let data = request.Data()?;
                data.Properties()?.SetTitle(&HSTRING::from(label()))?;
                data.SetStorageItemsReadOnly(&IIterable::<IStorageItem>::from(items))
            })();
            if let Err(e) = result { let _ = request.FailWithDisplayText(&HSTRING::from(e.to_string())); }
            let _ = deferral.Complete();
            drop((request, deferral));
            if initialized.is_ok() { unsafe { RoUninitialize() }; }
        });
        Ok(())
    });
    let token = manager.DataRequested(&handler)?;
    REGISTRATION.replace(Some((manager, token)));
    unsafe { interop.ShowShareUIForWindow(owner) }.inspect_err(|_| revoke())
}

pub fn revoke() {
    if let Some((manager, token)) = REGISTRATION.take() { let _ = manager.RemoveDataRequested(token); }
}
