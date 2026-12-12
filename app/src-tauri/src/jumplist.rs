//! Windows taskbar Jump List "Tasks" (right-click on the taskbar icon).
//!
//! Each task relaunches the current executable with an argument. The single
//! instance plugin forwards that argument to the already running process, so
//! `--quit` closes LocalDrop and `--dz-paste` opens Drop Zone with clipboard
//! content. No explicit AppUserModelID is set, so the system-assigned one is
//! used for both the process and the installed shortcuts.

#![cfg(windows)]

use windows::core::{HSTRING, Interface};
use windows::Win32::Storage::EnhancedStorage::PKEY_Title;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW, ShellLink,
};

const TASKS: [(&str, &str); 2] = [
    ("Вставить из буфера", "--dz-paste"),
    ("Закрыть LocalDrop", "--quit"),
];

pub fn install() {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let owned = hr.is_ok();
        if let Err(e) = build() {
            eprintln!("jump list: {e}");
        }
        if owned {
            CoUninitialize();
        }
    }
}

unsafe fn build() -> windows::core::Result<()> {
    let exe = HSTRING::from(std::env::current_exe()?.to_string_lossy().to_string());

    let list: ICustomDestinationList =
        unsafe { CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER) }?;
    let mut slots: u32 = 0;
    let _removed: IObjectArray = unsafe { list.BeginList(&mut slots) }?;

    let tasks: IObjectCollection =
        unsafe { CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER) }?;

    for (title, args) in TASKS {
        let link: IShellLinkW = unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }?;
        unsafe {
            link.SetPath(&exe)?;
            link.SetArguments(&HSTRING::from(args))?;
            link.SetIconLocation(&exe, 0)?;
            let store: IPropertyStore = link.cast()?;
            let value = PROPVARIANT::from(title);
            store.SetValue(&PKEY_Title, &value)?;
            store.Commit()?;
            tasks.AddObject(&link)?;
        }
    }

    let array: IObjectArray = tasks.cast()?;
    unsafe {
        list.AddUserTasks(&array)?;
        list.CommitList()?;
    }
    Ok(())
}
