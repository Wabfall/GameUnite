//! Prints what the gamepad thread reports, without a window: `cargo run -p gu-input --example
//! pads [seconds]`. Every event is printed, focus or not (the app filters navigation by focus).

fn main() {
    let secs: f64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(30.0);
    let _handle = gu_input::spawn(gu_input::InputConfig::default(), None, |ev| {
        println!("{ev:?}");
    })
    .expect("gamepad thread");
    println!("listening {secs} s: press buttons");
    run_main_loop(secs);
}

/// Apple's framework finds pads and runs its handlers on the main run loop, as the app's.
#[cfg(target_os = "macos")]
fn run_main_loop(secs: f64) {
    use objc2_core_foundation::{kCFRunLoopDefaultMode, CFRunLoop};
    unsafe { CFRunLoop::run_in_mode(kCFRunLoopDefaultMode, secs, false) };
}

#[cfg(not(target_os = "macos"))]
fn run_main_loop(secs: f64) {
    std::thread::sleep(std::time::Duration::from_secs_f64(secs));
}
