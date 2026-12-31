//! Instant QC report export for the all-role checkup workflow.
//!
//! Builds a self-contained HTML report (inline CSS, embedded local photos,
//! and an optional QR SVG generated locally by `qrencode`) under
//! `~/GOP Reports/`. Nothing is uploaded and no shell is used.

use std::fs;

use gop_common::{GopError, GopResult};
use serde::{Deserialize, Serialize};

use crate::paths;
use crate::sysutil::{run_limited, truncate_chars};

const MAX_PHOTOS: usize = 12;
const MAX_LINE_CHARS: usize = 400;
const MAX_PHOTO_DATA_CHARS: usize = 2_600_000;

/// One captured QC photo as a base64 data URL. Only local image data URLs
/// are accepted; anything else is dropped before rendering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QcPhotoInput {
    pub label: String,
    pub data_url: String,
}

/// Structured QC report payload assembled by the desktop UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QcReportInput {
    pub role: String,
    pub role_verdict: String,
    pub device_name: String,
    pub score: u8,
    pub verdict: String,
    pub headline: String,
    pub fingerprint: String,
    pub generated_at_ms: u64,
    pub generated_label: String,
    pub battery_line: Option<String>,
    pub red_flags: Vec<String>,
    pub checklist: Vec<String>,
    pub notes: Vec<String>,
    pub photos: Vec<QcPhotoInput>,
}

/// Result returned after the QC report is written locally.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QcReportResult {
    pub path: String,
    pub bytes: usize,
    pub generated_at_ms: u64,
    pub qr_available: bool,
    pub photos_included: usize,
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn clean_line(value: &str) -> String {
    escape_html(&truncate_chars(value.trim(), MAX_LINE_CHARS))
}

fn sanitize_photo_data_url(value: &str) -> Option<&str> {
    let value = value.trim();
    let prefixes = [
        "data:image/jpeg;base64,",
        "data:image/png;base64,",
        "data:image/webp;base64,",
    ];
    let prefix = prefixes.iter().find(|prefix| value.starts_with(**prefix))?;
    let payload = &value[prefix.len()..];
    if payload.is_empty() || payload.len() > MAX_PHOTO_DATA_CHARS {
        return None;
    }
    if payload
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'='))
    {
        Some(value)
    } else {
        None
    }
}

fn role_label(role: &str) -> &str {
    match role {
        "pembeli" => "Pembeli",
        "toko" => "Toko / Seller",
        "teknisi" => "Teknisi",
        other => other,
    }
}

/// Generates a small QR SVG locally from the report summary. Returns `None`
/// when `qrencode` is unavailable or fails, so the report still exports.
pub fn qr_svg(text: &str) -> Option<String> {
    let (ok, output) = run_limited("qrencode", &["-t", "SVG", "-o", "-", "-l", "M", text], 5)?;
    if !ok {
        return None;
    }
    let start = output.find("<svg")?;
    let svg = &output[start..];
    if svg.contains("<script") {
        return None;
    }
    Some(svg.to_string())
}

fn qr_payload(input: &QcReportInput) -> String {
    let seconds = input.generated_at_ms / 1000;
    format!(
        "GOP-QC|{}|score={}|{}|{}|t={}",
        truncate_chars(input.fingerprint.trim(), 24),
        input.score,
        truncate_chars(input.verdict.trim(), 40),
        truncate_chars(input.role_verdict.trim(), 40),
        seconds
    )
}

fn render_list(items: &[String], empty: &str, class_name: &str) -> String {
    if items.is_empty() {
        return format!("<p class=\"muted\">{}</p>", escape_html(empty));
    }
    let mut html = format!("<ul class=\"{class_name}\">");
    for item in items.iter().take(40) {
        html.push_str(&format!("<li>{}</li>", clean_line(item)));
    }
    html.push_str("</ul>");
    html
}

