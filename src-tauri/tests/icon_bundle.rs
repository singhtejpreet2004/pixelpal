//! Guards the shipped app icon.
//!
//! The icon a user sees after mounting the .dmg is `icon.icns`, compiled into
//! `PixelPal.app/Contents/Resources` from the paths listed in `bundle.icon`.
//! Three things have historically been easy to break, and each has a test here:
//!
//!   1. `bundle.icon` drifting to a path that does not exist, so the bundle
//!      silently ships without an icon.
//!   2. The icon source reverting to the sprite-rendered artwork, or the
//!      generation path being pointed back at `scripts/gen-icon.mjs`.
//!   3. The icon being wired to a file outside the repository, which works on
//!      the machine that built it and ships broken to everybody else.
//!
//! These are file-layout and config assertions, so they run without building
//! or launching the app.

use std::fs;
use std::path::{Path, PathBuf};

/// The committed 1024x1024 artwork every macOS icon size is derived from.
const ICON_SOURCE: &str = "icons/source-nerd-1024.png";

/// The sprite-rendered source this icon replaced. Its absence is part of the
/// contract: while it exists, `pnpm icon` has something to revert to.
const RETIRED_ICON_SOURCE: &str = "icons/source-1024.png";

/// CRC-32 and byte length of `ICON_SOURCE`. Pinned so that swapping the artwork
/// is a deliberate, visible edit to this test rather than a silent change. This
/// is a change detector, not a security check — CRC-32 is not a cryptographic
/// hash and is not being used as one.
const ICON_SOURCE_CRC32: u32 = 0xf7d6_dfdd;
const ICON_SOURCE_LEN: usize = 31_187;

const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
const ICNS_MAGIC: [u8; 4] = *b"icns";

/// `src-tauri/` — the directory `bundle.icon` paths are relative to.
fn tauri_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn repo_root() -> PathBuf {
    tauri_dir().parent().expect("src-tauri has a parent").to_path_buf()
}

