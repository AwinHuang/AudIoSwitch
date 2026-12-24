use audioswitch::{audio::Audio, profile::*};
mod service;
use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const CHECKS: [u64; 6] = [10, 30, 60, 120, 300, 600];

// The initial read is immediate. Missed deadlines after sleep collapse into
// the read that just completed instead of triggering catch-up work.
fn next_check(elapsed: Duration) -> Option<Duration> {
    CHECKS
        .into_iter()
        .map(Duration::from_secs)
        .find(|&deadline| deadline > elapsed)
        .map(|deadline| deadline - elapsed)
}

fn wait_time(elapsed: Duration, failures: u32) -> Option<Duration> {
    let scheduled = next_check(elapsed);
    if failures == 0 {
        return scheduled;
    }
    // Retry only while disconnected. Once healthy, return to event-driven reads.
    let retry = Duration::from_secs(1 << (failures - 1).min(5));
    Some(scheduled.map_or(retry, |delay| delay.min(retry)))
}

// Only an opt-in startup selection can create this state. A default change,
// including a change that reverts before the next read, cancels its side.
struct Pending {
    profile: Profile,
    initial: Snapshot,
}
impl Pending {
    fn new(mut profile: Profile, plan: [Decision; 2], after: &Snapshot) -> Option<Self> {
        for (i, t) in [&mut profile.output, &mut profile.input]
            .into_iter()
            .enumerate()
        {
            if !matches!(plan[i], Decision::Unavailable(_)) {
                *t = Target::KeepCurrent;
            }
        }
        profile
            .targets()
            .iter()
            .any(|t| t.id().is_some())
            .then(|| Self {
                profile,
                initial: after.clone(),
            })
    }
    fn ready(&mut self, elapsed: Duration, now: &Snapshot, changed: [bool; 2]) -> Option<Profile> {
        let mut ready = self.profile.clone();
        for (i, (pending, target)) in [
            (&mut self.profile.output, &mut ready.output),
            (&mut self.profile.input, &mut ready.input),
        ]
        .into_iter()
        .enumerate()
        {
            let expired = elapsed > Duration::from_secs(60)
                || changed[i]
                || self.initial[i].console != now[i].console
                || self.initial[i].multimedia != now[i].multimedia;
            let decision = now[i].compare(pending);
            if expired || decision != Decision::Change {
                *target = Target::KeepCurrent;
            }
            if expired
                || !matches!(decision, Decision::Unavailable(_))
                || elapsed >= Duration::from_secs(60)
            {
                *pending = Target::KeepCurrent;
            }
        }
        ready
            .targets()
            .iter()
            .any(|t| t.id().is_some())
            .then_some(ready)
    }
}

pub enum Command {
    Resume,
    Select(u64, Option<Box<Profile>>),
    Refresh,
    Changed,
    Stop,
}

pub struct Update {
    pub generation: u64,
    pub snapshot: Result<Snapshot, String>,
    pub errors: [Option<String>; 2],
    pub applied: bool,
    pub plan: Option<[Decision; 2]>,
    pub elapsed: Duration,
}

pub struct Worker {
    pub tx: mpsc::Sender<Command>,
    thread: Option<thread::JoinHandle<()>>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Stop);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

#[derive(Default)]
struct Batch {
    generation: u64,
    pending: Option<Profile>,
}
impl Batch {
    fn push(&mut self, command: Command) -> bool {
        match command {
            Command::Select(id, profile) => {
                self.generation = id;
                self.pending = profile.map(|p| *p);
            }
            Command::Stop => return false,
            _ => {}
        }
        true
    }
}

