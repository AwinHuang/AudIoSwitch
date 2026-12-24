//! Opt-in TESTING.md calibration. Only counters leave the process.
use anyhow::{Result, ensure};
use rustfft::{FftPlanner, num_complex::Complex32};
use std::{
    f32::consts::TAU,
    time::{Duration, Instant},
};
use wasapi::{
    AudioClient, Device, DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat,
};

const RATE: usize = 48000;
const STEP: usize = RATE / 100;
const WINDOW: usize = 12 * STEP;
const FREQ: [usize; 6] = [750, 1000, 1250, 1600, 1900, 2300];
const PAIRS: [[usize; 2]; 6] = [[0, 3], [2, 4], [1, 5], [0, 4], [1, 3], [2, 5]];

// Three independent measurements. Each tone has a short fade to avoid clicks.
fn signal() -> Vec<f32> {
    let mut out = vec![0.; RATE * 8];
    for round in 0..3 {
        for (group, pair) in PAIRS.iter().enumerate() {
            let start = (240 + 180 * round + 24 * group) * STEP;
            for i in 0..16 * STEP {
                let gain = (i.min(16 * STEP - i) as f32 / 240.).min(1.) * 0.06;
                out[start + i] = pair
                    .iter()
                    .map(|&idx| (TAU * (FREQ[idx] * i) as f32 / RATE as f32).sin() * gain)
                    .sum();
            }
        }
    }
    out
}

#[derive(Debug)]
struct Score {
    hits: [usize; 3],
    background: usize,
    offset_ms: usize,
}
impl Score {
    fn passed(&self) -> bool {
        self.background < 5 && self.hits.iter().filter(|&&count| count >= 5).count() >= 2
    }
}

fn analyze(data: &[f32]) -> Score {
    let fft = FftPlanner::new().plan_fft_forward(WINDOW);
    let mut buffer = vec![Complex32::default(); WINDOW];
    let hann: Vec<_> = (0..WINDOW)
        .map(|i| 0.5 - 0.5 * (TAU * i as f32 / (WINDOW - 1) as f32).cos())
        .collect();
    let frames: Vec<_> = data
        .windows(WINDOW)
        .step_by(STEP)
        .map(|samples| {
            for ((point, sample), w) in buffer.iter_mut().zip(samples).zip(&hann) {
                *point = Complex32::from(sample * w);
            }
            fft.process(&mut buffer);
            FREQ.map(|f| buffer[f * WINDOW / RATE].norm())
        })
        .collect();
    let base = std::array::from_fn::<_, 6, _>(|i| {
        let mut levels: Vec<_> = frames[..200].iter().map(|f| f[i]).collect();
        levels.sort_by(f32::total_cmp);
        levels[179].max(1e-7)
    });
    let hits = |start: usize| {
        let reference = std::array::from_fn::<_, 6, _>(|i| {
            let mut off: Vec<_> = (0..6)
                .filter(|&j| !PAIRS[j].contains(&i))
                .map(|j| frames[start + j * 24][i])
                .collect();
            off.sort_by(f32::total_cmp);
            ((off[1] + off[2]) * 0.5).max(base[i])
        });
        PAIRS
            .iter()
            .enumerate()
            .filter(|(j, pair)| {
                pair.iter()
                    .all(|&i| frames[start + 24 * j][i] >= reference[i] * 10f32.sqrt())
            })
            .count()
    };
    let background = (0..90).map(hits).max().unwrap();
    (210..=300)
        .map(|start| Score {
            hits: [0, 180, 360].map(|i| hits(start + i)),
            background,
            offset_ms: start * 10,
        })
        .max_by_key(|result| result.hits.iter().sum::<usize>())
        .unwrap()
}

#[test]
fn fft_accepts_probe_and_rejects_silence_and_background() {
    let mut samples = signal();
    samples.resize(9 * RATE, 0.);
    assert!(analyze(&samples).passed());
    samples.fill(0.);
    assert!(!analyze(&samples).passed());
    for (i, v) in samples.iter_mut().enumerate() {
        *v = (TAU * 750. * i as f32 / RATE as f32).sin() * 0.1;
    }
    assert!(!analyze(&samples).passed());
}

