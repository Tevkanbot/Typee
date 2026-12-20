use crate::compute::{has_file, npu_detected, root, verify_file, Job, CREATE_NO_WINDOW};
use serde::Serialize;
use std::{
    io::{Read, Write},
    os::windows::process::CommandExt,
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{mpsc, Mutex},
    thread,
    time::{Duration, Instant},
};

const EXECUTABLE: &str = "gigaam-v4/runtime/typee-gigaam-npu.exe";
const MAX_SAMPLES: usize = 480_000;
const MAX_REPLY: usize = 64 * 1024;
const STARTUP_TIMEOUT: Duration = Duration::from_secs(15);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(25);
const UNAVAILABLE: &str = "gigaam_npu_unavailable";
const INTEGRITY: &str = "gigaam_npu_integrity";
const FAILED: &str = "gigaam_npu_failed";
const CANCELLED: &str = "gigaam_npu_cancelled";

// Generated from the validated Full ELF packages for the fixed source model.
// Each shape's scratch layout contains the dequantized weights and workspace.
const FILES: &[(&str, u64, &str)] = &[
    (
        "preprocessor.onnx",
        456066,
        "16766f24ee0b35f680854a1798e65dfc011fe818094b3e29c9fc3a86871d3a7b",
    ),
    (
        "tokens.txt",
        843,
        "c6a37fab667d53c37e66835c90083808daa116c3993c5e93ce518b5a3896de6e",
    ),
    (
        "runtime/onnxruntime.dll",
        22668640,
        "e9feebaed867b76f741c14ae64e056a3da64a153a61994f1fb48eadc7f9b3ba8",
    ),
    (
        "native-bundles/500/design.elf",
        35962836,
        "3f033ff1912e32578a84800f68c39319b2511555c8d0ca95e8cd5a725c558246",
    ),
    (
        "native-bundles/500/scratch.bin",
        600873600,
        "efebb1cd3816b4ebe4ae3d0afe266a3f1b4dcf6568683d619b44bd8b300b3fa5",
    ),
    (
        "native-bundles/1000/design.elf",
        37395428,
        "ef90edc614fcd0389df68a24257191ee8c24a979c0359dc7434e211a479973b2",
    ),
    (
        "native-bundles/1000/scratch.bin",
        628697728,
        "2611ff6c795786a64253930d4e688bd0ae4f595fd0f852d48c7b2d2e7aa8e84d",
    ),
    (
        "native-bundles/2000/design.elf",
        39798800,
        "02595f02ae8888513c0db1230bbd1834e15875c6213e5f12c6b5cbdee687d8f0",
    ),
    (
        "native-bundles/2000/scratch.bin",
        684583552,
        "5cd9796e30a4ed472906b5d1c90e3a14388f8b3a545a80e59da0ced275b76e96",
    ),
    (
        "native-bundles/3000/design.elf",
        42225916,
        "08f142e078c5cd6e691048a1071fc18ba2604ec588556c8eb6d7e20d4c4a62fc",
    ),
    (
        "native-bundles/3000/scratch.bin",
        740231808,
        "483fc4ae1c2f8ed060c38336f5db774519ea1a1d282c4fff98e663ef6bb7a2d1",
    ),
];

static ERROR: Mutex<Option<&'static str>> = Mutex::new(None);

#[derive(Serialize)]
pub(crate) struct Status {
    pub npu_detected: bool,
    pub ready: bool,
    pub error: Option<&'static str>,
}

fn ready(root: &Path) -> bool {
    root.join(EXECUTABLE).is_file()
        && FILES
            .iter()
            .all(|(path, size, _)| has_file(&root.join("gigaam-v4").join(path), *size))
}

pub(crate) fn status() -> Status {
    Status {
        npu_detected: npu_detected(),
        ready: ready(&root()),
        error: *crate::mutex_recover::lock(&ERROR),
    }
}

pub(crate) fn clear_error() {
    *crate::mutex_recover::lock(&ERROR) = None;
}

