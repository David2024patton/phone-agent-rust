//! The page scripts the Rust side of the family sends
//! through the host's eval door: the readable-text
//! extraction and the image scan for browser_read, ported
//! from the original's BrowserReadTool. The controller's
//! own scripts (DOM indexing, click, type, probes) live
//! with the shell host that runs them, the same split the
//! original keeps between BrowserTools and
//! BrowserController.

use crate::config::BrowserConfig;

/// The readable-text script: prefers an article element,
/// then main, then the whole body. innerText reflects the
/// rendered DOM, which is the point of browser_read. The
/// original's script, unchanged.
pub const READ_TEXT_SCRIPT: &str = "return (() => { const a = document.querySelector('article'); const m = document.querySelector('main'); if (a && a.innerText && a.innerText.trim().length > 200) return a.innerText; if (m && m.innerText && m.innerText.trim().length > 200) return m.innerText; return document.body ? document.body.innerText : (document.documentElement ? document.documentElement.innerText : ''); })()";

/// Builds the image scan script with the configured cap:
/// collects the images the rendered page actually shows
/// (Open Graph first, then visible img tags, lazy-load
/// attributes, and CSS background images) as a JSON array
/// of {url, alt} objects. Ported from the original's
/// IMAGE_SCAN_JS, with its 8-image stop and 120px floors
/// carried by the family's named settings shape: the cap
/// is the browser_read_max_images setting, interpolated
/// here; the size floors stay script constants, as in the
/// original.
pub fn image_scan_script(config: &BrowserConfig) -> String {
    let cap = config.read_max_images;
    format!(
        r#"return (() => {{
  const out = [];
  const seen = new Set();
  const add = (src, alt) => {{
    if (!src) return;
    let abs;
    try {{ abs = new URL(src, document.baseURI).href; }} catch (e) {{ return; }}
    if (!/^https?:/i.test(abs) || /\.svg(\?|$)/i.test(abs)) return;
    if (seen.has(abs)) return;
    seen.add(abs);
    out.push({{url: abs, alt: (alt || '').trim()}});
  }};
  const og = document.querySelector('meta[property="og:image"], meta[name="twitter:image"]');
  if (og) add(og.getAttribute('content'), document.title);
  for (const img of Array.from(document.images)) {{
    if (out.length >= {cap}) break;
    if (img.naturalWidth && img.naturalWidth < 120) continue;
    if (img.naturalHeight && img.naturalHeight < 120) continue;
    const classes = String(img.className || '').toLowerCase();
    if (/(^|[\s_-])(icon|logo|sprite|emoji)($|[\s_-])/.test(classes)) continue;
    const srcset = img.getAttribute('srcset') || img.getAttribute('data-srcset');
    const firstSrc = srcset ? srcset.split(',')[0].trim().split(' ')[0] : null;
    const src = img.currentSrc || img.src || img.getAttribute('data-src') || img.getAttribute('data-original') || firstSrc;
    if (src && /(\/ico\/|\/icons?\/|sprite|favicon|app_icon|footerlogo)/i.test(src)) continue;
    add(src, img.alt || img.title);
  }}
  for (const el of Array.from(document.querySelectorAll('[style*="background-image"]'))) {{
    if (out.length >= {cap}) break;
    if (el.clientWidth < 120 || el.clientHeight < 120) continue;
    const bg = getComputedStyle(el).backgroundImage;
    const m = /url\(["']?(.*?)["']?\)/.exec(bg);
    if (m) add(m[1], el.getAttribute('aria-label') || el.title);
  }}
  return out;
}})()"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_image_scan_carries_the_configured_cap() {
        let mut config = BrowserConfig::default();
        assert!(image_scan_script(&config).contains("out.length >= 8"));
        config.read_max_images = 3;
        assert!(image_scan_script(&config).contains("out.length >= 3"));
    }

    #[test]
    fn the_read_script_prefers_article_then_main_then_body() {
        assert!(READ_TEXT_SCRIPT.contains("querySelector('article')"));
        assert!(READ_TEXT_SCRIPT.contains("querySelector('main')"));
        assert!(READ_TEXT_SCRIPT.contains("document.body"));
    }
}
