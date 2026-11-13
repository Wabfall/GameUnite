//! Commands that only do something on Android; the interface hides them elsewhere.

use tauri::AppHandle;

/// Enables or disables the home-screen alias, then opens Android's home app setting.
#[tauri::command]
pub fn set_home_app(app: AppHandle, on: bool) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        use gu_android::GuAndroidExt;
        app.gu_android().set_home_app(on)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, on);
        Err("the home app is Android only".into())
    }
}