fn record_error(error: &'static str) -> String {
    if error != CANCELLED {
        *crate::mutex_recover::lock(&ERROR) = Some(error);
    }
    error.into()
}

#[derive(Debug)]
pub struct Recognizer {
    process: Option<Process>,
}

impl Recognizer {
    pub(crate) fn open() -> Result<Self, String> {
        let process = Process::open(|| false).map_err(record_error)?;
        clear_error();
        Ok(Self {
            process: Some(process),
        })
    }

    pub(crate) fn transcribe(
        &mut self,
        sample_rate: u32,
        samples: &[f32],
        cancelled: impl Fn() -> bool,
    ) -> Result<String, String> {
        if cancelled() {
            return Err(CANCELLED.into());
        }
        if sample_rate != 16_000
            || samples.len() > MAX_SAMPLES
            || samples.iter().any(|sample| !sample.is_finite())
        {
            return Err(FAILED.into());
        }
        if samples.is_empty() {
            return Ok(String::new());
        }
        if self.process.is_none() {
            self.process = Some(Process::open(&cancelled).map_err(record_error)?);
        }
        let process = self.process.as_mut().expect("process opened");
        let (sender, receiver) = mpsc::channel();
        let request = Request {
            samples: samples.to_vec(),
            reply: sender,
        };
        let outcome = process
            .requests
            .as_ref()
            .ok_or(FAILED)
            .and_then(|requests| requests.send(request).map_err(|_| FAILED))
            .and_then(|()| receive(receiver, REQUEST_TIMEOUT, cancelled));
        match outcome {
            Ok(text) => {
                clear_error();
                Ok(text)
            }
            Err(error) => {
                // A failed or cancelled request can leave a partial message on
                // either pipe. Discard the whole process before a subsequent call.
                self.process.take();
                Err(record_error(error))
            }
        }
    }
}

type Reply = Result<String, &'static str>;
struct Request {
    samples: Vec<f32>,
    reply: mpsc::Sender<Reply>,
}

#[derive(Debug)]
struct Process {
    child: Child,
    job: Option<Job>,
    requests: Option<mpsc::Sender<Request>>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Process {
    fn open(cancelled: impl Fn() -> bool) -> Result<Self, &'static str> {
        let root = std::path::absolute(root()).map_err(|_| UNAVAILABLE)?;
        if !npu_detected() || !ready(&root) {
            return Err(UNAVAILABLE);
        }
        let model = root.join("gigaam-v4");
        for (path, _, expected) in FILES {
            if cancelled() {
                return Err(CANCELLED);
            }
            if !verify_file(&model.join(path), expected) {
                return Err(INTEGRITY);
            }
        }
        if cancelled() {
            return Err(CANCELLED);
        }
        let mut child = Command::new(root.join(EXECUTABLE))
            .arg(&model)
            .current_dir(model.join("runtime"))
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| UNAVAILABLE)?;
        let job = match Job::attach(&child) {
            Ok(job) => job,
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(UNAVAILABLE);
            }
        };
        let (sender, receiver) = mpsc::channel();
        let (requests, requests_rx) = mpsc::channel();
        let stdin = child.stdin.take().expect("piped stdin");
        let stdout = child.stdout.take().expect("piped stdout");
        let mut process = Self {
            child,
            job: Some(job),
            requests: Some(requests),
            worker: None,
        };
        let worker = thread::Builder::new()
            .name("gigaam-npu-io".into())
            .spawn(move || {
                serve(stdin, stdout, sender, requests_rx);
            })
            .map_err(|_| UNAVAILABLE)?;
        process.worker = Some(worker);
        let ready = receive(receiver, STARTUP_TIMEOUT, cancelled)?;
        if !ready.is_empty() {
            return Err(FAILED);
        }
        Ok(process)
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        self.requests.take();
        self.job.take();
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn receive(
    receiver: mpsc::Receiver<Reply>,
    timeout: Duration,
    cancelled: impl Fn() -> bool,
) -> Reply {
    let deadline = Instant::now() + timeout;
    loop {
        if cancelled() {
            return Err(CANCELLED);
        }
        if Instant::now() >= deadline {
            return Err(FAILED);
        }
        match receiver.recv_timeout(POLL) {
            Ok(reply) => return reply,
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(FAILED),
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
        }
    }
}

