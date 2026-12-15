//! H.264 video in an MP4 or MOV file, decoded on a thread of its own into frames that are at
//! most `MAX_WIDTH` wide, paced by the file's frame rate. H.264 is what MP4 and MOV wallpapers
//! almost always carry; the decoder is OpenH264, built from its source with the application.
use openh264::{
    OpenH264API,
    decoder::{Decoder, DecoderConfig, Flush},
    formats::YUVSource,
};
use std::{
    io::BufReader,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, SyncSender, TryRecvError, sync_channel},
    },
    time::{Duration, Instant},
};

/// Frames are scaled down by whole factors until they are no wider than this.
const MAX_WIDTH: usize = 1280;
/// A video that is not smooth at this rate is shown at this rate.
const MAX_FPS: f64 = 30.;

/// One frame, BGRA as the renderer wants it.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

pub enum Event {
    Frame(Frame),
    /// The file ended and is not looping.
    Ended,
    /// The file cannot be played.
    Failed,
}

pub struct Video {
    events: Receiver<Event>,
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
}

impl Video {
    pub fn open(path: PathBuf, looping: bool) -> Self {
        let (sender, events) = sync_channel(2);
        let stop = Arc::new(AtomicBool::new(false));
        let paused = Arc::new(AtomicBool::new(false));
        let (thread_stop, thread_paused) = (stop.clone(), paused.clone());
        let spawned = std::thread::Builder::new()
            .name("mio-backdrop-video".into())
            .spawn(move || {
                let result = run(&path, looping, &sender, &thread_stop, &thread_paused);
                if result.is_err() {
                    let _ = sender.send(Event::Failed);
                }
            });
        if spawned.is_err() {
            stop.store(true, Ordering::Relaxed);
        }
        Self {
            events,
            stop,
            paused,
        }
    }
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
    }
    /// The newest frame that is ready, or the end or failure of the video.
    pub fn poll(&self) -> Option<Event> {
        let mut latest = None;
        loop {
            match self.events.try_recv() {
                Ok(Event::Frame(frame)) => latest = Some(Event::Frame(frame)),
                Ok(other) => return Some(other),
                Err(TryRecvError::Empty) => return latest,
                Err(TryRecvError::Disconnected) => {
                    return latest.or(Some(Event::Failed));
                }
            }
        }
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn run(
    path: &std::path::Path,
    looping: bool,
    sender: &SyncSender<Event>,
    stop: &AtomicBool,
    paused: &AtomicBool,
) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let size = file.metadata().map_err(|e| e.to_string())?.len();
    let mut mp4 =
        mp4::Mp4Reader::read_header(BufReader::new(file), size).map_err(|e| e.to_string())?;
    let (track_id, count, fps, length_size, parameters) = {
        let (id, track) = mp4
            .tracks()
            .iter()
            .find(|(_, t)| t.media_type().ok() == Some(mp4::MediaType::H264))
            .ok_or("no H.264 video track")?;
        let avc = track
            .trak
            .mdia
            .minf
            .stbl
            .stsd
            .avc1
            .as_ref()
            .ok_or("no avc configuration")?;
        let mut parameters = Vec::new();
        for set in avc
            .avcc
            .sequence_parameter_sets
            .iter()
            .chain(&avc.avcc.picture_parameter_sets)
        {
            parameters.extend_from_slice(&[0, 0, 0, 1]);
            parameters.extend_from_slice(&set.bytes);
        }
        (
            *id,
            track.sample_count(),
            track.frame_rate().clamp(1., 240.),
            usize::from(avc.avcc.length_size_minus_one) + 1,
            parameters,
        )
    };
    let step = (fps / MAX_FPS).ceil().max(1.) as u32;
    let interval = Duration::from_secs_f64(f64::from(step) / fps);
    let mut annexb = Vec::new();
    loop {
        // Each pass starts a fresh stream from the parameter sets. Frames are not flushed after
        // every access unit: the decoder holds back what the reordering of B-frames needs.
        let mut decoder = Decoder::with_api_config(
            OpenH264API::from_source(),
            DecoderConfig::new().flush_after_decode(Flush::NoFlush),
        )
        .map_err(|e| e.to_string())?;
        decoder.decode(&parameters).ok();
        let mut next = Instant::now();
        let mut shown = 0u32;
        for sample_id in 1..=count {
            while paused.load(Ordering::Relaxed) && !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(100));
                next = Instant::now();
            }
            if stop.load(Ordering::Relaxed) {
                return Ok(());
            }
            let Some(sample) = mp4
                .read_sample(track_id, sample_id)
                .map_err(|e| e.to_string())?
            else {
                continue;
            };
            annexb.clear();
            let mut rest = &sample.bytes[..];
            while rest.len() > length_size {
                let (prefix, tail) = rest.split_at(length_size);
                let length = prefix.iter().fold(0usize, |n, b| n << 8 | usize::from(*b));
                if length == 0 || length > tail.len() {
                    break;
                }
                annexb.extend_from_slice(&[0, 0, 0, 1]);
                annexb.extend_from_slice(&tail[..length]);
                rest = &tail[length..];
            }
            let Ok(Some(yuv)) = decoder.decode(&annexb) else {
                continue;
            };
            shown += 1;
            // Frames beyond the rate limit are decoded and dropped.
            if (shown - 1) % step != 0 {
                continue;
            }
            let frame = scaled(&yuv);
            let now = Instant::now();
            if next > now {
                std::thread::sleep(next - now);
            }
            next = next.max(now) + interval;
            // A reader that has not taken the last one loses this one rather than the thread
            // waiting on it.
            let _ = sender.try_send(Event::Frame(frame));
        }
        if !looping {
            let _ = sender.send(Event::Ended);
            return Ok(());
        }
    }
}

