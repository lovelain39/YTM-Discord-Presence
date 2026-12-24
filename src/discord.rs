use crate::Activity;
use serde_json::{Value, json};
use std::{io, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::windows::named_pipe::{ClientOptions, NamedPipeClient},
    sync::watch,
    time::{Instant, interval, sleep, timeout},
};

const LIMIT: Duration = Duration::from_secs(5);
type Tracks = watch::Receiver<Option<Activity>>;

async fn write(out: &mut (impl AsyncWrite + Unpin), opcode: u32, body: &[u8]) -> io::Result<()> {
    let mut packet = Vec::with_capacity(8 + body.len());
    packet.extend(opcode.to_le_bytes());
    packet.extend((body.len() as u32).to_le_bytes());
    packet.extend(body);
    timeout(LIMIT, out.write_all(&packet)).await?
}

async fn read(input: &mut (impl AsyncRead + Unpin)) -> io::Result<(u32, Vec<u8>)> {
    let op = input.read_u32_le().await?;
    let len = input.read_u32_le().await?;
    if len > 1024 * 1024 {
        return Err(io::Error::other("oversized Discord frame"));
    }
    let mut body = vec![0; len as usize];
    input.read_exact(&mut body).await?;
    Ok((op, body))
}

async fn handshake(pipe: &mut NamedPipeClient, id: &str) -> io::Result<()> {
    let hello = json!({"v": 1, "client_id": id});
    write(pipe, 0, hello.to_string().as_bytes()).await?;
    loop {
        let (op, body) = read(pipe).await?;
        match op {
            3 => write(pipe, 4, &body).await?,
            1 if serde_json::from_slice::<Value>(&body)?["evt"] == "READY" => return Ok(()),
            _ => return Err(io::Error::other("Discord not ready")),
        }
    }
}

async fn session(pipe: NamedPipeClient, tracks: &Tracks) -> io::Result<()> {
    let (mut input, mut out) = tokio::io::split(pipe);
    let mut tick = interval(Duration::from_millis(500));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut last: Option<Activity> = None;
    let mut sent = Instant::now();
    let mut nonce = 0u64;
    let mut waiting = false;
    loop {
        // Keep the same read future across ticks: Discord may split a frame.
        let frame = read(&mut input);
        tokio::pin!(frame);
        let (op, body) = loop {
            tokio::select! {
                packet = &mut frame => break packet?,
                _ = tick.tick() => {
                    if waiting {
                        if sent.elapsed() >= LIMIT {
                            return Err(io::Error::other("Discord response timeout"));
                        }
                        continue;
                    }
                    let current = tracks.borrow().clone()
                        .filter(|a| a.fresh() && a.playing && crate::panel::sharing());
                    let publish = match (&current, &last) {
                        (None, None) => false,
                        (Some(a), Some(b)) => a.changed(b) || sent.elapsed().as_secs() >= 15,
                        _ => true,
                    };
                    if publish {
                        nonce += 1;
                        let cmd = json!({
                            "cmd":"SET_ACTIVITY", "nonce":nonce.to_string(),
                            "args":{"pid":std::process::id(), "activity":current.as_ref().map(Activity::payload)}
                        });
                        write(&mut out, 1, cmd.to_string().as_bytes()).await?;
                        last = current;
                        sent = Instant::now();
                        waiting = true;
                    }
                }
            }
        };
        match op {
            1 => {
                let reply: Value = serde_json::from_slice(&body)?;
                if reply["evt"] == "ERROR" {
                    return Err(io::Error::other("Discord rejected activity"));
                }
                if reply["nonce"] == nonce.to_string() {
                    waiting = false;
                }
            }
            3 => write(&mut out, 4, &body).await?,
            4 => (),
            _ => return Err(io::Error::other("Discord disconnected")),
        }
    }
}

pub async fn run(id: String, tracks: Tracks, prefix: String) {
    loop {
        for n in 0..10 {
            let Ok(mut pipe) = ClientOptions::new().open(format!("{prefix}{n}")) else {
                continue;
            };
            if let Ok(Ok(())) = timeout(LIMIT, handshake(&mut pipe, &id)).await {
                crate::tray::connected(true);
                let _ = session(pipe, &tracks).await;
                crate::tray::connected(false);
                break;
            }
        }
        sleep(Duration::from_secs(3)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::{
        TcpListener, TcpStream,
        windows::named_pipe::{NamedPipeServer, ServerOptions},
    };

    async fn post(addr: std::net::SocketAddr, origin: &str, body: Value, status: u16) {
        let mut socket = TcpStream::connect(addr).await.unwrap();
        let body = body.to_string();
        let req = format!(
            "POST /track HTTP/1.1\r\nHost: {addr}\r\nOrigin: {origin}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        socket.write_all(req.as_bytes()).await.unwrap();
        let mut response = String::new();
        socket.read_to_string(&mut response).await.unwrap();
        assert!(
            response.starts_with(&format!("HTTP/1.1 {status}")),
            "{response}"
        );
    }

    async fn accept(name: &str) -> NamedPipeServer {
        let mut pipe = ServerOptions::new().create(name).unwrap();
        pipe.connect().await.unwrap();
        let (op, hello) = read(&mut pipe).await.unwrap();
        assert_eq!(op, 0);
        assert_eq!(
            serde_json::from_slice::<Value>(&hello).unwrap()["client_id"],
            "12345678901234567"
        );
        write(&mut pipe, 1, br#"{"evt":"READY"}"#).await.unwrap();
        pipe
    }

    async fn activity(pipe: &mut NamedPipeServer) -> Value {
        let (op, bytes) = read(pipe).await.unwrap();
        assert_eq!(op, 1);
        let cmd: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(cmd["cmd"], "SET_ACTIVITY");
        let ack = json!({"nonce":cmd["nonce"],"cmd":"SET_ACTIVITY"});
        write(pipe, 1, ack.to_string().as_bytes()).await.unwrap();
        cmd["args"]["activity"].clone()
    }

    #[tokio::test]
    async fn late_discord_restart_and_pause() {
        timeout(Duration::from_secs(14), async {
            let prefix = format!(r"\\.\pipe\ytm-test-{}-",std::process::id());
            let name = format!("{prefix}7");
            let (tx, rx) = watch::channel(None);
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            tokio::spawn(async move { axum::serve(listener, crate::router(tx)).await.unwrap() });
            tokio::spawn(run("12345678901234567".into(), rx, prefix));
            let origin = "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
            let track = json!({"playing":true,"title":"Музыка","artist":"Artist","duration":180,"current_time":5});
            post(addr,origin,track,204).await;
            post(addr,"https://example.org",json!({}),403).await;
            let mut pipe = accept(&name).await;
            let first = activity(&mut pipe).await;
            assert_eq!(first["details"],"Музыка");
            assert_eq!(first["timestamps"]["end"].as_u64().unwrap() - first["timestamps"]["start"].as_u64().unwrap(),180000);
            drop(pipe);
            let mut pipe = accept(&name).await;
            assert_eq!(activity(&mut pipe).await,first);
            post(addr,origin,json!({"playing":false,"title":"Музыка"}),204).await;
            assert!(activity(&mut pipe).await.is_null());
        }).await.unwrap();
    }
}