impl Worker {
    pub fn start(
        selected: Option<Profile>,
        retry_startup: bool,
    ) -> (Self, async_channel::Receiver<Update>) {
        let (tx, rx) = mpsc::channel();
        let (results, receive) = async_channel::unbounded();
        let notify = tx.clone();
        let thread = thread::spawn(move || {
            let start = Instant::now();
            // The SCM subscription outlives each MMDevice registration.
            let mut service = None;
            let mut audio = None;
            let mut batch = Batch {
                generation: 0,
                pending: selected,
            };
            let mut pending: Option<Pending> = None;
            let mut previous = None;
            let mut failures: u32 = 0;
            let mut event = None;
            loop {
                if matches!(event, Some(Command::Changed)) {
                    // One bounded debounce period. A new selection bypasses the wait.
                    let end = Instant::now() + Duration::from_millis(85);
                    while Instant::now() < end && matches!(event, Some(Command::Changed)) {
                        event = rx
                            .recv_timeout(end.saturating_duration_since(Instant::now()))
                            .ok();
                    }
                }
                let mut explicit = false;
                for cmd in event.take().into_iter().chain(rx.try_iter()) {
                    if matches!(cmd, Command::Select(..) | Command::Resume) {
                        pending = None;
                    }
                    if matches!(cmd, Command::Resume) {
                        audio = None;
                    }
                    explicit |= matches!(
                        cmd,
                        Command::Select(..) | Command::Refresh | Command::Resume
                    );
                    if !batch.push(cmd) {
                        return;
                    }
                }
                let mut applied = batch.pending.is_some();
                if service.is_none() {
                    service = service::Monitor::subscribe(notify.clone()).ok();
                }
                let mut errors = [None, None];
                let mut plan = None;
                let snapshot = (|| -> anyhow::Result<Snapshot> {
                    let profile = batch.pending.take();
                    if audio.is_none() {
                        let tx = notify.clone();
                        audio = Some(Audio::open(move || {
                            let _ = tx.send(Command::Changed);
                        })?);
                    }
                    let api = audio.as_ref().unwrap();
                    if let Some(p) = profile {
                        let report = api.apply(&p)?;
                        if retry_startup && batch.generation == 0 {
                            pending = Pending::new(p, report.plan, &report.after);
                        }
                        plan = Some(report.plan);
                        errors = report.errors;
                        Ok(report.after)
                    } else {
                        let now = api.snapshot()?;
                        if !explicit && let Some(waiting) = pending.as_mut() {
                            // A selection may have arrived during COM enumeration.
                            // Process it first, without consuming any retry.
                            if let Ok(next) = rx.try_recv() {
                                event = Some(next);
                                return Ok(now);
                            }
                            let ready =
                                waiting.ready(start.elapsed(), &now, api.defaults_changed());
                            if waiting.profile.targets().iter().all(|t| t.id().is_none()) {
                                pending = None;
                            }
                            if let Some(p) = ready {
                                applied = true;
                                let report = api.apply_snapshot(&p, &now)?;
                                plan = Some(report.plan);
                                errors = report.errors;
                                return Ok(report.after);
                            }
                        }
                        Ok(now)
                    }
                })()
                .map_err(|err| format!("{err:#}"));
                if snapshot.is_err() {
                    pending = None;
                    audio = None;
                    failures = failures.saturating_add(1);
                } else if service.is_none() {
                    // Keep trying SCM independently of a healthy MMDevice snapshot.
                    failures = failures.saturating_add(1);
                } else {
                    failures = 0;
                }
                if explicit || applied || previous.as_ref() != Some(&snapshot) {
                    previous = Some(snapshot.clone());
                    if results
                        .send_blocking(Update {
                            generation: batch.generation,
                            snapshot,
                            errors,
                            applied,
                            plan,
                            elapsed: start.elapsed(),
                        })
                        .is_err()
                    {
                        return;
                    }
                }
                if event.is_some() {
                    continue;
                }
                event = match wait_time(start.elapsed(), failures) {
                    Some(delay) => rx.recv_timeout(delay).ok(),
                    None => rx.recv().ok(),
                };
            }
        });
        (
            Self {
                tx,
                thread: Some(thread),
            },
            receive,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Read-only Windows Audio worker refresh and resume"]
    fn windows_resume_reopens_monitor_without_applying() {
        let (worker, updates) = Worker::start(None, false);
        for command in [None, Some(Command::Resume), Some(Command::Refresh)] {
            if let Some(cmd) = command {
                worker.tx.send(cmd).unwrap();
            }
            let report = updates.recv_blocking().unwrap();
            assert!(report.snapshot.is_ok(), "{:?}", report.snapshot.err());
            assert!(report.plan.is_none() && !report.applied);
            assert_eq!(report.generation, 0);
        }
    }
    #[test]
    fn startup_retry_is_directional_and_cancels_on_manual_changes() {
        let profile = Profile {
            id: "a".into(),
            name: "A".into(),
            icon: String::new(),
            include_in_switcher: true,
            hotkey: None,
            output: Target::Endpoint {
                endpoint_id: "dev".into(),
                last_known_name: String::new(),
            },
            input: Target::KeepCurrent,
        };
        let initial: Snapshot = Default::default();
        let mut now = initial.clone();
        now[0].devices.push(Device {
            id: "dev".into(),
            name: "D".into(),
            description: String::new(),
            state: Availability::Active,
        });
        let start = || Pending::new(profile.clone(), profile.plan(&initial), &initial).unwrap();
        for t in [59, 60, 61, 90] {
            let mut p = start();
            let attempt = p.ready(Duration::from_secs(t), &now, [false; 2]);
            assert_eq!(attempt.is_some(), t <= 60);
            if let Some(ready) = attempt {
                assert_eq!(ready.plan(&now), [Decision::Change, Decision::Keep]);
            }
            assert!(p.ready(Duration::from_secs(t), &now, [false; 2]).is_none());
        }
        let mut p = start();
        assert!(
            p.ready(Duration::from_secs(20), &initial, [true, false])
                .is_none()
        );
        assert!(p.ready(Duration::from_secs(30), &now, [false; 2]).is_none());
        now[0].console = Some("manual".into());
        assert!(
            start()
                .ready(Duration::from_secs(40), &now, [false; 2])
                .is_none()
        );
    }
    #[test]
    fn failed_reads_retry_even_after_startup_and_stop_on_recovery() {
        let at = Duration::from_secs(601);
        assert_eq!(wait_time(at, 1), Some(Duration::from_secs(1)));
        assert_eq!(wait_time(at, 2), Some(Duration::from_secs(2)));
        assert_eq!(wait_time(at, 50), Some(Duration::from_secs(32)));
        assert_eq!(wait_time(at, 0), None);
        assert_eq!(
            wait_time(Duration::from_secs(599), 4),
            Some(Duration::from_secs(1))
        );
    }
    #[test]
    fn startup_deadlines_stop_after_ten_minutes() {
        let mut now = Duration::ZERO;
        for deadline in [10, 30, 60, 120, 300, 600] {
            now += next_check(now).unwrap();
            assert_eq!(now.as_secs(), deadline);
        }
        assert_eq!(next_check(now), None);
        assert_eq!(
            next_check(Duration::from_secs(91)),
            Some(Duration::from_secs(29))
        );
    }
    #[test]
    fn only_latest_survives_and_clear_cancels() {
        let mut batch = Batch::default();
        for n in 1..=4 {
            batch.push(Command::Select(
                n,
                Some(Box::new(Profile {
                    id: n.to_string(),
                    name: "test".into(),
                    icon: String::new(),
                    include_in_switcher: true,
                    hotkey: None,
                    output: Target::KeepCurrent,
                    input: Target::KeepCurrent,
                })),
            ));
        }
        batch.push(Command::Changed);
        assert_eq!(batch.pending.as_ref().unwrap().id, "4");
        batch.push(Command::Select(5, None));
        assert!(batch.pending.is_none());
        assert_eq!(batch.generation, 5);
        assert!(!batch.push(Command::Stop));
    }
}
