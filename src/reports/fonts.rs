//! Report typefaces. Every visual format carries these instead of relying on
//! what the reader has installed. See fonts/README.md for how they are built.
use std::sync::LazyLock;

use base64::{engine::general_purpose::STANDARD, Engine as _};
use color_eyre::{eyre::WrapErr, Result};
use fulgur::AssetBundle;
use resvg::usvg::fontdb::Database;

/// Family names are our own, so an installed Inter cannot be picked instead.
/// The fallbacks cover scripts outside the embedded Latin subset.
pub(super) const SANS: &str =
    "Token Use Sans, Inter, Helvetica Neue, Arial, Liberation Sans, DejaVu Sans, sans-serif";
pub(super) const MONO: &str =
    "Token Use Mono, JetBrains Mono, Menlo, Consolas, Liberation Mono, DejaVu Sans Mono, monospace";

const FACES: [(&str, &str, &[u8]); 3] = [
    (
        "Token Use Sans",
        "100 500",
        include_bytes!("fonts/sans-regular.woff2"),
    ),
    (
        "Token Use Sans",
        "600 900",
        include_bytes!("fonts/sans-bold.woff2"),
    ),
    (
        "Token Use Mono",
        "100 900",
        include_bytes!("fonts/mono.woff2"),
    ),
];

/// `@font-face` rules with inline data, for SVG and HTML files.
pub(super) fn css() -> &'static str {
    static CSS: LazyLock<String> = LazyLock::new(|| {
        FACES
            .iter()
            .map(|(family, weight, data)| {
                format!(
                    r#"@font-face{{font-family:"{family}";font-weight:{weight};src:url(data:font/woff2;base64,{}) format("woff2")}}"#,
                    STANDARD.encode(data)
                )
            })
            .collect()
    });
    &CSS
}

/// The same faces for Fulgur, which unpacks WOFF2 as it registers them.
pub(super) fn bundle() -> Result<AssetBundle> {
    let mut assets = AssetBundle::new();
    for (family, _, data) in FACES {
        assets
            .add_font_bytes(data.to_vec())
            .wrap_err_with(|| format!("load report font {family}"))?;
    }
    Ok(assets)
}

/// Unpacked faces for resvg, ahead of the system fonts used as fallbacks.
pub(super) fn load(db: &mut Database) -> Result<()> {
    for font in bundle()?.fonts {
        db.load_font_data(font.to_vec());
    }
    db.load_system_fonts();
    Ok(())
}
