use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, SampleFormat, Stream, StreamConfig};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const TARGET_SAMPLE_RATE: u32 = 48_000;
const TARGET_CHANNELS: u16 = 2;
const MAX_BUFFER_SAMPLES: usize = (TARGET_SAMPLE_RATE as usize) * (TARGET_CHANNELS as usize);

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AudioMode {
    #[default]
    None,
    System,
    Mic,
    Both,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioInputDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

fn device_display_name(device: &Device) -> String {
    device
        .description()
        .map(|desc| desc.name().to_string())
        .unwrap_or_else(|_| "Unknown Audio Device".to_string())
}

fn is_loopback_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("blackhole")
        || lower.contains("loopback")
        || lower.contains("soundflower")
        || lower.contains("monitor of")
        || lower.ends_with(".monitor")
}

pub fn list_mic_devices() -> Vec<AudioInputDevice> {
    let host = cpal::default_host();
    let default_name = host.default_input_device().map(|d| device_display_name(&d));
    let Ok(devices) = host.input_devices() else {
        return Vec::new();
    };

    let mut result = Vec::new();
    for device in devices {
        let name = device_display_name(&device);
        if is_loopback_name(&name) {
            continue;
        }
        let is_default = default_name.as_deref() == Some(name.as_str());
        result.push(AudioInputDevice {
            id: name.clone(),
            name,
            is_default,
        });
    }
    result
}

fn find_mic_device(preferred_name: Option<&str>) -> Result<Device, String> {
    let host = cpal::default_host();
    if let Some(target) = preferred_name.filter(|s| !s.trim().is_empty())
        && let Ok(devices) = host.input_devices()
    {
        for device in devices {
            if device_display_name(&device) == target {
                return Ok(device);
            }
        }
    }
    host.default_input_device()
        .ok_or_else(|| "No microphone input device found".to_string())
}

