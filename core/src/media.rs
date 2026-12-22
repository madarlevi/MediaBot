//! ffprobe wrapper.
use crate::{Error, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub container: String,
    pub duration: Option<f64>,
    pub bitrate: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub audio_channels: Option<u32>,
    pub audio_languages: Vec<String>,
    pub subtitle_languages: Vec<String>,
}
impl MediaInfo {
    /// 1080p etc. from the frame size; width counts too because of cropped widescreen.
    pub fn video_format(&self) -> Option<String> {
        let (w, h) = (self.width?, self.height?);
        [
            (3000, 1700, "2160p"),
            (2200, 1300, "1440p"),
            (1800, 1000, "1080p"),
            (1200, 700, "720p"),
            (0, 560, "576p"),
            (0, 0, "480p"),
        ]
        .iter()
        .find(|(mw, mh, _)| (*mw > 0 && w >= *mw) || h >= *mh)
        .map(|x| x.2.to_string())
    }
}

impl MediaInfo {
    /// "5.1" and the like, as in release names.
    pub fn channel_layout(&self) -> Option<String> {
        Some(match self.audio_channels? {
            0 => return None,
            1 => "1.0".into(),
            2 => "2.0".into(),
            n => format!("{}.1", n - 1),
        })
    }
    /// Languages of the sound tracks as in release names, e.g. "HUN.ENG"; unknown ones are left out.
    pub fn audio_tags(&self) -> String {
        let mut v: Vec<String> = vec![];
        for l in &self.audio_languages {
            let l = l.to_uppercase();
            if l != "UND" && !l.is_empty() && !v.contains(&l) {
                v.push(l)
            }
        }
        v.join(".")
    }
}

pub fn parse(json: &str) -> Result<MediaInfo> {
    let v: serde_json::Value = serde_json::from_str(json)?;
    let num = |x: &serde_json::Value| x.as_str().and_then(|s| s.parse::<f64>().ok());
    let mut m = MediaInfo {
        container: v["format"]["format_name"].as_str().unwrap_or("").into(),
        duration: num(&v["format"]["duration"]),
        bitrate: num(&v["format"]["bit_rate"]).map(|b| b as u64),
        ..Default::default()
    };
    for s in v["streams"].as_array().into_iter().flatten() {
        let codec = s["codec_name"].as_str().map(String::from);
        let lang = s["tags"]["language"].as_str().unwrap_or("und").to_string();
        match s["codec_type"].as_str() {
            Some("video") if m.video_codec.is_none() && s["disposition"]["attached_pic"] != 1 => {
                m.video_codec = codec;
                m.width = s["width"].as_u64().map(|x| x as u32);
                m.height = s["height"].as_u64().map(|x| x as u32);
                m.fps = s["avg_frame_rate"]
                    .as_str()
                    .and_then(|r| r.split_once('/'))
                    .and_then(|(a, b)| Some(a.parse::<f64>().ok()? / b.parse::<f64>().ok().filter(|b| *b > 0.0)?));
            }
            Some("audio") => {
                if m.audio_codec.is_none() {
                    m.audio_codec = codec;
                    m.audio_channels = s["channels"].as_u64().map(|x| x as u32);
                }
                m.audio_languages.push(lang);
            }
            Some("subtitle") => m.subtitle_languages.push(lang),
            _ => {}
        }
    }
    Ok(m)
}

fn command(exe: &Path) -> tokio::process::Command {
    #[allow(unused_mut)]
    let mut c = tokio::process::Command::new(exe);
    #[cfg(windows)]
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    c.kill_on_drop(true);
    c
}
pub async fn probe(exe: Option<&str>, file: &Path) -> Result<MediaInfo> {
    let exe = PathBuf::from(exe.filter(|s| !s.is_empty()).unwrap_or("ffprobe"));
    let out = command(&exe)
        .args(["-v", "error", "-print_format", "json", "-show_format", "-show_streams"])
        .arg(file)
        .output();
    let out = tokio::time::timeout(std::time::Duration::from_secs(30), out)
        .await
        .map_err(|_| Error::Other("ffprobe timed out".into()))?
        .map_err(
            |e| if e.kind() == std::io::ErrorKind::NotFound { Error::NotConfigured("ffprobe") } else { e.into() },
        )?;
    if !out.status.success() {
        return Err(Error::Other(format!("ffprobe: {}", String::from_utf8_lossy(&out.stderr).trim())));
    }
    parse(&String::from_utf8_lossy(&out.stdout))
}
pub async fn version(exe: Option<&str>) -> Result<String> {
    let exe = PathBuf::from(exe.filter(|s| !s.is_empty()).unwrap_or("ffprobe"));
    let out = command(&exe).arg("-version").output().await.map_err(|_| Error::NotConfigured("ffprobe"))?;
    Ok(String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or("").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_ffprobe_json() {
        let m = parse(r#"{"streams":[{"codec_type":"video","codec_name":"hevc","width":1920,"height":800,"avg_frame_rate":"24000/1001"},
            {"codec_type":"audio","codec_name":"ac3","channels":6,"tags":{"language":"hun"}},{"codec_type":"subtitle","tags":{"language":"eng"}}],
            "format":{"format_name":"matroska,webm","duration":"12.5","bit_rate":"1000"}}"#).unwrap();
        assert_eq!(
            (m.video_format().as_deref(), m.audio_languages[0].as_str(), m.subtitle_languages.len()),
            (Some("1080p"), "hun", 1)
        );
        assert_eq!((m.channel_layout().as_deref(), m.audio_tags().as_str()), (Some("5.1"), "HUN"));
        assert!((m.fps.unwrap() - 23.976).abs() < 0.01);
    }
}
