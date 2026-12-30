use std::process::ExitCode;

use twinkle_core::{enumerate_monitors, CoreError, VcpFeature};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("twinkle-rs probe failed: {error}");
            ExitCode::from(1)
        }
    }
}

fn run() -> Result<(), CoreError> {
    let monitors = enumerate_monitors()?;
    if monitors.is_empty() {
        println!("No active displays were reported.");
        return Ok(());
    }

    println!("Found {} active display(s):", monitors.len());
    for (index, monitor) in monitors.iter().enumerate() {
        let info = monitor.info();
        println!();
        println!("[{}] {}", index + 1, info.name);
        println!("    id: {}", info.id);
        println!("    gdi-name: {}", info.device_name);
        println!("    device-id: {}", info.device_id);
        println!(
            "    primary: {}",
            if info.is_primary { "yes" } else { "no" }
        );
        println!(
            "    physical-monitors: {}",
            monitor.physical_monitors().len()
        );

        if let Some(error) = monitor.ddc_error() {
            println!("    brightness: unavailable ({error})");
            continue;
        }
        if monitor.physical_monitors().is_empty() {
            println!("    brightness: unavailable (no DDC/CI physical monitor)");
            continue;
        }

        match monitor.brightness() {
            Ok(feature) => print_brightness(&feature),
            Err(error) => println!("    brightness: error ({error})"),
        }
    }

    Ok(())
}

fn print_brightness(feature: &VcpFeature) {
    let percent = if feature.maximum == 0 {
        String::from("n/a")
    } else {
        format!(
            "{}%",
            u64::from(feature.current) * 100 / u64::from(feature.maximum)
        )
    };
    println!(
        "    brightness (VCP 0x{:02X}): {} / {} (max), {}",
        feature.code, feature.current, feature.maximum, percent
    );
}
