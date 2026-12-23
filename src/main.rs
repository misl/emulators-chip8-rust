#![cfg_attr(windows, windows_subsystem = "windows")]

use chip8::web::bootstrap;

fn main() {
    // The whole startup path lives in the lib so the wasm entry boots the same code.
    bootstrap();
    chip8::lifecycle::trace_shutdown("main returned");
}