fn find_system_audio_device() -> Result<(Device, bool), String> {
    let host = cpal::default_host();

    #[cfg(target_os = "windows")]
    {
        if let Some(output) = host.default_output_device() {
            return Ok((output, true));
        }
    }

    if let Ok(devices) = host.input_devices() {
        for device in devices {
            let name = device_display_name(&device);
            if is_loopback_name(&name) {
                return Ok((device, false));
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        Err(
            "macOS system audio capture requires a virtual loopback input device (such as BlackHole 2ch)."
                .to_string(),
        )
    }

    #[cfg(not(target_os = "macos"))]
    {
        Err("No system audio loopback device was found on this system.".to_string())
    }
}

fn resample_interleaved_to_stereo_48k(
    input: &[f32],
    src_channels: usize,
    src_rate: u32,
) -> Vec<f32> {
    if input.is_empty() || src_channels == 0 || src_rate == 0 {
        return Vec::new();
    }
    let src_frames = input.len() / src_channels;
    if src_frames == 0 {
        return Vec::new();
    }
    let dst_frames = ((src_frames as u64 * u64::from(TARGET_SAMPLE_RATE)) / u64::from(src_rate))
        .max(1) as usize;
    let mut out = Vec::with_capacity(dst_frames * 2);

    for frame_idx in 0..dst_frames {
        let pos = if dst_frames > 1 && src_frames > 1 {
            (frame_idx as f64) * ((src_frames - 1) as f64) / ((dst_frames - 1) as f64)
        } else {
            0.0
        };
        let idx0 = (pos.floor() as usize).min(src_frames - 1);
        let idx1 = (idx0 + 1).min(src_frames - 1);
        let frac = (pos - idx0 as f64) as f32;
        let base0 = idx0 * src_channels;
        let base1 = idx1 * src_channels;
        let l0 = input[base0];
        let l1 = input[base1];
        let r0 = if src_channels > 1 { input[base0 + 1] } else { l0 };
        let r1 = if src_channels > 1 { input[base1 + 1] } else { l1 };
        out.push(l0 + (l1 - l0) * frac);
        out.push(r0 + (r1 - r0) * frac);
    }
    out
}

fn push_ring_samples(buf: &mut VecDeque<f32>, samples: &[f32]) {
    buf.extend(samples.iter().copied());
    if buf.len() > MAX_BUFFER_SAMPLES {
        let overflow = buf.len() - MAX_BUFFER_SAMPLES;
        let aligned_overflow = overflow - (overflow % usize::from(TARGET_CHANNELS));
        buf.drain(..aligned_overflow);
    }
}

fn take_aligned_samples(buf: &mut VecDeque<f32>, needed_samples: usize) -> Vec<f32> {
    let available = buf.len().min(needed_samples);
    let mut out = Vec::with_capacity(needed_samples);
    out.extend(buf.drain(..available));
    out.resize(needed_samples, 0.0);
    out
}

fn build_capture_stream(
    device: &Device,
    use_output_config: bool,
    sink: Arc<Mutex<VecDeque<f32>>>,
    paused: Arc<AtomicBool>,
) -> Result<Stream, String> {
    let supported = if use_output_config {
        device.default_output_config()
    } else {
        device.default_input_config()
    }
    .map_err(|err| format!("Failed to read audio device config: {err}"))?;
    let sample_format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let channels = config.channels as usize;
    let sample_rate = config.sample_rate;

    let push_floats = move |floats: Vec<f32>| {
        if paused.load(Ordering::Relaxed) {
            return;
        }
        let converted = resample_interleaved_to_stereo_48k(&floats, channels, sample_rate);
        if let Ok(mut guard) = sink.lock() {
            push_ring_samples(&mut guard, &converted);
        }
    };

    let err_fn = |_err| {};
    let stream = match sample_format {
        SampleFormat::F32 => device.build_input_stream(
            config,
            move |data: &[f32], _| push_floats(data.to_vec()),
            err_fn,
            None,
        ),
        SampleFormat::I16 => device.build_input_stream(
            config,
            move |data: &[i16], _| {
                let floats = data.iter().map(|&s| f32::from(s) / 32768.0).collect();
                push_floats(floats);
            },
            err_fn,
            None,
        ),
        SampleFormat::U16 => device.build_input_stream(
            config,
            move |data: &[u16], _| {
                let floats = data
                    .iter()
                    .map(|&s| (f32::from(s) - 32768.0) / 32768.0)
                    .collect();
                push_floats(floats);
            },
            err_fn,
            None,
        ),
        other => {
            return Err(format!("Unsupported audio sample format: {other:?}"));
        }
    }
    .map_err(|err| format!("Failed to open audio input stream: {err}"))?;

    stream
        .play()
        .map_err(|err| format!("Failed to start audio capture stream: {err}"))?;
    Ok(stream)
}

pub fn mix_stereo_samples(a: &[f32], b: &[f32], muted: bool) -> Vec<i16> {
    let len = a.len().max(b.len());
    let mut out = Vec::with_capacity(len);
    for idx in 0..len {
        if muted {
            out.push(0);
            continue;
        }
        let sa = a.get(idx).copied().unwrap_or(0.0);
        let sb = b.get(idx).copied().unwrap_or(0.0);
        let mixed = (sa + sb).clamp(-1.0, 1.0);
        out.push((mixed * 32767.0).round() as i16);
    }
    out
}

pub fn write_wav_header<W: Write>(writer: &mut W, data_bytes: u32) -> std::io::Result<()> {
    let byte_rate = TARGET_SAMPLE_RATE * u32::from(TARGET_CHANNELS) * 2;
    let block_align = TARGET_CHANNELS * 2;
    let riff_size = 36u32.saturating_add(data_bytes);

    writer.write_all(b"RIFF")?;
    writer.write_all(&riff_size.to_le_bytes())?;
    writer.write_all(b"WAVE")?;
    writer.write_all(b"fmt ")?;
    writer.write_all(&16u32.to_le_bytes())?;
    writer.write_all(&1u16.to_le_bytes())?;
    writer.write_all(&TARGET_CHANNELS.to_le_bytes())?;
    writer.write_all(&TARGET_SAMPLE_RATE.to_le_bytes())?;
    writer.write_all(&byte_rate.to_le_bytes())?;
    writer.write_all(&block_align.to_le_bytes())?;
    writer.write_all(&16u16.to_le_bytes())?;
    writer.write_all(b"data")?;
    writer.write_all(&data_bytes.to_le_bytes())?;
    Ok(())
}

pub struct AudioRecorderHandle {
    wav_path: PathBuf,
    stop_flag: Arc<AtomicBool>,
    streams: Vec<Stream>,
    writer_thread: Option<JoinHandle<Result<u32, String>>>,
}

impl AudioRecorderHandle {
    pub fn start(
        wav_path: PathBuf,
        mode: AudioMode,
        mic_device: Option<&str>,
        paused: Arc<AtomicBool>,
        muted: Arc<AtomicBool>,
    ) -> Result<Self, String> {
        let mic_buf = Arc::new(Mutex::new(VecDeque::<f32>::new()));
        let sys_buf = Arc::new(Mutex::new(VecDeque::<f32>::new()));
        let mut streams = Vec::new();

        if matches!(mode, AudioMode::Mic | AudioMode::Both) {
            let device = find_mic_device(mic_device)?;
            streams.push(build_capture_stream(
                &device,
                false,
                Arc::clone(&mic_buf),
                Arc::clone(&paused),
            )?);
        }
        if matches!(mode, AudioMode::System | AudioMode::Both) {
            let (device, use_output_config) = find_system_audio_device()?;
            streams.push(build_capture_stream(
                &device,
                use_output_config,
                Arc::clone(&sys_buf),
                Arc::clone(&paused),
            )?);
        }

        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop_flag);
        let paused_writer = Arc::clone(&paused);
        let path_clone = wav_path.clone();

        let writer_thread = thread::spawn(move || -> Result<u32, String> {
            let file = File::create(&path_clone)
                .map_err(|err| format!("Failed to create audio wav file: {err}"))?;
            let mut writer = BufWriter::new(file);
            write_wav_header(&mut writer, 0)
                .map_err(|err| format!("Failed to write wav header: {err}"))?;

            let mut total_bytes: u32 = 0;
            let mut last_tick = Instant::now();
            let mut active_elapsed = Duration::ZERO;
            let mut written_frames: u64 = 0;

            while !stop_clone.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(20));
                let now = Instant::now();
                let delta = now.saturating_duration_since(last_tick);
                last_tick = now;

                if paused_writer.load(Ordering::Relaxed) {
                    mic_buf.lock().expect("mic buf poisoned").clear();
                    sys_buf.lock().expect("sys buf poisoned").clear();
                    continue;
                }

                active_elapsed = active_elapsed.saturating_add(delta);
                let target_frames =
                    (active_elapsed.as_secs_f64() * f64::from(TARGET_SAMPLE_RATE)).floor() as u64;
                let mut remaining_frames = target_frames
                    .saturating_sub(written_frames)
                    .min(u64::from(TARGET_SAMPLE_RATE));
                if remaining_frames == 0 {
                    continue;
                }
                while remaining_frames > 0 {
                    let chunk_frames = remaining_frames.min(4_800);
                    let needed_samples = (chunk_frames as usize) * usize::from(TARGET_CHANNELS);
                    let a = take_aligned_samples(
                        &mut mic_buf.lock().expect("mic buf poisoned"),
                        needed_samples,
                    );
                    let b = take_aligned_samples(
                        &mut sys_buf.lock().expect("sys buf poisoned"),
                        needed_samples,
                    );
                    let mixed = mix_stereo_samples(&a, &b, muted.load(Ordering::Relaxed));
                    for sample in mixed {
                        writer
                            .write_all(&sample.to_le_bytes())
                            .map_err(|err| format!("Failed to write audio sample: {err}"))?;
                        total_bytes = total_bytes.saturating_add(2);
                    }
                    written_frames = written_frames.saturating_add(chunk_frames);
                    remaining_frames -= chunk_frames;
                }
            }

            let a: Vec<f32> = mic_buf.lock().expect("mic buf poisoned").drain(..).collect();
            let b: Vec<f32> = sys_buf.lock().expect("sys buf poisoned").drain(..).collect();
            if !a.is_empty() || !b.is_empty() {
                let mixed = mix_stereo_samples(&a, &b, muted.load(Ordering::Relaxed));
                for sample in mixed {
                    writer
                        .write_all(&sample.to_le_bytes())
                        .map_err(|err| format!("Failed to write audio sample: {err}"))?;
                    total_bytes = total_bytes.saturating_add(2);
                }
            }

            writer
                .flush()
                .map_err(|err| format!("Failed to flush wav file: {err}"))?;
            let mut file = writer
                .into_inner()
                .map_err(|err| format!("Failed to finalize wav buffer: {err}"))?;
            file.seek(SeekFrom::Start(0))
                .map_err(|err| format!("Failed to seek wav header: {err}"))?;
            write_wav_header(&mut file, total_bytes)
                .map_err(|err| format!("Failed to patch wav header: {err}"))?;
            Ok(total_bytes)
        });

        Ok(Self {
            wav_path,
            stop_flag,
            streams,
            writer_thread: Some(writer_thread),
        })
    }

    pub fn stop(mut self) -> Result<(PathBuf, u32), String> {
        self.streams.clear();
        self.stop_flag.store(true, Ordering::Relaxed);
        let bytes = match self.writer_thread.take() {
            Some(handle) => handle
                .join()
                .map_err(|_| "Audio writer thread panicked".to_string())??,
            None => 0,
        };
        Ok((self.wav_path.clone(), bytes))
    }
}

