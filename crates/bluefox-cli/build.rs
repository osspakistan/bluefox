//! Build script for `bluefox-cli`: validates build-time release channel (`BLUEFOX_CHANNEL`,
//! defaulting to `stable`) and optional `BLUEFOX_BUILD_VERSION` override (defaulting to
//! `CARGO_PKG_VERSION`).

use std::env;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-env-changed=BLUEFOX_CHANNEL");
    println!("cargo:rerun-if-env-changed=BLUEFOX_BUILD_VERSION");

    let channel_raw = env::var("BLUEFOX_CHANNEL").unwrap_or_else(|_| "stable".to_owned());
    let channel = channel_raw.trim();
    if channel != "stable" && channel != "preview" {
        return Err(format!(
            "invalid BLUEFOX_CHANNEL={channel_raw:?}; expected \"stable\" or \"preview\""
        )
        .into());
    }
    println!("cargo:rustc-env=BLUEFOX_CHANNEL={channel}");

    let pkg_version = env::var("CARGO_PKG_VERSION")?;
    let app_version = match env::var("BLUEFOX_BUILD_VERSION") {
        Ok(raw_ver) if !raw_ver.trim().is_empty() => {
            let cleaned = raw_ver.trim().trim_start_matches('v').to_owned();
            if !cleaned.as_bytes().first().is_some_and(u8::is_ascii_digit)
                || !cleaned
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
            {
                return Err(format!("invalid BLUEFOX_BUILD_VERSION={raw_ver:?}").into());
            }
            cleaned
        }
        _ => pkg_version,
    };
    println!("cargo:rustc-env=BLUEFOX_BUILD_VERSION={app_version}");
    Ok(())
}
