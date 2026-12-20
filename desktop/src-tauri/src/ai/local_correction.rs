//! Optional, bounded local Qwen correction. The runtimes are provisioned
//! separately; dictation does not download them or contact a remote server.
use super::step::{AiStatus, CallOutcome};
use serde::Serialize;
use serde_json::Value;
use std::time::Instant;

// Speech language: both prompts are instructions for the correction model.
pub(crate) const PROMPT: &str = "Исправь только ошибки распознавания, грамматику, орфографию и пунктуацию. Сохрани язык, смысл, числа, имена, названия файлов и технические термины. Верни только исправленный текст. Correct the transcript without changing meaning or facts.";
const GEC_PROMPT: &str = "Отформатируй текст голосового ввода: расставь пунктуацию и заглавные буквы, разбей на абзацы, исправь опечатки и орфографические ошибки. Сохрани язык, слова и смысл, ничего не добавляй от себя.";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Model {
    #[default]
    Qwen3,
    Gec,
}

impl Model {
    pub(crate) fn from_config(ai: &Value) -> Self {
        match ai.get("local_correction_model").and_then(Value::as_str) {
            Some("gec") => Self::Gec,
            _ => Self::Qwen3,
        }
    }

    fn tag(self) -> &'static str {
        match self {
            Self::Qwen3 => "qwen3:0.6b",
            Self::Gec => "qwen3.5:0.8b",
        }
    }

    pub(crate) fn prompt(self) -> &'static str {
        match self {
            Self::Qwen3 => PROMPT,
            Self::Gec => GEC_PROMPT,
        }
    }

    fn display_name(self) -> &'static str {
        match self {
            Self::Qwen3 => "Qwen3 0.6B",
            Self::Gec => "Qwen3.5 0.8B GEC",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Device {
    Cpu,
    Npu,
}

impl Device {
    pub(crate) fn from_config(ai: &Value) -> Option<Self> {
        if !cfg!(windows)
            || ai
                .get("pipeline_mode")
                .and_then(Value::as_str)
                .unwrap_or("local")
                != "local"
        {
            return None;
        }
        match ai.get("local_correction_device").and_then(Value::as_str) {
            Some("cpu") => Some(Self::Cpu),
            Some("npu") => Some(Self::Npu),
            _ => None,
        }
    }

    fn provider(self) -> &'static str {
        match self {
            Self::Cpu => "llama.cpp",
            Self::Npu => "FastFlowLM",
        }
    }
}

#[derive(Default, Serialize)]
pub(crate) struct Status {
    npu_detected: bool,
    npu_ready: bool,
    cpu_ready: bool,
    gec_npu_ready: bool,
    gec_cpu_ready: bool,
    loaded_device: Option<Device>,
    last_device: Option<Device>,
    last_model: Option<Model>,
    error: Option<&'static str>,
}

pub(crate) fn status() -> Status {
    #[cfg(windows)]
    {
        runtime::status()
    }
    #[cfg(not(windows))]
    {
        Status::default()
    }
}

pub(crate) fn preload(device: Device, model: Model) {
    #[cfg(windows)]
    tauri::async_runtime::spawn(async move { runtime::preload(device, model).await });
    #[cfg(not(windows))]
    let _ = (device, model);
}

pub(crate) fn shutdown() {
    #[cfg(windows)]
    runtime::shutdown();
}

pub(crate) fn release_if_idle() {
    #[cfg(windows)]
    runtime::release_if_idle();
}

