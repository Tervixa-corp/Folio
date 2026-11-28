//! Windows only: embed the app icon and version info (VERSIONINFO) into `folio.exe`, so it
//! shows in Explorer, the taskbar, the Start menu and Alt-Tab.
//!
//! The build channel (`FOLIO_BUILD_CHANNEL` / `WORDCRAFT_BUILD_CHANNEL`) is decided here, before
//! any code is compiled. A missing resource compiler is a warning unless
//! `FOLIO_REQUIRE_WINRES=1` or `WORDCRAFT_REQUIRE_WINRES=1` turns it into an error (for release
//! builds).

#[path = "src/build_channel.rs"]
mod build_channel;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=FOLIO_BUILD_CHANNEL");
    println!("cargo:rerun-if-env-changed=WORDCRAFT_BUILD_CHANNEL");
    println!("cargo:rustc-check-cfg=cfg(wordcraft_nightly_v1)");
    let channel = std::env::var("FOLIO_BUILD_CHANNEL").or_else(|_| std::env::var("WORDCRAFT_BUILD_CHANNEL"));
    let nightly = match channel.as_deref() {
        Ok("nightly-v1") => {
            println!("cargo:rustc-cfg=wordcraft_nightly_v1");
            true
        }
        // An empty value (an unset CI input) means the default stable build.
        Ok("stable" | "") | Err(std::env::VarError::NotPresent) => false,
        _ => {
            eprintln!("unsupported FOLIO_BUILD_CHANNEL (expected stable or nightly-v1)");
            std::process::exit(1);
        }
    };
    println!("cargo:rerun-if-changed=../../assets/app-icon/folio.ico");
    println!("cargo:rerun-if-env-changed=FOLIO_REQUIRE_WINRES");
    println!("cargo:rerun-if-env-changed=WORDCRAFT_REQUIRE_WINRES");
    println!("cargo:rerun-if-env-changed=FOLIO_VERSION");
    println!("cargo:rerun-if-env-changed=WORDCRAFT_VERSION");
    let built_version = if nightly {
        match std::env::var("FOLIO_VERSION").or_else(|_| std::env::var("WORDCRAFT_VERSION")) {
            Ok(version) if build_channel::is_nightly_version(&version) => version,
            _ => {
                eprintln!("nightly-v1 requires an explicit FOLIO_VERSION feed identity");
                std::process::exit(1);
            }
        }
    } else {
        std::env::var("CARGO_PKG_VERSION").unwrap_or_default()
    };
    println!("cargo:rustc-env=WORDCRAFT_BUILT_VERSION={built_version}");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon(build_channel::windows_icon_path(nightly))
        .set("ProductName", if nightly { "Folio Preview" } else { "Folio" })
        .set(
            "FileDescription",
            if nightly { "Folio Preview — Modern Native Word Processor" } else { "Folio — Modern Native Word Processor" },
        )
        .set("CompanyName", "Tervixa Corp")
        .set("LegalCopyright", "Copyright (c) 2026 Tervixa Corp (tervixa.in). Built on WordCraft (MIT OR Apache-2.0).")
        .set("OriginalFilename", "folio.exe")
        .set("InternalName", "folio");
    if nightly {
        res.set("ProductVersion", &built_version);
    }
    if let Err(e) = res.compile() {
        if std::env::var_os("FOLIO_REQUIRE_WINRES").is_some() || std::env::var_os("WORDCRAFT_REQUIRE_WINRES").is_some() {
            eprintln!("embedding Windows resources failed: {e}");
            std::process::exit(1);
        }
        println!("cargo:warning=folio.exe built without icon/version resources: {e}");
    }
}
