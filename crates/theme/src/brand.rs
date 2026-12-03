//! OBAD-CAM product identity: the one place user-visible names, identifiers and release URLs
//! live. Internal crate and package names stay `solidcraft*` so upstream merges stay small; this
//! module is the adapter between those internal names and the OBAD-CAM product.
//!
//! Nothing here is SolidCraft Brand Material: the name, identifiers and URLs below are OBAD-CAM's
//! own. Artwork is separate (see `docs/OBAD-CAM-BRANDING.md`).

/// The product name shown in the window title, application bar, About window and installers.
pub const PRODUCT_NAME: &str = "OBAD-CAM";

/// A one-line description for About windows and installer summaries.
pub const PRODUCT_DESCRIPTION: &str = "Open-source parametric CAD/CAM in Rust";

/// The About window's title. A message id for the catalogue, with `PRODUCT_NAME` already in it.
pub const ABOUT_TITLE: &str = "About OBAD-CAM";

/// The About window's description, credited to the upstream project it is built on.
pub const ABOUT_DESCRIPTION: &str = "Open-source parametric CAD/CAM in Rust, built on the SolidCraft CAD kernel. Licensed MIT OR Apache-2.0.";

/// The application id for window systems and macOS bundles. Not the Linux Flatpak id, which
/// stays `io.tangencylabs.solidcraft` until the OBAD-CAM packaging work is done.
pub const APP_ID: &str = "io.obadcam.ObadCam";

/// The per-user settings and data directory name.
pub const SETTINGS_DIR: &str = "OBAD-CAM";

/// The repository OBAD-CAM releases come from.
pub const UPDATE_REPO: &str = "goranobad1407-eng/OBAD-CAM";

/// The one release request an update check makes.
pub const LATEST_API: &str = "https://api.github.com/repos/goranobad1407-eng/OBAD-CAM/releases/latest";

/// Where Download goes when no package fits the installation.
pub const RELEASES_PAGE: &str = "https://github.com/goranobad1407-eng/OBAD-CAM/releases/latest";

/// Every release page and asset must start with one of these prefixes. Only OBAD-CAM releases
/// are accepted, so an OBAD-CAM installation can never be pointed at a SolidCraft binary.
pub const RELEASE_PREFIXES: [&str; 2] =
    ["https://github.com/goranobad1407-eng/OBAD-CAM/releases/", "https://api.github.com/repos/goranobad1407-eng/OBAD-CAM/releases/"];

/// The release history page (release notes for builds that have no tag of their own).
pub const RELEASE_HISTORY: &str = "https://github.com/goranobad1407-eng/OBAD-CAM/releases";

/// The upstream project this fork tracks.
pub const UPSTREAM_URL: &str = "https://github.com/tangency-labs/solidcraft";
