use anyhow::{Result, anyhow};
use sellect_core::{
    IpcRequest, IpcResponse, LookupCache, LookupResult, QueryKind, SOCKET_PATH, classify,
};
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixListener,
    process::Command,
};

#[tokio::main]
async fn main() -> Result<()> {
    let _ = std::fs::remove_file(SOCKET_PATH);

    let listener = UnixListener::bind(SOCKET_PATH)?;
    println!("sellectd running on {}", SOCKET_PATH);

    let last_result: Arc<Mutex<Option<LookupResult>>> = Arc::new(Mutex::new(None));
    let cache: Arc<Mutex<LookupCache>> = Arc::new(Mutex::new(LookupCache::default()));

    loop {
        let (mut stream, _) = listener.accept().await?;
        let last_result = last_result.clone();
        let cache = cache.clone();

        tokio::spawn(async move {
            let mut buf = Vec::new();
            if stream.read_to_end(&mut buf).await.is_err() {
                return;
            }

            let req: Result<IpcRequest, _> = serde_json::from_slice(&buf);

            let resp = match req {
                Ok(IpcRequest::Ping) => IpcResponse::Pong,

                Ok(IpcRequest::Lookup(r)) => match resolve_text(r.text).await {
                    Ok(text) => match handle_lookup(&text, &cache).await {
                        Ok(res) => {
                            *last_result.lock().await = Some(res.clone());
                            IpcResponse::LookupResult(res)
                        }
                        Err(e) => IpcResponse::Error(e.to_string()),
                    },
                    Err(e) => IpcResponse::Error(e.to_string()),
                },

                Ok(IpcRequest::ShowLast) => {
                    let guard = last_result.lock().await;
                    match guard.clone() {
                        Some(res) => IpcResponse::LookupResult(res),
                        None => IpcResponse::Error("no last result yet".into()),
                    }
                }

                Err(e) => IpcResponse::Error(e.to_string()),
            };

            let data = serde_json::to_vec(&resp).unwrap_or_else(|e| {
                serde_json::to_vec(&IpcResponse::Error(format!("serialize error: {e}"))).unwrap()
            });

            let _ = stream.write_all(&data).await;
        });
    }
}

async fn handle_lookup(text: &str, cache: &Mutex<LookupCache>) -> Result<LookupResult> {
    let original = text.trim().to_string();
    if original.is_empty() {
        return Err(anyhow!("empty text"));
    }

    if let Some(hit) = cache.lock().await.get(&original) {
        return Ok(hit);
    }

    let translation_pt = run_trans(&["-b", ":pt", &original]).await?;

    let definition_en = match classify(&original) {
        QueryKind::Word => {
            let def = run_trans(&["-no-ansi", ":en", &original]).await?;
            let def = truncate_lines(&def, 14);
            Some(def)
        }
        QueryKind::Phrase => None,
    };

    let res = LookupResult {
        original,
        translation_pt,
        definition_en,
    };

    // An empty translation means `trans` came back with nothing (offline, rate limited);
    // caching it would keep the bad answer for the rest of the session.
    if !res.translation_pt.is_empty() {
        cache.lock().await.insert(&res.original, res.clone());
    }

    Ok(res)
}

async fn run_trans(args: &[&str]) -> Result<String> {
    let out = Command::new("trans").args(args).output().await?;

    if !out.status.success() {
        return Err(anyhow!("trans failed (status {})", out.status));
    }

    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn truncate_lines(s: &str, max_lines: usize) -> String {
    s.lines().take(max_lines).collect::<Vec<_>>().join("\n")
}

async fn resolve_text(text: Option<String>) -> Result<String> {
    if let Some(t) = text {
        let t = t.trim().to_string();
        if t.is_empty() {
            return Err(anyhow!("empty text"));
        }
        return Ok(t);
    }

    let primary = wl_paste(true).await.unwrap_or_default();
    let primary = sanitize(&primary);
    if !primary.is_empty() {
        return Ok(primary);
    }

    let clip = wl_paste(false).await.unwrap_or_default();
    let clip = sanitize(&clip);
    if !clip.is_empty() {
        return Ok(clip);
    }

    Err(anyhow!("no selection/clipboard text found"))
}

async fn wl_paste(primary: bool) -> Result<String> {
    let mut cmd = Command::new("wl-paste");
    if primary {
        cmd.arg("-p");
    }
    let out = cmd.output().await?;

    if !out.status.success() {
        return Err(anyhow!("wl-paste failed (status {})", out.status));
    }

    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

fn sanitize(s: &str) -> String {
    let s = s.replace('\r', "");
    let s = s.lines().collect::<Vec<_>>().join(" ");
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
