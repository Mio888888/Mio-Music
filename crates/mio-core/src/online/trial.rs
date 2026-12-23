//! Tells a whole song from the short clip (a few seconds of notice, a trial excerpt) some
//! sources answer with, from the first bytes of the file and its total size.
use std::{
    io::Read,
    path::Path,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

const HEAD_BYTES: u64 = 64 * 1024;
/// A clip of this many seconds or fewer is never a song when the song's length is unknown.
const NOTICE_SECONDS: f64 = 15.;

/// Whether audio of `size` bytes beginning with `head` is only a clip of a song `duration`
/// seconds long (0 when unknown).
fn is_clip(head: &[u8], size: u64, duration: u64, listed: Option<u64>) -> bool {
    match seconds(head, size) {
        Some(actual) if duration > 0 => actual * 2. < duration as f64,
        Some(actual) => actual <= NOTICE_SECONDS,
        None => !crate::audio_cache::plausible(size, duration, listed),
    }
}

/// The same question for a complete file on disk; a file that cannot be read is not a clip.
pub(crate) fn is_clip_file(path: &Path, duration: u64, listed: Option<u64>) -> bool {
    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    let Ok(size) = file.metadata().map(|meta| meta.len()) else {
        return false;
    };
    let mut head = Vec::new();
    file.take(HEAD_BYTES).read_to_end(&mut head).is_ok() && is_clip(&head, size, duration, listed)
}

/// Asks `raw` for its first bytes: an error when it does not answer with audio, or only with a
/// clip.
pub(super) fn check_address(
    raw: &str,
    duration: u64,
    listed: Option<u64>,
    cancelled: &AtomicBool,
) -> Result<(), String> {
    let url = mio_plugin::runtime_url(raw)?;
    // The headers playback sends: music CDNs refuse requests without them.
    let host = url.host_str().unwrap_or("localhost");
    let parts: Vec<_> = host.split('.').collect();
    let referer = match parts.as_slice() {
        [.., domain, top] => format!("http://{domain}.{top}"),
        _ => format!("http://{host}/"),
    };
    let response = client()
        .ok_or("无法创建音频检测客户端")?
        .get(url)
        .header("Accept-Encoding", "identity")
        .header("Range", format!("bytes=0-{}", HEAD_BYTES - 1))
        .header(
            "User-Agent",
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)",
        )
        .header("Referer", referer)
        .send()
        .map_err(|_| "在线音频连接失败或超时")?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("在线音频返回 HTTP {}", status.as_u16()));
    }
    let header = |name| {
        response
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase()
    };
    let content_type = header(reqwest::header::CONTENT_TYPE);
    if content_type.starts_with("text/")
        || content_type.contains("json")
        || content_type.contains("xml")
    {
        return Err("音源返回的不是音频".into());
    }
    let size = if status == reqwest::StatusCode::PARTIAL_CONTENT {
        header(reqwest::header::CONTENT_RANGE)
            .rsplit_once('/')
            .and_then(|(_, total)| total.parse().ok())
    } else {
        response.content_length()
    };
    let mut head = Vec::new();
    response
        .take(HEAD_BYTES)
        .read_to_end(&mut head)
        .map_err(|_| "在线音频连接失败或超时")?;
    if cancelled.load(Ordering::Relaxed) {
        return Err("解析已取消".into());
    }
    if head.is_empty() {
        return Err("在线音频为空".into());
    }
    // Without a size there is nothing to judge a stream by, unless it ended within the head.
    let size = size.or(((head.len() as u64) < HEAD_BYTES).then_some(head.len() as u64));
    if size.is_some_and(|size| is_clip(&head, size, duration, listed)) {
        return Err("音源只返回了试听片段".into());
    }
    Ok(())
}

fn client() -> Option<&'static reqwest::blocking::Client> {
    static CLIENT: OnceLock<Option<reqwest::blocking::Client>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            reqwest::blocking::Client::builder()
                .connect_timeout(Duration::from_secs(5))
                .timeout(Duration::from_secs(10))
                .redirect(reqwest::redirect::Policy::limited(5))
                .build()
                .ok()
        })
        .as_ref()
}

