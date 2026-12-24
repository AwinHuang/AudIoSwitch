#![cfg(windows)]
//! Opt-in only. The IDs come from the operator's local inventory, never from name matching.
use anyhow::{Context, Result, ensure};
use audioswitch::{audio::Audio, profile::*};
use std::{
    env,
    sync::mpsc,
    time::{Duration, Instant},
};
#[path = "windows_audio/acoustic.rs"]
mod acoustic;

#[test]
#[ignore = "plays calibration tones and captures audio in memory"]
fn fixed_paths() -> Result<()> {
    let _com = Audio::open(|| {})?;
    let id = |name: &str| env::var(format!("AUDIO_TEST_{name}"));
    let out = id(&env::var("PROBE_OUTPUT")?)?;
    let mic = id(&env::var("PROBE_INPUT")?)?;
    let other = if out == id("M60")? {
        id("G733")?
    } else {
        id("M60")?
    };
    acoustic::probe(&out, &mic, &other, true)
}

fn endpoint(id: &str) -> Target {
    Target::Endpoint {
        endpoint_id: id.into(),
        last_known_name: String::new(),
    }
}

fn pair(output: Target, input: Target) -> Profile {
    Profile {
        id: "probe".into(),
        name: "Probe".into(),
        icon: String::new(),
        include_in_switcher: true,
        hotkey: None,
        output,
        input,
    }
}

struct Restore<'a> {
    audio: &'a Audio,
    original: Snapshot,
    expected: [Option<String>; 2],
}
impl Drop for Restore<'_> {
    fn drop(&mut self) {
        if std::thread::panicking()
            && let Err(e) = self.restore()
        {
            eprintln!("Restore after panic failed: {e:#}");
        }
    }
}
impl Restore<'_> {
    fn check(&self, actual: &Snapshot) -> Result<()> {
        for i in 0..2 {
            ensure!(
                actual[i].console == self.expected[i] && actual[i].multimedia == self.expected[i],
                "general role mismatch on {:?}",
                DIRECTIONS[i]
            );
            ensure!(
                actual[i].communications == self.original[i].communications,
                "communications changed on {:?}",
                DIRECTIONS[i]
            );
        }
        Ok(())
    }
    fn select(&mut self, profile: Profile, expected: [Decision; 2]) -> Result<()> {
        let before = self.audio.snapshot()?;
        self.check(&before)?;
        ensure!(
            profile.plan(&before) == expected,
            "unexpected plan, check device IDs"
        );
        for (i, decision) in expected.iter().enumerate() {
            if *decision == Decision::Change {
                self.expected[i] = profile.targets()[i].id().map(str::to_owned);
            }
        }
        let start = Instant::now();
        let report = self.audio.apply(&profile)?;
        println!(
            "{:?} {:?} {:?}",
            report.plan,
            report.errors,
            start.elapsed()
        );
        ensure!(
            report.errors == [None, None] && report.plan == expected,
            "apply failed"
        );
        self.check(&report.after)?;
        self.check(&self.audio.snapshot()?)
    }
    fn restore(&self) -> Result<()> {
        let current = self.audio.snapshot()?;
        let [out, input] = std::array::from_fn(|i| {
            if current[i].console == self.expected[i] && current[i].multimedia == self.expected[i] {
                self.original[i].current()
            } else {
                Target::KeepCurrent
            }
        });
        let result = self.audio.apply(&pair(out, input))?;
        for (i, side) in result.after.iter().enumerate() {
            let orig = &self.original[i];
            ensure!(
                side.console == orig.console
                    && side.multimedia == orig.multimedia
                    && side.communications == orig.communications,
                "cannot safely restore {:?}, inspect Windows settings",
                DIRECTIONS[i]
            );
        }
        println!("restored all six roles");
        Ok(())
    }
}

#[test]
#[ignore = "temporarily changes Windows defaults, see docs/PROTOTYPE.md"]
fn switch_and_restore() -> Result<()> {
    let [m60, comica, g733, meetup] = ["M60", "COMICA", "G733", "MEETUP"]
        .map(|name| env::var(format!("AUDIO_TEST_{name}")).expect("missing explicit endpoint ID"));
    let (tx, rx) = mpsc::channel();
    let audio = Audio::open(move || {
        let _ = tx.send(());
    })?;
    let original = audio.snapshot()?;
    let mut guard = Restore {
        audio: &audio,
        expected: [Some(g733.clone()), Some(comica.clone())],
        original,
    };
    guard.check(&guard.original)?;
    let a = || pair(endpoint(&m60), endpoint(&comica));
    let d = || pair(endpoint(&g733), endpoint(&meetup));
    ensure!(
        a().plan(&guard.original) == [Decision::Change, Decision::Matched]
            && d().plan(&guard.original) == [Decision::Matched, Decision::Change],
        "invalid starting devices"
    );
    use Decision::*;
    use Target::KeepCurrent;
    let run = (|| -> Result<()> {
        let acoustic = env::var("AUDIO_TEST_ACOUSTIC").as_deref() == Ok("1");
        guard.select(a(), [Change, Matched])?;
        if acoustic {
            acoustic::probe(&m60, &comica, &g733, false)?;
        }
        rx.recv_timeout(Duration::from_secs(2))
            .context("no MMDevice event")?;
        guard.select(pair(endpoint(&g733), KeepCurrent), [Change, Keep])?;
        if acoustic {
            acoustic::probe(&g733, &comica, &m60, false)?;
        }
        guard.select(a(), [Change, Matched])?;
        guard.select(pair(KeepCurrent, endpoint(&meetup)), [Keep, Change])?;
        if acoustic {
            acoustic::probe(&m60, &meetup, &g733, false)?;
        }
        guard.select(a(), [Matched, Change])?;
        guard.select(d(), [Change, Change])?;
        guard.select(d(), [Matched, Matched])?;
        guard.select(
            pair(endpoint("missing"), endpoint(&comica)),
            [Unavailable(Availability::Missing), Change],
        )?;
        Ok(())
    })();
    guard.restore()?;
    run
}