/// The picture as BGRA, scaled down by a whole factor to fit `MAX_WIDTH`: each pixel is the
/// average of a block of luma samples with the chroma at its middle (limited-range BT.601, as
/// OpenH264's own conversion), so no full-size RGB picture is ever made.
fn scaled(yuv: &openh264::decoder::DecodedYUV<'_>) -> Frame {
    let (width, height) = yuv.dimensions();
    let (y_stride, u_stride, v_stride) = yuv.strides();
    let (luma, blue, red) = (yuv.y(), yuv.u(), yuv.v());
    let factor = width.div_ceil(MAX_WIDTH).max(1);
    let (out_w, out_h) = (width / factor, height / factor);
    let mut bgra = vec![0u8; out_w * out_h * 4];
    let area = (factor * factor) as u32;
    for y in 0..out_h {
        let top = y * factor;
        let chroma_row = ((top + factor / 2) / 2).min(height / 2 - 1);
        for x in 0..out_w {
            let left = x * factor;
            let mut sum = 0u32;
            for dy in 0..factor {
                let row = (top + dy) * y_stride + left;
                sum += luma[row..row + factor]
                    .iter()
                    .map(|v| u32::from(*v))
                    .sum::<u32>();
            }
            let chroma_column = ((left + factor / 2) / 2).min(width / 2 - 1);
            let c = (sum / area) as i32 - 16;
            let d = i32::from(blue[chroma_row * u_stride + chroma_column]) - 128;
            let e = i32::from(red[chroma_row * v_stride + chroma_column]) - 128;
            let out = (y * out_w + x) * 4;
            bgra[out] = ((298 * c + 516 * d + 128) >> 8).clamp(0, 255) as u8;
            bgra[out + 1] = ((298 * c - 100 * d - 208 * e + 128) >> 8).clamp(0, 255) as u8;
            bgra[out + 2] = ((298 * c + 409 * e + 128) >> 8).clamp(0, 255) as u8;
            bgra[out + 3] = 255;
        }
    }
    Frame {
        width: out_w as u32,
        height: out_h as u32,
        bgra,
    }
}
