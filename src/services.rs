use crate::components::Pack;
use crate::config::{Config, Keys};
use crate::i18n::tr;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};
type Outcome = Result<String, String>;

fn agent() -> ureq::Agent {
    let builder = ureq::Agent::config_builder();
    #[cfg(not(target_os = "linux"))]
    let builder = builder.tls_config(
        ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::NativeTls)
            .build(),
    );
    builder
        .timeout_global(Some(Duration::from_secs(55)))
        .max_redirects(0)
        .build()
        .into()
}
fn response(res: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, String> {
    let mut res = res.map_err(|e| match e {
        ureq::Error::StatusCode(n) => {
            tr("HTTP {n}. Check the URL, quota and API key.").replace("{n}", &n.to_string())
        }
        _ => tr("Connection failed. Check the URL and network.").into(),
    })?;
    res.body_mut()
        .read_json()
        .map_err(|_| tr("Unexpected response from the service.").into())
}
fn endpoint_allowed(s: &str) -> bool {
    s.starts_with("https://")
        || s.strip_prefix("http://").is_some_and(|s| {
            let host = s.split('/').next().unwrap_or_default();
            let (h, p) = host.split_once(':').unwrap_or((host, "80"));
            matches!(h, "localhost" | "127.0.0.1") && p.parse::<u16>().is_ok()
        })
}
pub const OFFLINE_ERROR: &str = "Install the offline models or choose another service.";
const OCR_LANGS: [&str; 3] = ["chi_sim+eng", "chi_sim", "eng"];

fn translator(lang: &str) -> Option<Command> {
    if let Some(mut cmd) = Pack::Translation.command() {
        cmd.arg(lang);
        return Some(cmd);
    }
    let models = std::env::var_os("GLINT_MODELS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| crate::config::root().join("models"));
    let pair = if lang == "zh" { "en_zh" } else { "zh_en" };
    let folder = models.join(format!("translate-{pair}-1_9"));
    if !folder.join("model/model.bin").is_file() || !folder.join("sentencepiece.model").is_file() {
        return None;
    }
    let py = std::env::var_os("GLINT_PYTHON").unwrap_or_else(|| {
        if cfg!(windows) {
            "python".into()
        } else {
            "python3".into()
        }
    });
    let mut cmd = Command::new(py);
    cmd.env("GLINT_MODELS", models)
        .args(["-c", include_str!("../scripts/translate.py"), lang]);
    Some(cmd)
}

fn probe(mut command: Command) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}
pub fn translation_ready() -> bool {
    ["en", "zh"]
        .iter()
        .all(|lang| translator(lang).is_some_and(probe))
}

fn tesseract() -> Command {
    Command::new(std::env::var_os("GLINT_TESSERACT").unwrap_or_else(|| "tesseract".into()))
}

#[cfg(target_os = "macos")]
fn vision() -> Option<Command> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let helper = dir.join("glint-vision");
    (dir.ends_with("Contents/MacOS")
        && helper.is_file()
        && std::env::var_os("GLINT_TESSERACT").is_none())
    .then(|| Command::new(helper))
}

pub fn ocr_ready(index: usize) -> bool {
    #[cfg(target_os = "macos")]
    if vision().is_some() {
        return true;
    }
    let langs = OCR_LANGS[index];
    if let Some(mut cmd) = Pack::Ocr.command() {
        cmd.args([langs, "--check"]);
        return probe(cmd);
    }
    let mut cmd = tesseract();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.arg("--list-langs").output().is_ok_and(|out| {
        let data = String::from_utf8_lossy(&out.stdout);
        out.status.success()
            && langs
                .split('+')
                .all(|l| data.lines().any(|s| s.trim() == l))
    })
}

