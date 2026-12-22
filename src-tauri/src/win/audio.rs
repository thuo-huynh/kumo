//! Pauses when the output in use is unplugged or disconnected. Lowering the volume
//! during a call is Windows' own "Communications" setting, which covers Kumo too.

use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Runtime};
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
    pause: Box<dyn Fn() + Send + Sync>,
}

impl Watcher {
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
        let output = self.output.lock().unwrap_or_else(|e| e.into_inner());
        if text(id).is_some_and(|id| output.state_changed(&id, state == DEVICE_STATE_ACTIVE)) {
            (self.pause)();
        }
        Ok(())
    }

    fn OnDefaultDeviceChanged(
        &self,
        flow: EDataFlow,
        role: ERole,
        id: &PCWSTR,
    ) -> windows::core::Result<()> {
        if flow == eRender && role == eMultimedia {
            let mut output = self.output.lock().unwrap_or_else(|e| e.into_inner());
            if output.default_changed(text(id), |old| self.is_active(old)) {
                (self.pause)();
            }
        }
        Ok(())
    }

    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}

unsafe fn register(
    pause: Box<dyn Fn() + Send + Sync>,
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
        pause,
    }
    .into();
    devices.RegisterEndpointNotificationCallback(&client)?;
    Ok((devices, client))
}

/// Watches for as long as the app runs, on a thread of its own.
pub fn watch<R: Runtime>(app: AppHandle<R>) {
    std::thread::spawn(move || {
        let pause = Box::new(move || {
            let _ = app.emit("player-action", "pause");
        });
        match unsafe { register(pause) } {
            // Both must stay alive for the callbacks to keep coming.
            Ok(_registration) => loop {
                std::thread::park();
            },
            Err(e) => tracing::warn!("sound output watcher: {e}"),
        }
    });
}