fn read(path: &Path) -> Vec<u8> {
    fs::read(path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

fn read_text(relative_to_root: &str) -> String {
    let path = repo_root().join(relative_to_root);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

fn tauri_config() -> serde_json::Value {
    serde_json::from_str(&read_text("src-tauri/tauri.conf.json"))
        .expect("tauri.conf.json is valid JSON")
}

/// The `bundle.icon` array, as declared in `tauri.conf.json`.
fn bundle_icons() -> Vec<String> {
    let config = tauri_config();
    let icons = config["bundle"]["icon"]
        .as_array()
        .expect("tauri.conf.json has a bundle.icon array")
        .iter()
        .map(|v| {
            v.as_str()
                .expect("every bundle.icon entry is a string")
                .to_string()
        })
        .collect::<Vec<_>>();
    assert!(!icons.is_empty(), "bundle.icon must not be empty");
    icons
}

/// Width and height from a PNG's IHDR chunk. The spec requires IHDR to be the
/// first chunk, so the fields sit at fixed offsets and no decoder is needed.
fn png_dimensions(bytes: &[u8]) -> (u32, u32) {
    assert!(bytes.len() > 24, "PNG too short to contain an IHDR chunk");
    assert_eq!(bytes[..8], PNG_MAGIC, "not a PNG file");
    let width = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    (width, height)
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (n, entry) in table.iter_mut().enumerate() {
        let mut c = n as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *entry = c;
    }
    let mut c = 0xffff_ffffu32;
    for &byte in bytes {
        c = table[((c ^ u32::from(byte)) & 0xff) as usize] ^ (c >> 8);
    }
    c ^ 0xffff_ffff
}

/// The size, in pixels, each bundled PNG filename promises.
fn expected_dimension(file_name: &str) -> Option<u32> {
    match file_name {
        "32x32.png" => Some(32),
        "64x64.png" => Some(64),
        "128x128.png" => Some(128),
        "128x128@2x.png" => Some(256),
        "icon.png" => Some(512),
        _ => None,
    }
}

#[test]
fn every_bundled_icon_exists_and_is_non_empty() {
    for icon in bundle_icons() {
        let path = tauri_dir().join(&icon);
        assert!(
            path.is_file(),
            "bundle.icon lists {icon}, but {} is not a file",
            path.display()
        );
        assert!(
            !read(&path).is_empty(),
            "bundle.icon entry {icon} is an empty file"
        );
    }
}

#[test]
fn every_bundled_icon_has_the_format_its_name_claims() {
    for icon in bundle_icons() {
        let path = tauri_dir().join(&icon);
        let bytes = read(&path);
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .expect("icon path has a file name");

        if name.ends_with(".icns") {
            assert_eq!(bytes[..4], ICNS_MAGIC, "{icon} is not an ICNS file");
            continue;
        }

        let (width, height) = png_dimensions(&bytes);
        assert_eq!(width, height, "{icon} is not square: {width}x{height}");
        if let Some(expected) = expected_dimension(name) {
            assert_eq!(
                width, expected,
                "{icon} should be {expected}x{expected}, found {width}x{height}"
            );
        }
    }
}

/// A full-size `.icns` is what makes the icon look right in Finder, the Dock,
/// Launchpad and the About panel. `ic10` is the 1024 px retina entry; without
/// it macOS upscales a smaller entry and the pixel art turns to mush.
#[test]
fn icns_contains_the_full_retina_size_set() {
    let path = tauri_dir().join("icons/icon.icns");
    let bytes = read(&path);
    assert_eq!(bytes[..4], ICNS_MAGIC, "icon.icns is not an ICNS file");

    let declared_len = u32::from_be_bytes(bytes[4..8].try_into().unwrap()) as usize;
    assert_eq!(
        declared_len,
        bytes.len(),
        "icon.icns header declares {declared_len} bytes but the file is {}",
        bytes.len()
    );

    let mut types = Vec::new();
    let mut offset = 8;
    while offset + 8 <= bytes.len() {
        let ostype = String::from_utf8_lossy(&bytes[offset..offset + 4]).to_string();
        let chunk_len = u32::from_be_bytes(bytes[offset + 4..offset + 8].try_into().unwrap()) as usize;
        assert!(
            chunk_len >= 8 && offset + chunk_len <= bytes.len(),
            "icon.icns chunk {ostype} has an out-of-range length {chunk_len}"
        );
        types.push(ostype);
        offset += chunk_len;
    }

    for required in ["ic07", "ic08", "ic09", "ic10"] {
        assert!(
            types.iter().any(|t| t == required),
            "icon.icns is missing the {required} entry; found {types:?}"
        );
    }
}

#[test]
fn icon_source_is_the_committed_nerd_artwork() {
    let path = tauri_dir().join(ICON_SOURCE);
    assert!(
        path.is_file(),
        "{ICON_SOURCE} is missing — it is the source of every bundled icon size \
         and must be committed to the repo, not kept outside it"
    );

    let bytes = read(&path);
    let (width, height) = png_dimensions(&bytes);
    assert_eq!((width, height), (1024, 1024), "{ICON_SOURCE} must be 1024x1024");
    assert_eq!(bytes[25], 6, "{ICON_SOURCE} must be RGBA (PNG colour type 6)");
    assert_eq!(
        (bytes.len(), crc32(&bytes)),
        (ICON_SOURCE_LEN, ICON_SOURCE_CRC32),
        "{ICON_SOURCE} is not the artwork this build ships. If you intended to \
         change the app icon, update ICON_SOURCE_LEN and ICON_SOURCE_CRC32."
    );
}

#[test]
fn the_sprite_rendered_icon_source_cannot_come_back() {
    let retired = tauri_dir().join(RETIRED_ICON_SOURCE);
    assert!(
        !retired.exists(),
        "{RETIRED_ICON_SOURCE} is back. It is the pre-0.2.0 sprite-rendered icon \
         source; while it exists the app icon can silently revert to it."
    );

    let gen_icon = read_text("scripts/gen-icon.mjs");
    assert!(
        !gen_icon.contains("source-1024.png"),
        "scripts/gen-icon.mjs writes the app icon source again; it is meant to be tray-only"
    );
    assert!(
        !gen_icon.contains("writeAppIcon"),
        "scripts/gen-icon.mjs has regained an app-icon code path; it is meant to be tray-only"
    );
}

#[test]
fn the_icon_generation_path_points_at_the_committed_source() {
    let package_json: serde_json::Value =
        serde_json::from_str(&read_text("package.json")).expect("package.json is valid JSON");
    let icon_script = package_json["scripts"]["icon"]
        .as_str()
        .expect("package.json has an `icon` script");
    assert!(
        icon_script.contains("gen-app-icon.mjs"),
        "the `icon` script should delegate to scripts/gen-app-icon.mjs, found: {icon_script}"
    );

    let generator = read_text("scripts/gen-app-icon.mjs");
    assert!(
        generator.contains("source-nerd-1024.png"),
        "scripts/gen-app-icon.mjs no longer references the committed icon source"
    );
}

/// An icon wired to `/Users/<someone>/...` builds fine on that machine and
/// ships broken to everyone who installs the .dmg. Every icon path must be
/// repo-relative.
#[test]
fn no_icon_path_escapes_the_repository() {
    for icon in bundle_icons() {
        assert!(
            !Path::new(&icon).is_absolute() && !icon.contains(".."),
            "bundle.icon entry {icon} must be a repo-relative path"
        );
    }

    for (name, contents) in [
        ("src-tauri/tauri.conf.json", read_text("src-tauri/tauri.conf.json")),
        ("scripts/gen-app-icon.mjs", read_text("scripts/gen-app-icon.mjs")),
    ] {
        assert!(
            !contents.contains("/Users/"),
            "{name} contains an absolute /Users/ path; icon inputs must live in the repo"
        );
    }
}
