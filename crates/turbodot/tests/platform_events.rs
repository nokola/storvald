//! The Java -> Rust signal parser (`PlatformEvent::parse`): the names
//! and arg shapes the activity and PlatformServices send through
//! RustBridge.emit — keep the two sides in sync.

use turbodot::android::PlatformEvent;

fn parse(name: &str, args: &[&str]) -> Option<PlatformEvent> {
    let fields: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    PlatformEvent::parse(name, &fields)
}

#[test]
fn a_density_signal_carries_the_dpi_bucket_and_a_bad_one_is_dropped() {
    assert_eq!(parse("density", &["240"]), Some(PlatformEvent::DensityChanged { dpi: 240 }));
    assert_eq!(parse("density", &[]), None, "a missing arg is a dropped signal, never a default");
    assert_eq!(parse("density", &["tall"]), None);
    assert_eq!(parse("nonsense", &["1"]), Some(PlatformEvent::App { name: "nonsense".to_string(), args: vec!["1".to_string()] }), "a name the engine does not read is the app's, its args as they came");
}

#[test]
fn a_trim_memory_signal_carries_the_level_and_only_the_foreground_critical_one_sheds_ballast() {
    use turbodot::android::{is_memory_pressure, TRIM_MEMORY_RUNNING_CRITICAL};
    assert_eq!(parse("trim_memory", &["20"]), Some(PlatformEvent::TrimMemory { level: 20 }));
    assert_eq!(parse("trim_memory", &[]), None);
    // The levels every stop sends (UI hidden 20, background 40) free
    // nothing: a phone's log showed memory freed on each trip to the photo
    // picker. The other background levels (60, 80) free nothing either:
    // the parked app would answer them on the resume after the squeeze.
    // Only critical-in-foreground (15, also onLowMemory) does.
    for quiet in [5, 10, 20, 40, 60, 80, 81] {
        assert!(!is_memory_pressure(quiet), "level {quiet} is not the foreground-critical one");
    }
    assert!(is_memory_pressure(TRIM_MEMORY_RUNNING_CRITICAL));
}