impl Drop for AudioRecorderHandle {
    fn drop(&mut self) {
        self.streams.clear();
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(handle) = self.writer_thread.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mix_stereo_samples_clamps_and_respects_mute() {
        let mixed = mix_stereo_samples(&[0.8, -0.8], &[0.5, -0.5], false);
        assert_eq!(mixed, vec![32767, -32767]);

        let muted = mix_stereo_samples(&[0.8, -0.8], &[0.5, -0.5], true);
        assert_eq!(muted, vec![0, 0]);
    }

    #[test]
    fn resample_converts_mono_24k_to_stereo_48k() {
        let mono = vec![0.5_f32; 240];
        let out = resample_interleaved_to_stereo_48k(&mono, 1, 24_000);
        assert_eq!(out.len(), 480 * 2);
        assert!((out[0] - 0.5).abs() < 1e-6);
        assert!((out[1] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn wav_header_writes_valid_riff_structure() {
        let mut buf = Vec::new();
        write_wav_header(&mut buf, 1024).expect("wav header");
        assert_eq!(buf.len(), 44);
        assert_eq!(&buf[0..4], b"RIFF");
        assert_eq!(&buf[8..12], b"WAVE");
        assert_eq!(&buf[36..40], b"data");
    }

    #[test]
    fn take_aligned_samples_pads_silence_for_sparse_loopback() {
        let mut sparse = VecDeque::from(vec![0.25_f32, -0.25_f32]);
        let aligned = take_aligned_samples(&mut sparse, 6);
        assert_eq!(aligned, vec![0.25, -0.25, 0.0, 0.0, 0.0, 0.0]);
        assert!(sparse.is_empty());

        let mut empty = VecDeque::<f32>::new();
        let silence = take_aligned_samples(&mut empty, 4);
        assert_eq!(silence, vec![0.0, 0.0, 0.0, 0.0]);
    }
}