fn open(device: &Device, dir: Direction) -> Result<AudioClient> {
    let mut client = device.get_iaudioclient()?;
    let format = WaveFormat::new(32, 32, SampleType::Float, RATE, 2, None);
    client.initialize_client(
        &format,
        dir,
        StreamMode::PollingShared {
            autoconvert: true,
            buffer_duration_hns: 1_000_000,
        },
        None,
    )?;
    Ok(client)
}

pub fn probe(out: &str, input: &str, other: &str, fixed: bool) -> Result<()> {
    let e = DeviceEnumerator::new()?;
    let speaker = if fixed {
        e.get_device(out)?
    } else {
        e.get_default_device(Direction::Render)?
    };
    let mic = if fixed {
        e.get_device(input)?
    } else {
        e.get_default_device(Direction::Capture)?
    };
    ensure!(
        speaker.get_id()? == out && mic.get_id()? == input && other != out,
        "unexpected stream ID"
    );
    println!(
        "{} / {} (fixed={fixed}), IDs verified",
        speaker.get_friendlyname()?,
        mic.get_friendlyname()?
    );
    let other = e.get_device(other)?;
    ensure!(
        speaker.get_direction() == Direction::Render
            && mic.get_direction() == Direction::Capture
            && other.get_direction() == Direction::Render,
        "wrong endpoint direction"
    );
    let render = open(&speaker, Direction::Render)?;
    let writer = render.get_audiorenderclient()?;
    let mut streams = Vec::new();
    for (label, device) in [("target", &speaker), ("mic", &mic), ("other", &other)] {
        let client = open(device, Direction::Capture)?;
        let reader = client.get_audiocaptureclient()?;
        streams.push((label, client, reader, Vec::new()));
    }
    let scale = if std::env::var("AUDIO_TEST_QUIET").as_deref() == Ok("1") {
        0.125
    } else {
        1.0
    };
    let samples: Vec<_> = signal()
        .iter()
        .flat_map(|x| (x * scale).to_le_bytes().repeat(2))
        .collect();
    for (_, client, _, _) in &streams {
        client.start_stream()?;
    }
    let mut offset = 0;
    let mut scratch = vec![0u8; RATE * 8];
    let start = Instant::now();
    render.start_stream()?;
    while start.elapsed() < Duration::from_millis(8650) {
        let bytes = render.get_available_space_in_frames()? as usize * 8;
        let end = (offset + bytes).min(samples.len());
        if end > offset {
            writer.write_to_device(&samples[offset..end], None)?;
            offset = end;
        }
        for (_, _, reader, data) in &mut streams {
            while reader.get_next_packet_size()?.unwrap_or(0) > 0 {
                let (n, _) = reader.read_from_device(&mut scratch)?;
                if n == 0 {
                    break;
                }
                if data.is_empty() {
                    data.resize((start.elapsed().as_secs_f32() * RATE as f32) as usize, 0.);
                }
                data.extend(
                    scratch[..n as usize * 8]
                        .as_chunks::<8>()
                        .0
                        .iter()
                        .map(|frame| f32::from_le_bytes(frame[..4].try_into().unwrap())),
                );
            }
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    render.stop_stream()?;
    for (_, client, _, _) in &streams {
        client.stop_stream()?;
    }
    ensure!(offset == samples.len(), "incomplete playback");
    let mut ok = true;
    for (label, _, _, mut data) in streams {
        let silent = data.iter().all(|&v| v == 0.);
        data.resize(RATE * 9, 0.);
        let score = analyze(&data);
        println!(
            "{label}: hits={:?} background={} offset={} ms silent={silent} passed={}",
            score.hits,
            score.background,
            score.offset_ms,
            score.passed()
        );
        ok &= score.passed() == (label != "other");
    }
    ensure!(ok, "one or more paths unconfirmed");
    Ok(())
}
