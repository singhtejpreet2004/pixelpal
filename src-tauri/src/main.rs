// Prevents an extra console window on Windows in release. PixelPal is macOS-only
// today, but the attribute is free and keeps the crate portable.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    pixelpal_lib::run()
}
