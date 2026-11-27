//! A thin bridge to the Android APIs hd-mobile needs that have no Rust or
//! Tauri route. Every function here only forwards to the Kotlin side in
//! `android/`; the decisions are made by the app.
//!
//! On other platforms the plugin registers nothing and [`HdAndroid`] does
//! not exist; the app reports "Android only" instead.

use tauri::Runtime;
use tauri::plugin::{Builder, TauriPlugin};

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
pub use android::*;

mod models;
pub use models::*;

/// Register the plugin. On Android it also manages an [`HdAndroid`] handle.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("hd-android")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            {
                use tauri::Manager;
                let handle = _api.register_android_plugin(
                    "com.eliaswen.hdmobile.android",
                    "HdAndroidPlugin",
                )?;
                _app.manage(HdAndroid(handle));
            }
            Ok(())
        })
        .build()
}
