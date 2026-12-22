//! Pauses when the output in use is unplugged or disconnected, and tells the app when
//! the outputs change. Lowering the volume
//! during a call is Windows' own "Communications" setting, which covers Kumo too.

use std::sync::Mutex;

use tauri::{AppHandle, Emitter};
use windows::core::{implement, PCWSTR};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{
    eMultimedia, eRender, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, MMDeviceEnumerator, DEVICE_STATE, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED,
};

use crate::output::Output;

#[implement(IMMNotificationClient)]
struct Watcher {
    devices: IMMDeviceEnumerator,
    output: Mutex<Output>,
    app: AppHandle,
}

impl Watcher {
    /// The output in use went away. The Player is told apart from a media key, so it
    /// can leave playback on a phone alone.
    fn unplugged(&self) {
        crate::engine::ipc::pause_now(&self.app);
        let _ = self.app.emit("player-action", "unplugged");
    }

    fn changed(&self) {
        crate::engine::ipc::apply(&self.app);
        let _ = self.app.emit("output-devices", ());
    }

    fn is_active(&self, id: &str) -> bool {
        let wide: Vec<u16> = id.encode_utf16().chain([0]).collect();
        unsafe {
            self.devices
                .GetDevice(PCWSTR(wide.as_ptr()))
                .and_then(|d| d.GetState())
                .is_ok_and(|state| state == DEVICE_STATE_ACTIVE)
        }
    }
}

fn text(id: &PCWSTR) -> Option<String> {
    (!id.is_null()).then(|| unsafe { id.to_string() }.ok())?
}

impl IMMNotificationClient_Impl for Watcher_Impl {
    fn OnDeviceStateChanged(&self, id: &PCWSTR, state: DEVICE_STATE) -> windows::core::Result<()> {
        let chosen = crate::engine::ipc::chosen_device(&self.app);
        let gone = text(id).is_some_and(|id| {
            self.output
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .state_changed(&id, state == DEVICE_STATE_ACTIVE, chosen.as_deref(), |d| {
                    self.is_active(d)
                })
        });
        if gone {
            self.unplugged();
        }
        self.changed();
        Ok(())
    }

    fn OnDefaultDeviceChanged(
        &self,
        flow: EDataFlow,
        role: ERole,
        id: &PCWSTR,
    ) -> windows::core::Result<()> {
        if flow == eRender && role == eMultimedia {
            let chosen = crate::engine::ipc::chosen_device(&self.app);
            let gone = self
                .output
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .default_changed(text(id), chosen.as_deref(), |d| self.is_active(d));
            if gone {
                self.unplugged();
            }
        }
        Ok(())
    }

    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        self.changed();
        Ok(())
    }

    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
        self.changed();
        Ok(())
    }

    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}

unsafe fn register(
    app: AppHandle,
) -> windows::core::Result<(IMMDeviceEnumerator, IMMNotificationClient)> {
    CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
    let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let current = devices
        .GetDefaultAudioEndpoint(eRender, eMultimedia)
        .and_then(|d| d.GetId())
        .ok()
        .and_then(|id| {
            let text = id.to_string().ok();
            CoTaskMemFree(Some(id.0 as *const _));
            text
        });
    let client: IMMNotificationClient = Watcher {
        devices: devices.clone(),
        output: Mutex::new(Output::new(current)),
        app,
    }
    .into();
    devices.RegisterEndpointNotificationCallback(&client)?;
    Ok((devices, client))
}

/// Watches for as long as the app runs, on a thread of its own.
pub fn watch(app: AppHandle) {
    std::thread::spawn(move || {
        match unsafe { register(app) } {
            // Both must stay alive for the callbacks to keep coming.
            Ok(_registration) => loop {
                std::thread::park();
            },
            Err(e) => tracing::warn!("sound output watcher: {e}"),
        }
    });
}
