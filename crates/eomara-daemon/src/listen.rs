//! `eomara pilot listen`: requests from the microphone, one after the other, until Ctrl-C.
//! The recording goes only to the engine on this computer, which turns it into words there and does not keep it.
use crate::{Api, Res, safe, t};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::{sync::mpsc, time::Instant};

/// What Whisper wants.
const RATE: usize = 16_000;
const FRAME: usize = RATE * 30 / 1000;

/// Cuts what the microphone hears into phrases. How loud a room is differs, so it compares with the quietest it heard lately.
#[derive(Default)]
struct Phrases {
    rest: Vec<f32>,
    now: Vec<f32>,
    /// The quietest frames of the last seconds.
    floor: Vec<f32>,
    loud: usize,
    quiet: usize,
}
impl Phrases {
    fn hear(&mut self, samples: &[f32]) -> Vec<Vec<f32>> {
        self.rest.extend(samples);
        let mut out = vec![];
        let whole = self.rest.len() / FRAME * FRAME;
        let all: Vec<f32> = self.rest.drain(..whole).collect();
        for f in all.chunks(FRAME) {
            let level = (f.iter().map(|v| v * v).sum::<f32>() / FRAME as f32).sqrt();
            self.floor.push(level.max(0.0015));
            if self.floor.len() > 100 {
                self.floor.remove(0);
            }
            let floor = self.floor.iter().copied().fold(1.0, f32::min);
            let is_loud = level > (floor * 3.5).max(0.008);
            self.now.extend(f);
            if is_loud {
                self.loud += 1;
                self.quiet = 0;
            } else {
                self.quiet += 1;
            }
            // Shorter than 150 ms is a click or a cough. A bit of the time before is kept, for the first sound of a word.
            if self.loud < 5 {
                if self.quiet > 10 {
                    self.loud = 0;
                    let from = self.now.len().saturating_sub(FRAME * 10);
                    self.now.drain(..from);
                }
            } else if self.quiet >= 24 || self.now.len() > RATE * 30 {
                out.push(std::mem::take(&mut self.now));
                (self.loud, self.quiet) = (0, 0);
            }
        }
        out
    }
}
/// One channel at the rate of the microphone, made into one at `RATE`.
struct Slower {
    from: usize,
    sum: f32,
    n: usize,
    at: usize,
}
impl Slower {
    fn new(from: usize) -> Self {
        Self {
            from: from.max(1),
            sum: 0.0,
            n: 0,
            at: 0,
        }
    }
    fn make(&mut self, mono: impl Iterator<Item = f32>) -> Vec<f32> {
        let mut out = vec![];
        for v in mono {
            self.sum += v;
            self.n += 1;
            self.at += RATE;
            while self.at >= self.from {
                self.at -= self.from;
                if self.n > 0 {
                    out.push(self.sum / self.n as f32);
                } else if let Some(l) = out.last().copied() {
                    out.push(l);
                }
                (self.sum, self.n) = (0.0, 0);
            }
        }
        out
    }
}
fn wav(pcm: &[f32]) -> Vec<u8> {
    let size = (pcm.len() * 2) as u32;
    let mut w = Vec::with_capacity(44 + pcm.len() * 2);
    w.extend(b"RIFF");
    w.extend((36 + size).to_le_bytes());
    w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes());
    w.extend(1u16.to_le_bytes());
    w.extend(1u16.to_le_bytes());
    w.extend((RATE as u32).to_le_bytes());
    w.extend((RATE as u32 * 2).to_le_bytes());
    w.extend(2u16.to_le_bytes());
    w.extend(16u16.to_le_bytes());
    w.extend(b"data");
    w.extend(size.to_le_bytes());
    for v in pcm {
        w.extend(((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    w
}
/// A yes or a no, and nothing else in the sentence.
fn answer(words: &str) -> Option<bool> {
    let w: String = words
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    let w: Vec<&str> = w.split_whitespace().filter(|w| *w != "please").collect();
    match w.join(" ").as_str() {
        "yes" | "y" | "yeah" | "yep" | "ok" | "okay" | "sure" | "do it" | "go ahead" | "allow"
        | "allow it" | "yes do it" | "yes go ahead" => Some(true),
        "no" | "n" | "nope" | "don t" | "do not" | "don t do it" | "deny" | "skip" | "skip it"
        | "no don t" => Some(false),
        _ => None,
    }
}

/// The words so far with the new ones. “Stop” counts alone, whatever was said before it.
fn joined(before: &str, new: &str) -> String {
    let bare: String = new.chars().filter(|c| c.is_alphabetic()).collect();
    if ["stop", "cancel", "halt", "abort"].contains(&bare.to_lowercase().as_str()) {
        return new.into();
    }
    format!("{before} {new}").trim().into()
}

struct MicGuard {
    #[cfg(any(target_os = "macos", windows))]
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    #[cfg(any(target_os = "macos", windows))]
    thread: Option<std::thread::Thread>,
    #[cfg(not(any(target_os = "macos", windows)))]
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    #[cfg(not(any(target_os = "macos", windows)))]
    child: std::sync::Arc<std::sync::Mutex<Option<std::process::Child>>>,
}
impl Drop for MicGuard {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        #[cfg(any(target_os = "macos", windows))]
        if let Some(t) = self.thread.take() {
            t.unpark();
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        if let Ok(mut g) = self.child.lock()
            && let Some(mut c) = g.take()
        {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}
#[cfg(any(target_os = "macos", windows))]
fn microphone(to: mpsc::UnboundedSender<Vec<f32>>) -> Res<MicGuard> {
    use cpal::{
        SampleFormat,
        traits::{DeviceTrait, HostTrait, StreamTrait},
    };
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop_t = stop.clone();
    let (ready, is_ready) = std::sync::mpsc::channel::<Res<std::thread::Thread>>();
    // The stream belongs to the thread that made it, and drops when MicGuard is dropped.
    std::thread::spawn(move || {
        let begin =
            || -> Res<cpal::Stream> {
                let d = cpal::default_host()
                    .default_input_device()
                    .ok_or("No microphone was found.")?;
                let c = d.default_input_config().map_err(|e| e.to_string())?;
                let (n, format) = (c.channels().max(1) as usize, c.sample_format());
                let mut slow = Slower::new(c.sample_rate() as usize);
                let mut phrases = Phrases::default();
                let mut take = move |mono: &mut dyn Iterator<Item = f32>| {
                    for p in phrases.hear(&slow.make(mono)) {
                        let _ = to.send(p);
                    }
                };
                let failed = |e| eprintln!("The microphone had a problem: {e}");
                match format {
                    SampleFormat::F32 => d.build_input_stream(
                        c.into(),
                        move |s: &[f32], _: &_| {
                            take(&mut s.chunks(n).map(|c| c.iter().sum::<f32>() / n as f32))
                        },
                        failed,
                        None,
                    ),
                    SampleFormat::I16 => d.build_input_stream(
                        c.into(),
                        move |s: &[i16], _: &_| {
                            take(&mut s.chunks(n).map(|c| {
                                c.iter().map(|v| *v as f32 / 32768.0).sum::<f32>() / n as f32
                            }))
                        },
                        failed,
                        None,
                    ),
                    other => {
                        return Err(format!(
                            "This microphone gives {other}, which is not known here."
                        ));
                    }
                }
                .map_err(|e| e.to_string())
            };
        let s = begin().and_then(|s| s.play().map(|()| s).map_err(|e| e.to_string()));
        match s {
            Ok(_keep) => {
                let _ = ready.send(Ok(std::thread::current()));
                while !stop_t.load(std::sync::atomic::Ordering::Relaxed) {
                    std::thread::park();
                }
            }
            Err(e) => {
                let _ = ready.send(Err(e));
            }
        }
    });
    let thread = is_ready
        .recv_timeout(Duration::from_secs(20))
        .map_err(|_| "The microphone did not start.".to_string())??;
    Ok(MicGuard {
        stop,
        thread: Some(thread),
    })
}
#[cfg(not(any(target_os = "macos", windows)))]
fn microphone(to: mpsc::UnboundedSender<Vec<f32>>) -> Res<MicGuard> {
    use std::{io::Read, process};
    let mut c = process::Command::new("arecord")
        .args(["-q", "-t", "raw", "-f", "S16_LE", "-c", "1", "-r"])
        .arg(RATE.to_string())
        .stdin(process::Stdio::null())
        .stdout(process::Stdio::piped())
        .spawn()
        .map_err(|_| "The program arecord is missing. Install the package alsa-utils.")?;
    let mut sound = c.stdout.take().ok_or("The microphone did not start.")?;
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop_t = stop.clone();
    let child = std::sync::Arc::new(std::sync::Mutex::new(Some(c)));
    let child_t = child.clone();
    std::thread::spawn(move || {
        let (mut phrases, mut b) = (Phrases::default(), [0u8; FRAME * 2]);
        while !stop_t.load(std::sync::atomic::Ordering::Relaxed) && sound.read_exact(&mut b).is_ok()
        {
            let s: Vec<f32> = b
                .chunks(2)
                .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)
                .collect();
            for p in phrases.hear(&s) {
                if to.send(p).is_err() {
                    break;
                }
            }
        }
        if let Ok(mut g) = child_t.lock()
            && let Some(mut c) = g.take()
        {
            let _ = c.kill();
            let _ = c.wait();
        }
        eprintln!("The microphone has ended.");
    });
    Ok(MicGuard { stop, child })
}

/// The words of a phrase, and whether they are a whole request already.
async fn words(api: &Api, pcm: &[f32]) -> Res<(String, bool)> {
    let r = api
        .req(reqwest::Method::POST, "/api/voice/transcriptions?for=pilot")
        .header("content-type", "audio/wav")
        .body(wav(pcm))
        .send()
        .await
        .map_err(|_| "The engine does not answer.")?;
    let ok = r.status().is_success();
    let v: Value = r.json().await.unwrap_or_default();
    if !ok {
        return Err(v["error"]
            .as_str()
            .or(v["message"].as_str())
            .unwrap_or("The words were not understood.")
            .into());
    }
    Ok((t(&v["text"]).trim().into(), v["clear"] == true))
}
#[derive(Default)]
struct Talk {
    model: Option<String>,
    /// The task that goes on now, and the one before it.
    task: Option<String>,
    last: Option<String>,
    shown: usize,
    asked: String,
    question: Value,
    paused: bool,
}
impl Talk {
    /// What was said or typed: an answer to the question, words for the task, or a new request.
    async fn take(&mut self, api: &Api, text: &str, spoken: bool) -> Res<()> {
        if let (Some(id), Some(step)) = (&self.task, self.question["step_id"].as_str())
            && let Some(yes) = answer(text)
        {
            let mut b = json!({ "action_digest": self.question["action_digest"], "approved": yes });
            if spoken {
                b["by"] = json!("voice");
            }
            let r = api
                .post(&format!("/api/agent/runs/{id}/approvals/{step}"), b)
                .await;
            if r.is_ok() {
                self.question = Value::Null;
            }
            return r.map(|_| ());
        }
        if let Some(id) = &self.task {
            let r = api
                .post(
                    &format!("/api/pilot/tasks/{id}/words"),
                    json!({ "text": text }),
                )
                .await;
            match r {
                Ok(v) => {
                    if let Some(s) = v["said"].as_str() {
                        println!("{}", safe(s));
                    }
                    return Ok(());
                }
                // It ended a moment ago, so the words begin the next request.
                Err(e) if e.contains("has ended") => {
                    self.follow(api).await?;
                    self.last = self.task.take().or(self.last.take());
                }
                Err(e) => return Err(e),
            }
        }
        let b = json!({ "goal": text, "model": self.model, "parent": self.last, "by": if spoken { "voice" } else { "text" } });
        let r = api.post("/api/pilot/tasks", b).await?;
        if r["stopped"] == true {
            println!("Stopped.");
        } else if let Some(s) = r["said"].as_str() {
            println!("{}", safe(s));
        } else {
            self.task = Some(t(&r["id"]).into());
            (self.shown, self.paused) = (0, false);
            self.asked.clear();
        }
        Ok(())
    }
    /// Shows what is new in the task.
    async fn follow(&mut self, api: &Api) -> Res<()> {
        let Some(id) = &self.task else { return Ok(()) };
        let r = api.get(&format!("/api/agent/runs/{id}")).await?;
        for x in r["steps"]
            .as_array()
            .into_iter()
            .flatten()
            .skip(self.shown)
            .take_while(|x| x["decision"] != "pending")
        {
            self.shown += 1;
            eprintln!(
                "{}",
                safe(&format!("· {} [{}]", t(&x["says"]), t(&x["decision"])))
            );
        }
        if (r["paused"] == true) != self.paused {
            self.paused = !self.paused;
            if self.paused {
                eprintln!("· It waits while you use the mouse or the keyboard.");
            }
        }
        match t(&r["state"]) {
            "done" => println!("{}", safe(t(&r["final_answer"]))),
            "halted" => println!("{}", safe(t(&r["halt_reason"]))),
            "awaiting_approval" => {
                let p = &r["pending_approval"];
                if t(&p["step_id"]) != self.asked {
                    self.asked = t(&p["step_id"]).into();
                    self.question = p.clone();
                    let how = if p["by_voice"] == false || p["risky"] == true {
                        "Type yes and press Return, or say no."
                    } else {
                        "Say yes or no."
                    };
                    eprintln!(
                        "{}",
                        safe(&format!("{}? {} {how}", t(&p["says"]), t(&p["reason"])))
                    );
                }
                return Ok(());
            }
            _ => {
                self.question = Value::Null;
                return Ok(());
            }
        }
        self.question = Value::Null;
        self.last = self.task.take();
        Ok(())
    }
}
pub async fn run(api: &Api, model: Option<String>) -> Res<()> {
    if api.get("/api/pilot?brief=1").await?["on"] != true {
        return Err("Pilot is off. Switch it on with: eomara pilot on".into());
    }
    let (to, mut phrases) = mpsc::unbounded_channel();
    let _mic = microphone(to)?;
    let (typed_to, mut typed) = mpsc::unbounded_channel::<String>();
    std::thread::spawn(move || {
        for l in std::io::stdin().lines().map_while(Result::ok) {
            if typed_to.send(l).is_err() {
                return;
            }
        }
    });
    eprintln!(
        "I am listening. Say or type what to do, such as “Open Notes”. “Stop” ends a task, and Ctrl-C ends the listening."
    );
    let mut talk = Talk {
        model,
        ..Default::default()
    };
    // Words that may go on: a pause in a sentence is not its end.
    let (mut waiting, mut until) = (String::new(), None::<Instant>);
    let (mut tick, mut typing) = (tokio::time::interval(Duration::from_millis(250)), true);
    loop {
        let at = until.unwrap_or_else(|| Instant::now() + Duration::from_secs(3600));
        let done = tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                if let Some(id) = &talk.task {
                    let _ = api.post(&format!("/api/agent/runs/{id}/cancel"), json!({})).await;
                }
                return Ok(());
            }
            p = phrases.recv() => {
                let Some(p) = p else { return Err("The microphone has ended.".into()) };
                match words(api, &p).await {
                    Ok((w, _)) if w.is_empty() => Ok(()),
                    Ok((w, clear)) => {
                        eprintln!("> {}", safe(&w));
                        waiting = joined(&waiting, &w);
                        if clear || (talk.question.is_object() && answer(&waiting).is_some()) {
                            until = None;
                            let w = std::mem::take(&mut waiting);
                            talk.take(api, &w, true).await
                        } else {
                            until = Some(Instant::now() + Duration::from_millis(900));
                            Ok(())
                        }
                    }
                    Err(e) => Err(e),
                }
            }
            l = typed.recv(), if typing => match l {
                Some(l) if !l.trim().is_empty() => talk.take(api, l.trim(), false).await,
                Some(_) => Ok(()),
                None => { typing = false; Ok(()) }
            },
            () = tokio::time::sleep_until(at), if until.is_some() => {
                until = None;
                let w = std::mem::take(&mut waiting);
                talk.take(api, &w, true).await
            }
            _ = tick.tick() => talk.follow(api).await,
        };
        if let Err(e) = done {
            eprintln!("{}", safe(&e));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sound(ms: usize, loud: f32) -> Vec<f32> {
        (0..RATE * ms / 1000)
            .map(|i| (i as f32 * 0.2).sin() * loud)
            .collect()
    }
    #[test]
    fn a_pause_ends_a_phrase_and_a_click_is_none() {
        let mut p = Phrases::default();
        assert!(p.hear(&sound(1000, 0.001)).is_empty());
        assert!(p.hear(&sound(60, 0.4)).is_empty(), "a click");
        assert!(p.hear(&sound(1500, 0.001)).is_empty());
        assert!(p.hear(&sound(600, 0.3)).is_empty(), "still speaking");
        assert!(p.hear(&sound(300, 0.001)).is_empty(), "a short pause");
        assert!(p.hear(&sound(500, 0.3)).is_empty());
        let got = p.hear(&sound(1000, 0.001));
        assert_eq!(got.len(), 1);
        let ms = got[0].len() * 1000 / RATE;
        assert!(
            (1900..2700).contains(&ms),
            "with a little before and after: {ms}"
        );
        assert!(p.hear(&sound(3000, 0.001)).is_empty());
        // In small parts, as a microphone gives them.
        let mut n = 0;
        for part in [sound(700, 0.3), sound(1200, 0.001)].concat().chunks(97) {
            n += p.hear(part).len();
        }
        assert_eq!(n, 1);
    }
    #[test]
    fn the_sound_becomes_what_the_speech_model_reads() {
        for from in [48_000, 44_100, 16_000, 8_000] {
            let got = Slower::new(from).make((0..from).map(|_| 0.5)).len();
            assert!(got.abs_diff(RATE) < 3, "{from}: {got}");
        }
        let w = wav(&[0.0, 1.0, -2.0]);
        assert_eq!(
            (&w[..4], &w[8..12], w.len()),
            (&b"RIFF"[..], &b"WAVE"[..], 50)
        );
        assert_eq!(i16::from_le_bytes([w[48], w[49]]), -32767);
    }
    #[test]
    fn only_a_bare_yes_is_a_yes() {
        assert_eq!(answer("Yes, please."), Some(true));
        assert_eq!(answer("Go ahead!"), Some(true));
        assert_eq!(answer("No."), Some(false));
        assert_eq!(answer("Don't."), Some(false));
        for w in [
            "yes, and delete the rest",
            "no idea what that is",
            "",
            "yesterday",
        ] {
            assert_eq!(answer(w), None, "{w}");
        }
        assert_eq!(
            joined("Write a note", "about tea."),
            "Write a note about tea."
        );
        assert_eq!(joined("Write a note", "Stop!"), "Stop!");
    }
}
