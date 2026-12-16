use serde_json::json;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn nonce() -> String {
    format!("{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())
}

fn send_frame(pipe: &mut File, opcode: u32, payload: &str) -> io::Result<()> {
    pipe.write_all(&opcode.to_le_bytes())?;
    pipe.write_all(&(payload.len() as u32).to_le_bytes())?;
    pipe.write_all(payload.as_bytes())?;
    pipe.flush()
}

fn read_frame(pipe: &mut File) -> io::Result<Vec<u8>> {
    let mut header = [0u8; 8];
    pipe.read_exact(&mut header)?;
    let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    let mut buf = vec![0u8; len];
    if len > 0 { pipe.read_exact(&mut buf)?; }
    Ok(buf)
}

fn open_pipe() -> Option<File> {
    for i in 0..10 {
        let path = format!(r"\\.\pipe\discord-ipc-{}", i);
        if let Ok(f) = OpenOptions::new().read(true).write(true).open(&path) {
            return Some(f);
        }
    }
    None
}

fn load_or_ask_client_id() -> String {
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|x| x.to_path_buf())).unwrap_or_default();
    let file = exe_dir.join("client_id.txt");
    if let Ok(saved) = std::fs::read_to_string(&file) {
        let id = saved.trim().to_string();
        if !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) { return id; }
    }
    println!("First time setup:");
    println!("Paste your Discord Application ID and press Enter:");
    let mut input = String::new();
    let _ = io::stdin().read_line(&mut input);
    let id = input.trim().to_string();
    if !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) {
        let _ = std::fs::write(&file, &id);
        id
    } else {
        println!("Invalid ID. Press Enter to exit...");
        let mut s = String::new(); let _ = io::stdin().read_line(&mut s);
        std::process::exit(1);
    }
}

fn main() {
    println!("Bi Hess - Discord Presence");
    println!("==========================");
    let client_id = load_or_ask_client_id();
    // Weird huge timer: started 2000-01-01
    let start: u64 = 946684800;

    println!("Connecting to Discord... (Discord desktop must be open)");
    println!("Keep this window open.");

    loop {
        let mut pipe = match open_pipe() {
            Some(p) => p,
            None => {
                println!("Discord not found. Retrying in 5 seconds...");
                std::thread::sleep(Duration::from_secs(5));
                continue;
            }
        };

        let handshake = json!({
            "cmd": "HANDSHAKE",
            "args": {"client_id": client_id},
            "nonce": nonce()
        }).to_string();

        if send_frame(&mut pipe, 0, &handshake).is_err() { continue; }
        let _ = read_frame(&mut pipe);
        println!("Connected! Presence is ON");

        loop {
            let activity = json!({
                "details": "Bi Hess",
                "state": "Vibing since 2000",
                "type": 0,
                "instance": false,
                "timestamps": {"start": start},
                "assets": {
                    "large_image": "main",
                    "large_text": "Bi Hess",
                    "small_image": "main",
                    "small_text": "My Playlist"
                },
                "buttons": ["My Playlist"],
                "metadata": {
                    "button_urls": ["https://open.spotify.com/playlist/4qDr02vGbj7nJi7fqFRGwh"]
                }
            });

            let payload = json!({
                "cmd": "SET_ACTIVITY",
                "args": {"pid": std::process::id(), "activity": activity},
                "nonce": nonce()
            }).to_string();

            if send_frame(&mut pipe, 1, &payload).is_err() {
                println!("Disconnected. Reconnecting...");
                break;
            }
            let _ = read_frame(&mut pipe);
            std::thread::sleep(Duration::from_secs(15));
        }
    }
}