pub(crate) async fn correct(text: &str, device: Device, ai: &Value) -> CallOutcome {
    let started = Instant::now();
    let model = Model::from_config(ai);
    let timeout = ai
        .get("local_correction_timeout_seconds")
        .and_then(Value::as_u64)
        .unwrap_or(12)
        .clamp(2, 30);
    let mut status = AiStatus {
        mode: "local".into(),
        provider: device.provider().into(),
        model: model.display_name().into(),
        enabled: true,
        attempted: true,
        timeout_seconds: timeout,
        ..Default::default()
    };
    // Both provisioned models have a small context window. Leave room for the
    // system message and complete output, including dense Russian tokenization.
    let result: Result<(String, Device), &'static str> = if text.chars().count() > 900 {
        status.attempted = false;
        Err("local_correction_input_too_long")
    } else {
        #[cfg(windows)]
        {
            runtime::complete(text, device, model, std::time::Duration::from_secs(timeout)).await
        }
        #[cfg(not(windows))]
        {
            Err("local_correction_unavailable")
        }
    };
    status.elapsed_seconds = started.elapsed().as_secs_f64();
    let final_text = match result {
        Ok((answer, actual)) => {
            status.provider = actual.provider().into();
            status.attempts = if actual == device { 1 } else { 2 };
            if conservative_edit(text, &answer) {
                status.used = true;
                status.output_length = Some(answer.chars().count());
                answer
            } else {
                status.skipped_reason = "local_correction_unsafe_edit".into();
                status.fallback = true;
                text.to_owned()
            }
        }
        Err(reason) => {
            status.skipped_reason = reason.into();
            status.fallback = true;
            text.to_owned()
        }
    };
    CallOutcome {
        text: final_text,
        status,
        late: None,
    }
}

// Small language models sometimes turn instructions into statements or drop
// a word while preserving every number. Permit punctuation and nearby word
// forms, rejecting reordered, added, or deleted words and protected spans.
fn conservative_edit(input: &str, output: &str) -> bool {
    use std::sync::LazyLock;
    static WORD: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"[\p{L}\p{N}]+(?:['’][\p{L}]+)*").unwrap());
    static NUMBER: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"[+−-]?[0-9]+(?:[.,:/-][0-9]+)*").unwrap());
    static LATIN_NAME: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"\b[A-Z][A-Za-z0-9_-]+\b").unwrap());
    let words = |text: &str| {
        WORD.find_iter(text)
            .map(|m| m.as_str().to_lowercase().replace(['\'', '’'], ""))
            .collect::<Vec<_>>()
    };
    let before = words(input);
    let after = words(output);
    !after.is_empty()
        && before.len() == after.len()
        && NUMBER
            .find_iter(input)
            .map(|m| m.as_str())
            .eq(NUMBER.find_iter(output).map(|m| m.as_str()))
        && LATIN_NAME
            .find_iter(input)
            .all(|m| output.contains(m.as_str()))
        && super::fidelity::altered_meaning(input, output).is_none()
        && crate::text_protection::technical_spans(input)
            .iter()
            .all(|span| output.contains(&input[span.clone()]))
        && before.iter().zip(&after).all(|(a, b)| {
            a == b
                || (!a.chars().any(|c| c.is_numeric())
                    && !b.chars().any(|c| c.is_numeric())
                    && a.chars().count() >= 4
                    && b.chars().count() >= 4
                    && (!b.chars().any(|c| matches!(c, 'а'..='я' | 'ё'))
                        || crate::spelling::known_russian_word(b))
                    && close_word(a, b))
        })
}

fn close_word(a: &str, b: &str) -> bool {
    let b: Vec<_> = b.chars().collect();
    let mut row: Vec<_> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let old = row[j + 1];
            row[j + 1] = (old + 1)
                .min(row[j] + 1)
                .min(diagonal + usize::from(ca != *cb));
            diagonal = old;
        }
    }
    row[b.len()] <= 2
}

#[cfg(windows)]
mod runtime {
    use super::*;
    use crate::compute::{has_file, npu_detected, root, verify_file, Job, CREATE_NO_WINDOW};
    use std::{
        net::TcpListener,
        os::windows::process::CommandExt,
        path::Path,
        process::{Child, Command, Stdio},
        sync::Mutex,
        time::Duration,
    };
    const IDLE: Duration = Duration::from_secs(60);
    static REQUEST: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    static STATE: Mutex<State> = Mutex::new(State {
        server: None,
        last_device: None,
        last_model: None,
        error: None,
    });

    struct State {
        server: Option<Server>,
        last_device: Option<Device>,
        last_model: Option<Model>,
        error: Option<&'static str>,
    }