pub fn translate(c: &Config, k: &Keys, text: &str) -> Outcome {
    if text.trim().is_empty() {
        return Err(tr("Enter some text first.").into());
    }
    if text.chars().count() > 10000 {
        return Err(tr("Translate up to 10,000 characters at a time.").into());
    }
    let lang = c.target_for(text);
    let i = c.provider;
    let url = c.urls[i].trim();
    let model = c.models[i].trim();
    let key = k.translation[i].trim();
    if i == 0 {
        if !matches!(lang, "en" | "zh") {
            return Err(tr("Offline mode supports English and Chinese only.").into());
        }
        let cmd = translator(lang).ok_or_else(|| tr(OFFLINE_ERROR))?;
        return worker(cmd, Some(text.as_bytes()), tr(OFFLINE_ERROR));
    }
    if i > 1 && !endpoint_allowed(url) {
        return Err(tr("Use HTTPS or a loopback address.").into());
    }
    let api = agent();
    let prompt=format!("Translate the following text into {lang}. Output only the translation, preserving formatting.");
    let (res, path) = match i {
        1 => {
            if key.is_empty() {
                return Err(tr("Add a DeepL API key in settings.").into());
            }
            let endpoint = if key.ends_with(":fx") {
                "https://api-free.deepl.com/v2/translate"
            } else {
                "https://api.deepl.com/v2/translate"
            };
            (
                api.post(endpoint)
                    .header("Authorization", format!("DeepL-Auth-Key {key}"))
                    .send_json(json!({"text":[text],"target_lang":lang.to_uppercase()})),
                "/translations/0/text",
            )
        }
        2 => (
            api.post(url).send_json(
                json!({"q":text,"source":"auto","target":lang,"format":"text","api_key":key}),
            ),
            "/translatedText",
        ),
        3 => (
            api.post(url)
                .send_json(json!({"model":model,"system":prompt,"prompt":text,"stream":false})),
            "/response",
        ),
        _ => {
            let mut req = api.post(url);
            if !key.is_empty() {
                req = req.header("Authorization", format!("Bearer {key}"));
            }
            (req.send_json(json!({"model":model,"messages":[{"role":"system","content":prompt},{"role":"user","content":text}]})),"/choices/0/message/content")
        }
    };
    response(res)?
        .pointer(path)
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| tr("No translation returned. Check the endpoint.").into())
}
fn worker(mut command: Command, input: Option<&[u8]>, err: &str) -> Outcome {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| err)?;
    if let Some(input) = input {
        let _ = child.stdin.take().unwrap().write_all(input);
    }
    let result = child.wait_with_output().map_err(|_| err)?;
    if !result.status.success() {
        return Err(err.into());
    }
    let text = String::from_utf8_lossy(&result.stdout).trim().to_owned();
    if text.is_empty() {
        return Err(tr("No text found. Zoom in or select a smaller area.").into());
    }
    Ok(text)
}
fn enlarged(gray: &image::GrayImage) -> Option<Vec<u8>> {
    let (w, h) = gray.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let dark = gray
        .as_raw()
        .iter()
        .step_by(8)
        .map(|x| *x as u64)
        .sum::<u64>()
        * 8
        < 116 * gray.len() as u64;
    let mut rows = Vec::new();
    let mut run = 0;
    for row in gray
        .as_raw()
        .chunks_exact(w as usize)
        .chain(std::iter::once(&[][..]))
    {
        let count = row
            .iter()
            .filter(|&&v| if dark { v > 165 } else { v < 110 })
            .count();
        if count >= 2 {
            run += 1
        } else {
            if run >= 5 {
                rows.push(run);
            }
            run = 0;
        }
    }
    rows.sort_unstable();
    let factor = match rows.get(rows.len() / 2)? {
        5..=10 => 3,
        11..=17 => 2,
        _ => return None,
    };
    let mut up = image::imageops::resize(
        gray,
        w * factor,
        h * factor,
        image::imageops::FilterType::CatmullRom,
    );
    if dark {
        image::imageops::invert(&mut up);
    }
    let mut pgm = format!("P5\n{} {}\n255\n", up.width(), up.height()).into_bytes();
    pgm.extend_from_slice(up.as_raw());
    Some(pgm)
}