fn response(stdout: &mut impl Read) -> Reply {
    let mut header = [0; 8];
    stdout.read_exact(&mut header).map_err(|_| FAILED)?;
    let status = u32::from_le_bytes(header[..4].try_into().expect("header"));
    let length = u32::from_le_bytes(header[4..].try_into().expect("header")) as usize;
    if length > MAX_REPLY {
        return Err(FAILED);
    }
    let mut text = vec![0; length];
    stdout.read_exact(&mut text).map_err(|_| FAILED)?;
    if status != 0 {
        return Err(FAILED);
    }
    String::from_utf8(text).map_err(|_| FAILED)
}

fn send_audio(stdin: &mut impl Write, samples: &[f32]) -> std::io::Result<()> {
    stdin.write_all(&(samples.len() as u32).to_le_bytes())?;
    // The converter requires float32 little-endian PCM. This is bounded
    // by MAX_SAMPLES and leaves the application audio buffer in Rust ownership.
    let mut bytes = Vec::with_capacity(samples.len() * 4);
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    stdin.write_all(&bytes)?;
    stdin.flush()
}

fn serve(
    mut stdin: ChildStdin,
    mut stdout: ChildStdout,
    ready: mpsc::Sender<Reply>,
    requests: mpsc::Receiver<Request>,
) {
    let startup = response(&mut stdout);
    let succeeded = startup.is_ok();
    if ready.send(startup).is_err() || !succeeded {
        return;
    }
    for request in requests {
        let result = send_audio(&mut stdin, &request.samples)
            .map_err(|_| FAILED)
            .and_then(|()| response(&mut stdout));
        let succeeded = result.is_ok();
        if request.reply.send(result).is_err() || !succeeded {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_protocol_rejects_truncated_or_oversized_messages() {
        let mut valid = &b"\0\0\0\0\x03\0\0\0abc"[..];
        assert_eq!(response(&mut valid), Ok("abc".into()));
        let mut truncated = &b"\0\0\0\0\x03\0\0\0ab"[..];
        assert_eq!(response(&mut truncated), Err(FAILED));
        let mut oversized = &b"\0\0\0\0\x01\0\x01\0"[..];
        assert_eq!(response(&mut oversized), Err(FAILED));
        let mut runtime_error = &b"\x01\0\0\0\x03\0\0\0err"[..];
        assert_eq!(response(&mut runtime_error), Err(FAILED));
    }

    #[test]
    fn request_uses_little_endian_float_pcm() {
        let mut bytes = vec![];
        send_audio(&mut bytes, &[1.0, -0.5]).unwrap();
        assert_eq!(&bytes, b"\x02\0\0\0\0\0\x80\x3f\0\0\0\xbf");
    }

    #[test]
    #[ignore = "requires provisioned XDNA 2 packages and physical NPU"]
    fn real_gigaam_npu_accepts_audio_and_recovers_after_cancellation() {
        let path = root().join("gigaam-v4/native-bundles/1000/audio.f32");
        let bytes = std::fs::read(path).unwrap();
        let samples: Vec<_> = bytes
            .chunks_exact(4)
            .map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap()))
            .collect();
        let mut model = Recognizer::open().unwrap();
        let first = model.transcribe(16_000, &samples, || false).unwrap();
        assert!(
            first.contains("25 files to GitHub"),
            "Unexpected transcription"
        );
        let second = model.transcribe(16_000, &samples, || false).unwrap();
        assert_eq!(first, second);
        let started = Instant::now();
        let result = model.transcribe(16_000, &samples, || {
            started.elapsed() > Duration::from_millis(50)
        });
        assert_eq!(result, Err(CANCELLED.into()));
        assert!(model.process.is_none());
        assert_eq!(model.transcribe(16_000, &samples, || false).unwrap(), first);
    }
}