/// Pure HTML renderer, kept separate so it can be unit tested.
pub fn render_qc_html(input: &QcReportInput, qr: Option<&str>) -> (String, usize) {
    let mut photos_html = String::new();
    let mut photos_included = 0usize;
    for photo in input.photos.iter().take(MAX_PHOTOS) {
        let Some(data_url) = sanitize_photo_data_url(&photo.data_url) else {
            continue;
        };
        photos_included += 1;
        photos_html.push_str(&format!(
            "<figure><img src=\"{}\" alt=\"{}\"><figcaption>{}</figcaption></figure>",
            data_url,
            clean_line(&photo.label),
            clean_line(&photo.label)
        ));
    }
    if photos_html.is_empty() {
        photos_html =
            "<p class=\"muted\">Tidak ada foto bukti yang dilampirkan pada laporan ini.</p>".into();
    } else {
        photos_html = format!("<div class=\"photos\">{photos_html}</div>");
    }

    let qr_html = match qr {
        Some(svg) => format!("<div class=\"qr\">{svg}<p class=\"muted small\">Scan untuk ringkasan QC</p></div>"),
        None => "<div class=\"qr\"><div class=\"qr-fallback\">QR tidak tersedia<br>(qrencode tidak terpasang)</div><p class=\"muted small\">Teks lengkap ada di laporan ini</p></div>".to_string(),
    };

    let battery = input
        .battery_line
        .as_deref()
        .map(clean_line)
        .filter(|value| !value.is_empty());
    let battery_html = battery
        .map(|line| {
            format!(
                "<section class=\"card\"><h2>Baterai &amp; charging</h2><p>{line}</p></section>"
            )
        })
        .unwrap_or_default();

    let red_flags = render_list(&input.red_flags, "Tidak ada red flag utama.", "flags");
    let checklist = render_list(&input.checklist, "Checklist tidak tersedia.", "checks");
    let notes = if input.notes.is_empty() {
        String::new()
    } else {
        format!(
            "<section class=\"card\"><h2>Catatan</h2>{}</section>",
            render_list(&input.notes, "", "notes")
        )
    };

    let html = format!(
        r#"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>GOP QC Report — {device}</title>
<style>
  :root {{ color-scheme: light; }}
  * {{ box-sizing: border-box; }}
  body {{ margin: 0; background: #f4f2ec; color: #141414; font-family: 'Inter', 'Segoe UI', system-ui, sans-serif; line-height: 1.5; }}
  .page {{ max-width: 920px; margin: 0 auto; padding: 32px 24px 48px; }}
  header {{ display: flex; flex-wrap: wrap; justify-content: space-between; gap: 16px; align-items: flex-start; border-bottom: 3px solid #141414; padding-bottom: 16px; }}
  .brand {{ font-family: ui-monospace, 'JetBrains Mono', monospace; font-weight: 700; letter-spacing: .08em; font-size: 12px; text-transform: uppercase; color: #555; }}
  h1 {{ margin: 4px 0 0; font-size: 26px; line-height: 1.2; }}
  .meta {{ font-size: 12px; color: #555; margin-top: 6px; }}
  .badge {{ display: inline-block; border: 2px solid #141414; border-radius: 999px; padding: 2px 10px; font-family: ui-monospace, monospace; font-size: 11px; font-weight: 700; text-transform: uppercase; background: #d9f26b; }}
  .grid {{ display: grid; grid-template-columns: 1.4fr 1fr; gap: 16px; margin-top: 20px; }}
  @media (max-width: 700px) {{ .grid {{ grid-template-columns: 1fr; }} }}
  .card {{ border: 2px solid #141414; border-radius: 14px; background: #fffdf8; padding: 16px 18px; box-shadow: 3px 3px 0 #141414; margin-top: 16px; }}
  .hero {{ display: flex; flex-wrap: wrap; gap: 20px; align-items: center; }}
  .score {{ font-family: ui-monospace, monospace; font-size: 56px; font-weight: 800; line-height: 1; }}
  .score small {{ font-size: 16px; color: #555; font-weight: 600; }}
  .verdict {{ font-size: 20px; font-weight: 700; margin: 0; }}
  .sub {{ font-size: 13px; color: #555; margin: 4px 0 0; }}
  h2 {{ margin: 0 0 10px; font-size: 13px; text-transform: uppercase; letter-spacing: .08em; font-family: ui-monospace, monospace; }}
  ul {{ margin: 0; padding-left: 18px; }}
  li {{ margin: 4px 0; font-size: 13px; }}
  .flags li {{ color: #8a1c1c; }}
  .muted {{ color: #666; font-size: 13px; }}
  .small {{ font-size: 11px; }}
  .qr {{ text-align: center; }}
  .qr svg {{ width: 170px; height: 170px; max-width: 100%; }}
  .qr-fallback {{ width: 150px; height: 150px; margin: 0 auto; border: 2px dashed #999; display: flex; align-items: center; justify-content: center; text-align: center; font-size: 11px; color: #666; border-radius: 8px; }}
  .fingerprint {{ font-family: ui-monospace, monospace; font-size: 12px; word-break: break-all; }}
  .photos {{ display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 12px; }}
  figure {{ margin: 0; border: 2px solid #141414; border-radius: 10px; overflow: hidden; background: #fff; }}
  figure img {{ display: block; width: 100%; height: 150px; object-fit: cover; }}
  figcaption {{ font-family: ui-monospace, monospace; font-size: 11px; padding: 6px 8px; border-top: 2px solid #141414; background: #f4f2ec; }}
  footer {{ margin-top: 24px; font-size: 11px; color: #666; border-top: 1px solid #c9c5b8; padding-top: 12px; }}
</style>
</head>
<body>
<div class="page">
  <header>
    <div>
      <div class="brand">GOP · QC Report</div>
      <h1>{device}</h1>
      <div class="meta">Mode: {role} · {generated}</div>
    </div>
    <div><span class="badge">{role_verdict}</span></div>
  </header>

  <div class="grid">
    <section class="card">
      <div class="hero">
        <div class="score">{score}<small>/100</small></div>
        <div>
          <p class="verdict">{verdict}</p>
          <p class="sub">{headline}</p>
        </div>
      </div>
      <p class="sub" style="margin-top:14px">Device fingerprint:</p>
      <p class="fingerprint" style="margin:2px 0 0">{fingerprint}</p>
    </section>
    <section class="card" style="margin-top:0">
      {qr}
    </section>
  </div>

  {battery_html}

  <section class="card">
    <h2>Red flags</h2>
    {red_flags}
  </section>

  <section class="card">
    <h2>Checklist</h2>
    {checklist}
  </section>

  <section class="card">
    <h2>Foto bukti ({photos_included})</h2>
    {photos_html}
  </section>

  {notes}

  <footer>
    Laporan dibuat lokal oleh GOP — bukan sertifikasi resmi. Foto dan data tidak diunggah.
    Verifikasi fisik, kepemilikan, dan status akun secara manual sebelum transaksi.
  </footer>
</div>
</body>
</html>"#,
        device = clean_line(&input.device_name),
        role = escape_html(role_label(&input.role)),
        generated = clean_line(&input.generated_label),
        role_verdict = clean_line(&input.role_verdict),
        score = input.score,
        verdict = clean_line(&input.verdict),
        headline = clean_line(&input.headline),
        fingerprint = clean_line(&input.fingerprint),
        qr = qr_html,
        battery_html = battery_html,
        red_flags = red_flags,
        checklist = checklist,
        photos_included = photos_included,
        photos_html = photos_html,
        notes = notes,
    );
    (html, photos_included)
}

/// Writes the instant QC HTML report under `~/GOP Reports/`.
pub fn export_qc_report(input: &QcReportInput) -> GopResult<QcReportResult> {
    let Some(reports_dir) = paths::reports_dir() else {
        return Err(GopError::Unavailable(
            "Neither GOP_DATA_DIR nor HOME is set.".into(),
        ));
    };
    if input.fingerprint.trim().is_empty() {
        return Err(GopError::InvalidInput(
            "QC report needs a device fingerprint; run the checkup first.".into(),
        ));
    }
    let qr = qr_svg(&qr_payload(input));
    let (html, photos_included) = render_qc_html(input, qr.as_deref());
    fs::create_dir_all(&reports_dir).map_err(|error| GopError::Io(error.to_string()))?;
    let stamp = input.generated_at_ms / 1000;
    let path = reports_dir.join(format!("gop-qc-{stamp}.html"));
    fs::write(&path, html.as_bytes()).map_err(|error| GopError::Io(error.to_string()))?;
    Ok(QcReportResult {
        path: path.to_string_lossy().to_string(),
        bytes: html.len(),
        generated_at_ms: input.generated_at_ms,
        qr_available: qr.is_some(),
        photos_included,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_input() -> QcReportInput {
        QcReportInput {
            role: "pembeli".into(),
            role_verdict: "Nego".into(),
            device_name: "Lenovo <ThinkPad> & Co".into(),
            score: 72,
            verdict: "Needs attention".into(),
            headline: "2 item(s) need attention.".into(),
            fingerprint: "200F83B326C1381\\0".replace("\\0", ""),
            generated_at_ms: 1_700_000_000_000,
            generated_label: "2023-11-14 22:13:20 UTC".into(),
            battery_line: Some("Health 85.1% · 179 cycles".into()),
            red_flags: vec!["Wi-Fi: signal unavailable".into()],
            checklist: vec!["[ok] Battery: 85.1% health".into()],
            notes: vec!["Read-only checkup by GOP.".into()],
            photos: vec![
                QcPhotoInput {
                    label: "Engsel".into(),
                    data_url: "data:image/jpeg;base64,AAAA".into(),
                },
                QcPhotoInput {
                    label: "Bad".into(),
                    data_url: "javascript:alert(1)".into(),
                },
            ],
        }
    }

    #[test]
    fn render_escapes_html_and_filters_photos() {
        let (html, photos) = render_qc_html(&sample_input(), None);
        assert_eq!(photos, 1);
        assert!(html.contains("Lenovo &lt;ThinkPad&gt; &amp; Co"));
        assert!(!html.contains("<ThinkPad>"));
        assert!(html.contains("data:image/jpeg;base64,AAAA"));
        assert!(!html.contains("javascript:alert"));
        assert!(html.contains("200F83B326C1381"));
        assert!(html.contains("Tidak ada foto") == false);
        assert!(html.contains("GOP · QC Report"));
    }

    #[test]
    fn render_handles_empty_red_flags_and_qr() {
        let mut input = sample_input();
        input.red_flags.clear();
        input.photos.clear();
        let (html, photos) = render_qc_html(&input, Some("<svg viewBox=\"0 0 1 1\"></svg>"));
        assert_eq!(photos, 0);
        assert!(html.contains("Tidak ada red flag utama."));
        assert!(html.contains("Tidak ada foto bukti"));
        assert!(html.contains("<svg viewBox=\"0 0 1 1\">"));
    }

    #[test]
    fn qr_payload_is_compact() {
        let payload = qr_payload(&sample_input());
        assert!(payload.starts_with("GOP-QC|200F83B326C1381|score=72|"));
        assert!(payload.contains("|t=1700000000"));
    }
}