pub fn ocr(c: &Config, k: &Keys, file: &Path) -> Outcome {
    if !c.cloud {
        let langs = OCR_LANGS[c.ocr_lang];
        #[cfg(target_os = "macos")]
        if let Some(mut cmd) = vision() {
            cmd.arg(langs).arg(file);
            return worker(cmd, None, tr("Could not read the screenshot."));
        }
        // Desktop text is often 12–16 pixels high. Improve small glyphs without
        // decoding or scaling very large inputs in the resident process.
        let mut input = None;
        if image::image_dimensions(file)
            .is_ok_and(|(w, h)| w <= 2400 && h <= 1500 && w * h <= 1_500_000)
        {
            if let Ok(bitmap) = image::open(file) {
                input = enlarged(&bitmap.into_luma8());
            }
        }
        let engine = if let Some(mut cmd) = Pack::Ocr.command() {
            cmd.arg(langs).arg(if input.is_some() {
                Path::new("-")
            } else {
                file
            });
            cmd
        } else {
            let mut engine = tesseract();
            engine
                .arg(if input.is_some() {
                    Path::new("stdin")
                } else {
                    file
                })
                .args(["stdout", "-l", langs, "--psm", "6"])
                .env("OMP_THREAD_LIMIT", "2");
            engine
        };
        return worker(
            engine,
            input.as_deref(),
            tr("Check Tesseract and its language packs."),
        );
    }
    if k.ocr.trim().is_empty() {
        return Err(tr("Add an OCR.Space key in settings.").into());
    }
    let data = std::fs::read(file).map_err(|_| tr("Could not read the screenshot."))?;
    if data.len() > 5_000_000 {
        return Err(tr("Over 5 MB. Select a smaller area.").into());
    }
    let mime = if data.starts_with(b"\x89PNG") {
        "image/png"
    } else {
        "image/jpeg"
    };
    let buf = format!("data:{mime};base64,{}", STANDARD.encode(data));
    let language = ["auto", "chs", "eng"][c.ocr_lang];
    let res = response(
        agent()
            .post("https://api.ocr.space/parse/image")
            .header("apikey", k.ocr.trim())
            .send_form([
                ("base64Image", buf.as_str()),
                ("language", language),
                ("OCREngine", if language == "auto" { "2" } else { "1" }),
            ]),
    )?;
    res.pointer("/ParsedResults/0/ParsedText")
        .and_then(|s| s.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().into())
        .ok_or_else(|| tr("No text returned. Check the API key, image size and language.").into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recognizer_preserves_large_type() {
        let mut gray = image::GrayImage::from_pixel(200, 70, image::Luma([255]));
        for y in 10..35 {
            for x in 10..25 {
                gray.put_pixel(x, y, image::Luma([0]));
            }
        }
        assert!(enlarged(&gray).is_none());
        let small = image::imageops::resize(&gray, 100, 35, image::imageops::FilterType::Triangle);
        assert!(enlarged(&small).is_some());
    }
    #[test]
    fn endpoint() {
        assert!(endpoint_allowed("http://127.0.0.1:5000/translate"));
        assert!(!endpoint_allowed("http://localhost:999@evil.example"));
        assert!(!endpoint_allowed("http://example.org"));
    }
    #[test]
    fn offline_rejects_unsupported() {
        let c = Config {
            target: 3,
            ..Default::default()
        };
        assert!(translate(&c, &Keys::default(), "abc").is_err());
    }
    #[test]
    fn service_formats() {
        use std::io::{BufRead, BufReader, Read};
        for (provider, reply) in [
            (2, r#"{"translatedText":"你好"}"#),
            (3, r#"{"response":"你好"}"#),
            (4, r#"{"choices":[{"message":{"content":"你好"}}]}"#),
        ] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let mut cfg = Config {
                provider,
                ..Default::default()
            };
            cfg.urls[provider] = format!("http://{}/", listener.local_addr().unwrap());
            let server = std::thread::spawn(move || {
                let (mut s, _) = listener.accept().unwrap();
                // Headers and body can arrive in different TCP reads. Closing
                // with unread request bytes can reset the mock connection.
                s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                let mut reader = BufReader::new(&mut s);
                let mut length = None;
                for line in reader.by_ref().lines() {
                    let line = line.unwrap();
                    if line.is_empty() {
                        break;
                    }
                    if let Some((name, value)) = line.split_once(':') {
                        if name.eq_ignore_ascii_case("content-length") {
                            length = Some(value.trim().parse::<usize>().unwrap());
                        }
                    }
                }
                let mut body = vec![0; length.unwrap()];
                reader.read_exact(&mut body).unwrap();
                assert!(serde_json::from_slice::<Value>(&body).unwrap().is_object());
                write!(s,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",reply.len(),reply).unwrap();
            });
            let result = translate(&cfg, &Keys::default(), "hello");
            server.join().unwrap();
            assert_eq!(result.unwrap(), "你好");
        }
    }
}