    struct Server {
        child: Child,
        _job: Job,
        device: Device,
        model: Model,
        port: u16,
        touched: Instant,
    }

    impl Drop for Server {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    fn executable(device: Device, model: Model) -> &'static str {
        match (device, model) {
            (Device::Cpu, _) => "llama-cpu/llama-server.exe",
            (Device::Npu, Model::Qwen3) => "flm-runtime/flm.exe",
            (Device::Npu, Model::Gec) => "qwen-gec/runtime/flm.exe",
        }
    }

    fn model_files(device: Device, model: Model) -> &'static [(&'static str, u64, &'static str)] {
        match (device, model) {
            (Device::Npu, Model::Qwen3) => &[
                (
                    "flm/models/Qwen3-0.6B-NPU2/config.json",
                    869,
                    "8a5ec72f5c96766168a4024f88d70841ae341900a0c84fd4fd23f8eeae16c6a7",
                ),
                (
                    "flm/models/Qwen3-0.6B-NPU2/model.q4nx",
                    683820832,
                    "db8dec4dff653817218ff920c5d25d28d1805512906485e654f03980053fa667",
                ),
                (
                    "flm/models/Qwen3-0.6B-NPU2/tokenizer_config.json",
                    10055,
                    "51015f78470ac7f7b8c128a6b6ee31a0081285a453db4caba9d46104063908a2",
                ),
                (
                    "flm/models/Qwen3-0.6B-NPU2/tokenizer.json",
                    11422654,
                    "aeb13307a71acd8fe81861d94ad54ab689df773318809eed3cbe794b4492dae4",
                ),
            ],
            (Device::Cpu, Model::Qwen3) => &[(
                "qwen-cpu/Qwen3-0.6B-Q4_1.gguf",
                506330528,
                "459dad8b75080ce0c96ba2ed7514887f942bd9739c40aad0923ba324c34fb25e",
            )],
            (Device::Cpu, Model::Gec) => &[(
                "qwen-gec/Qwen3.5-0.8B-GEC-KAZ-RUS-ENG.Q4_0.gguf",
                563035616,
                "893f573db88f587e823b66847e06049cdb3029eff6177d92f6577179f7178871",
            )],
            (Device::Npu, Model::Gec) => &[
                (
                    "qwen-gec/flm/models/Qwen3.5-0.8B-NPU2/config.json",
                    1853,
                    "60262a8c98d8d624e8b035ef2e1416371ac327ab345d4afb838cb08d488894c4",
                ),
                (
                    "qwen-gec/flm/models/Qwen3.5-0.8B-NPU2/model.q4nx",
                    560985936,
                    "11a2386c8cdb15d7214206251a3123ad6911bfc42721743585f3fa5fca6ffc03",
                ),
                (
                    "qwen-gec/flm/models/Qwen3.5-0.8B-NPU2/tokenizer_config.json",
                    16788,
                    "485aad30cae5f2280d6050a01f9160c435ee5aeabaf4fda7dd59b76ccc8b1f4c",
                ),
                (
                    "qwen-gec/flm/models/Qwen3.5-0.8B-NPU2/tokenizer.json",
                    12807982,
                    "5f9e4d4901a92b997e463c1f46055088b6cca5ca61a6522d1b9f64c4bb81cb42",
                ),
                (
                    "qwen-gec/flm/models/Qwen3.5-0.8B-NPU2/chat_template.jinja",
                    7545,
                    "0537aa8f59cf80f23dfd42253649959caf944d50f4214ce6b3efb766ce0bd079",
                ),
                (
                    "qwen-gec/runtime/model_list.json",
                    105084,
                    "3c1ae7d62699518e2406e92874ae783f5bcd8cdf3b09d2ecaab8b709219f84ee",
                ),
                (
                    "qwen-gec/runtime/model_info.json",
                    195320,
                    "97ab20898fedaa372500c003e39809a4a97880a66195a53ff5076e10af7a4284",
                ),
            ],
        }
    }

    fn ready(root: &Path, device: Device, model: Model) -> bool {
        root.join(executable(device, model)).is_file()
            && model_files(device, model)
                .iter()
                .all(|(path, bytes, _)| has_file(&root.join(path), *bytes))
    }

    fn verify_model(root: &Path, device: Device, model: Model) -> bool {
        model_files(device, model)
            .iter()
            .all(|(path, _, expected)| verify_file(&root.join(path), expected))
    }
    pub(super) fn status() -> Status {
        let root = root();
        let state = crate::mutex_recover::lock(&STATE);
        Status {
            npu_detected: npu_detected(),
            npu_ready: ready(&root, Device::Npu, Model::Qwen3),
            cpu_ready: ready(&root, Device::Cpu, Model::Qwen3),
            gec_npu_ready: ready(&root, Device::Npu, Model::Gec),
            gec_cpu_ready: ready(&root, Device::Cpu, Model::Gec),
            loaded_device: state.server.as_ref().map(|s| s.device),
            last_device: state.last_device,
            last_model: state.last_model,
            error: state.error,
        }
    }

    pub(super) fn shutdown() {
        let server = crate::mutex_recover::lock(&STATE).server.take();
        drop(server);
    }

    pub(super) fn release_if_idle() {
        if let Ok(_request) = REQUEST.try_lock() {
            shutdown();
        }
    }

    fn spawn(device: Device, model: Model) -> Result<Server, &'static str> {
        let root = root();
        let root = std::path::absolute(root).map_err(|_| "local_correction_unavailable")?;
        if !ready(&root, device, model) || (device == Device::Npu && !npu_detected()) {
            return Err("local_correction_unavailable");
        }
        let port = TcpListener::bind(("127.0.0.1", 0))
            .and_then(|l| l.local_addr())
            .map_err(|_| "local_correction_unavailable")?
            .port();
        let mut command = match device {
            Device::Npu => {
                let mut cmd = Command::new(root.join(executable(device, model)));
                cmd.args([
                    "serve",
                    model.tag(),
                    "--backend",
                    "flm",
                    "--ctx-len",
                    "2048",
                    "--pmode",
                    "balanced",
                    "--prefix-slots",
                    "0",
                    "--cors",
                    "0",
                    "--q-len",
                    "1",
                    "--socket",
                    "1",
                ])
                .env(
                    "FLM_MODEL_PATH",
                    root.join(match model {
                        Model::Qwen3 => "flm",
                        Model::Gec => "qwen-gec/flm",
                    }),
                )
                .env("FLM_DISABLE_UPDATE_CHECK", "1");
                cmd
            }
            Device::Cpu => {
                let mut cmd = Command::new(root.join(executable(device, model)));
                cmd.arg("--model")
                    .arg(root.join(model_files(device, model)[0].0))
                    .args([
                        "--alias",
                        model.tag(),
                        "--ctx-size",
                        "2048",
                        "--n-gpu-layers",
                        "0",
                        "--threads",
                        "8",
                        "--parallel",
                        "1",
                        "--no-warmup",
                    ]);
                cmd
            }
        };
        for (name, dir) in [
            ("TEMP", "temp"),
            ("TMP", "temp"),
            ("USERPROFILE", "profile"),
            ("APPDATA", "appdata"),
            ("LOCALAPPDATA", "localappdata"),
            ("HF_HOME", "hf"),
        ] {
            let path = root.join(dir);
            std::fs::create_dir_all(&path).map_err(|_| "local_correction_unavailable")?;
            command.env(name, path);
        }
        let mut child = command
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            .current_dir(root)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "local_correction_unavailable")?;
        let job = match Job::attach(&child).map_err(|_| "local_correction_unavailable") {
            Ok(job) => job,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        };
        Ok(Server {
            child,
            _job: job,
            device,
            model,
            port,
            touched: Instant::now(),
        })
    }

    // A cancelled or failed request must terminate the child rather than leave
    // an inference running or let another request consume a poisoned context.
    struct Lease {
        port: u16,
        keep: bool,
    }

    impl Drop for Lease {
        fn drop(&mut self) {
            let mut state = crate::mutex_recover::lock(&STATE);
            if let Some(server) = state.server.as_mut().filter(|s| s.port == self.port) {
                if self.keep {
                    server.touched = Instant::now();
                } else {
                    state.server.take();
                }
            }
        }
    }

    async fn acquire(device: Device, model: Model) -> Result<Lease, &'static str> {
        let reuse = crate::mutex_recover::lock(&STATE)
            .server
            .as_mut()
            .is_some_and(|s| {
                s.device == device && s.model == model && matches!(s.child.try_wait(), Ok(None))
            });
        if !reuse {
            let old = crate::mutex_recover::lock(&STATE).server.take();
            drop(old);
            let root = root();
            if !ready(&root, device, model) || (device == Device::Npu && !npu_detected()) {
                return Err("local_correction_unavailable");
            }
            if !tokio::task::spawn_blocking(move || verify_model(&root, device, model))
                .await
                .unwrap_or(false)
            {
                return Err("local_correction_checksum");
            }
            let mut state = crate::mutex_recover::lock(&STATE);
            state.server = Some(spawn(device, model)?);
            let port = state.server.as_ref().unwrap().port;
            tokio::spawn(async move {
                let mut wait = IDLE;
                loop {
                    tokio::time::sleep(wait).await;
                    let _request = REQUEST.lock().await;
                    let mut state = crate::mutex_recover::lock(&STATE);
                    match state.server.as_ref().filter(|s| s.port == port) {
                        Some(s) if s.touched.elapsed() >= IDLE => {
                            state.server.take();
                            break;
                        }
                        Some(s) => {
                            wait = IDLE.saturating_sub(s.touched.elapsed());
                        }
                        None => break,
                    }
                }
            });
        }
        let port = crate::mutex_recover::lock(&STATE)
            .server
            .as_ref()
            .ok_or("local_correction_unavailable")?
            .port;
        Ok(Lease { port, keep: false })
    }

    fn client() -> Result<reqwest::Client, &'static str> {
        crate::http_client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_millis(300))
            .build()
            .map_err(|_| "local_correction_unavailable")
    }

    #[cfg(test)]
    #[test]
    fn local_client_initializes_the_application_crypto_provider() {
        assert!(client().is_ok());
    }

    async fn wait_ready(
        client: &reqwest::Client,
        lease: &Lease,
        model: Model,
    ) -> Result<(), &'static str> {
        let endpoint = format!("http://127.0.0.1:{}/v1/models", lease.port);
        loop {
            let running = crate::mutex_recover::lock(&STATE)
                .server
                .as_mut()
                .is_some_and(|s| s.port == lease.port && matches!(s.child.try_wait(), Ok(None)));
            if !running {
                return Err("local_correction_unavailable");
            }
            if let Ok(response) = client
                .get(&endpoint)
                .timeout(Duration::from_millis(300))
                .send()
                .await
            {
                if response.status().is_success()
                    && response
                        .json::<Value>()
                        .await
                        .ok()
                        .and_then(|v| v["data"].as_array().cloned())
                        .is_some_and(|models| models.iter().any(|m| m["id"] == model.tag()))
                {
                    return Ok(());
                }
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    async fn run(text: &str, device: Device, model: Model) -> Result<String, &'static str> {
        let client = client()?;
        let mut lease = acquire(device, model).await?;
        wait_ready(&client, &lease, model).await?;
        let endpoint = format!("http://127.0.0.1:{}/v1/chat/completions", lease.port);
        let response = client.post(endpoint).json(&serde_json::json!({
            "model": model.tag(), "messages": [{"role":"system", "content": model.prompt()}, {"role":"user", "content":text}],
            "max_tokens": 768, "temperature":0, "think":false, "chat_template_kwargs":{"enable_thinking":false}
        })).send().await.map_err(|_| "local_correction_failed")?;
        let response: Value = response
            .error_for_status()
            .map_err(|_| "local_correction_failed")?
            .json()
            .await
            .map_err(|_| "local_correction_failed")?;
        let choice = &response["choices"][0];
        if choice["finish_reason"] != "stop" {
            return Err("local_correction_failed");
        }
        let result = choice["message"]["content"]
            .as_str()
            .ok_or("local_correction_failed")?
            .trim()
            .to_owned();
        lease.keep = true;
        Ok(result)
    }

    pub(super) async fn preload(device: Device, model: Model) {
        let Ok(_request) = REQUEST.try_lock() else {
            return;
        };
        let result = tokio::time::timeout(Duration::from_secs(8), async {
            let client = client()?;
            let mut lease = acquire(device, model).await?;
            wait_ready(&client, &lease, model).await?;
            lease.keep = true;
            Ok::<_, &'static str>(())
        })
        .await;
        crate::mutex_recover::lock(&STATE).error = match result {
            Ok(Ok(())) => None,
            Ok(Err(reason)) => Some(reason),
            Err(_) => Some("provider_timeout"),
        };
    }

    pub(super) async fn complete(
        text: &str,
        device: Device,
        model: Model,
        timeout: Duration,
    ) -> Result<(String, Device), &'static str> {
        let result = tokio::time::timeout(timeout, async {
            let _request = REQUEST.lock().await;
            let first = if device == Device::Npu
                && ready(&root(), Device::Cpu, model)
                && timeout > Duration::from_secs(5)
            {
                tokio::time::timeout(timeout - Duration::from_secs(3), run(text, device, model))
                    .await
                    .unwrap_or(Err("provider_timeout"))
            } else {
                run(text, device, model).await
            };
            match first {
                Ok(answer) => Ok((answer, device)),
                Err(_) if device == Device::Npu => run(text, Device::Cpu, model)
                    .await
                    .map(|answer| (answer, Device::Cpu)),
                Err(reason) => Err(reason),
            }
        })
        .await
        .unwrap_or(Err("provider_timeout"));
        let mut state = crate::mutex_recover::lock(&STATE);
        match &result {
            Ok((_, actual)) => {
                state.last_device = Some(*actual);
                state.last_model = Some(model);
                state.error = (*actual != device).then_some("local_correction_npu_fallback");
            }
            Err(reason) => {
                state.error = Some(reason);
                state.last_device = None;
                state.last_model = None;
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn correction_is_opt_in_and_limited_to_local_pipeline() {
        assert_eq!(Device::from_config(&serde_json::json!({})), None);
        assert_eq!(
            Device::from_config(&serde_json::json!({"local_correction_device": "off"})),
            None
        );
        for mode in ["hybrid", "cloud"] {
            assert_eq!(
                Device::from_config(&serde_json::json!({
                    "pipeline_mode": mode, "local_correction_device": "npu"
                })),
                None
            );
        }
        #[cfg(windows)]
        for (name, device) in [("cpu", Device::Cpu), ("npu", Device::Npu)] {
            assert_eq!(
                Device::from_config(&serde_json::json!({"local_correction_device": name})),
                Some(device)
            );
        }
    }

    #[test]
    fn rejects_dropped_words_numbers_and_terms() {
        assert!(!conservative_edit(
            "проверь версию 0.1.0 температура 36,6 градусов и 128 ГБ",
            "версия 0.1.0 температура 36,6 градуса и 128 ГБ"
        ));
        assert!(!conservative_edit(
            "не меняй конфигурацию Docker Compose",
            "измени конфигурацию Docker Compose"
        ));
        assert!(!conservative_edit(
            "send config.json to API v2",
            "send config.xml to API v3"
        ));
        assert!(!conservative_edit(
            "Что дева с трепетом любви",
            "Что дева с трепетой любви"
        ));
    }

    #[test]
    fn accepts_punctuation_spelling_and_inflection() {
        assert!(conservative_edit(
            "завтра в три часа я отправлю 25 файлов в GitHub",
            "Завтра в три часа я отправлю 25 файлов в GitHub."
        ));
        assert!(conservative_edit(
            "Мы вчера пришёл в офис и обсудили отчёт.",
            "Мы вчера пришли в офис и обсудили отчёт."
        ));
        assert!(conservative_edit(
            "She dont know where the 15 files are",
            "She doesn't know where the 15 files are."
        ));
    }
}