/// Playing time of a FLAC, MP3 or MP4 file, when its first bytes tell.
fn seconds(head: &[u8], size: u64) -> Option<f64> {
    let start = after_id3(head)?;
    let audio = &head[start..];
    let found = if audio.starts_with(b"fLaC") {
        flac_seconds(audio)
    } else if audio.get(4..8) == Some(b"ftyp") {
        mp4_seconds(audio)
    } else {
        mp3_seconds(audio, size.saturating_sub(start as u64))
    };
    found.filter(|seconds| seconds.is_finite() && *seconds > 0.)
}

/// Where the audio begins after an ID3v2 tag; `None` when that is past `head`.
fn after_id3(head: &[u8]) -> Option<usize> {
    if !head.starts_with(b"ID3") {
        return Some(0);
    }
    let size = head
        .get(6..10)?
        .iter()
        .fold(0usize, |sum, byte| sum << 7 | (byte & 0x7f) as usize);
    let footer = if head[5] & 0x10 != 0 { 10 } else { 0 };
    let start = 10 + size + footer;
    (start < head.len()).then_some(start)
}

/// From STREAMINFO, always the first metadata block.
fn flac_seconds(audio: &[u8]) -> Option<f64> {
    let info = audio.get(18..26)?;
    let bits = u64::from_be_bytes(info.try_into().ok()?);
    let rate = bits >> 44;
    let samples = bits & 0xf_ffff_ffff;
    (rate > 0 && samples > 0).then(|| samples as f64 / rate as f64)
}

/// From the movie header; absent when the index is stored after the audio.
fn mp4_seconds(audio: &[u8]) -> Option<f64> {
    let at = audio.windows(4).position(|name| name == b"mvhd")? + 4;
    let u32_at = |offset: usize| {
        let bytes = audio.get(at + offset..at + offset + 4)?;
        Some(u32::from_be_bytes(bytes.try_into().ok()?))
    };
    let (scale, length) = if *audio.get(at)? == 1 {
        let (high, low) = (u32_at(24)?, u32_at(28)?);
        (u32_at(20)?, u64::from(high) << 32 | u64::from(low))
    } else {
        (u32_at(12)?, u64::from(u32_at(16)?))
    };
    (scale > 0).then(|| length as f64 / f64::from(scale))
}

/// From the Xing/Info frame count, else from the bit rate of the first frame.
fn mp3_seconds(audio: &[u8], size: u64) -> Option<f64> {
    const V1: [u32; 14] = [
        32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ];
    const V2: [u32; 14] = [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
    struct Frame {
        length: usize,
        kbps: u32,
        rate: u32,
        samples: u32,
        side: usize,
    }
    let frame = |at: usize| -> Option<Frame> {
        let h = audio.get(at..at + 4)?;
        // Layer III only.
        if h[0] != 0xff || h[1] & 0xe0 != 0xe0 || h[1] >> 1 & 3 != 1 {
            return None;
        }
        let version = h[1] >> 3 & 3;
        let index = (h[2] >> 4) as usize;
        let rate = *[44100, 48000, 32000].get((h[2] >> 2 & 3) as usize)?;
        let mono = h[3] >> 6 == 3;
        let (table, rate, samples, side) = match version {
            3 => (&V1, rate, 1152, if mono { 17 } else { 32 }),
            2 => (&V2, rate / 2, 576, if mono { 9 } else { 17 }),
            0 => (&V2, rate / 4, 576, if mono { 9 } else { 17 }),
            _ => return None,
        };
        let kbps = *table.get(index.checked_sub(1)?)?;
        let padding = u32::from(h[2] >> 1 & 1);
        Some(Frame {
            length: (samples / 8 * kbps * 1000 / rate + padding) as usize,
            kbps,
            rate,
            samples,
            side,
        })
    };
    // Two frames in a row, so that stray sync bits are not taken for a header.
    let (at, first) = (0..audio.len().min(8192)).find_map(|at| {
        let first = frame(at)?;
        frame(at + first.length)?;
        Some((at, first))
    })?;
    let tag = at + 4 + first.side;
    if matches!(audio.get(tag..tag + 4), Some(b"Xing" | b"Info"))
        && audio.get(tag + 7).is_some_and(|flags| flags & 1 != 0)
    {
        let frames = u32::from_be_bytes(audio.get(tag + 8..tag + 12)?.try_into().ok()?);
        if frames > 0 {
            return Some(f64::from(frames) * f64::from(first.samples) / f64::from(first.rate));
        }
    }
    Some(size as f64 * 8. / (f64::from(first.kbps) * 1000.))
}
