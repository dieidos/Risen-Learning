//! the tests' held store — a secure store in memory and a temporary folder, so no test reaches the real secure store of
//! this computer or `~/.risen-learning`, with or without the `secure-store` feature.

use std::sync::Mutex;

use risen_learning::held_lanes::{HeldLanes, Keychain};

struct Memory(Mutex<Option<String>>);

impl Keychain for Memory {
    fn get(&self) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn set(&self, value: &str) -> Result<(), String> {
        *self.0.lock().unwrap() = Some(value.into());
        Ok(())
    }
}

#[allow(dead_code)] // each test file uses what it needs
pub fn stand_in_held(tag: &str) -> HeldLanes {
    let dir = std::env::temp_dir().join(format!("rl-held-test-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    HeldLanes::with(Box::new(Memory(Mutex::new(None))), Some(dir))
}

/// `held-wire/1`, written by the contract alone: an `.aimer` container of these chunks.
#[allow(dead_code)]
pub fn container(chunks: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = b"AIMR".to_vec();
    for n in [3u32, chunks.len() as u32, 0] {
        out.extend(n.to_le_bytes());
    }
    for (kind, payload) in chunks {
        out.extend(kind.as_bytes());
        out.extend((payload.len() as u64).to_le_bytes());
        out.extend(0u32.to_le_bytes());
        out.extend(*payload);
        out.resize(out.len() + (16 - payload.len() % 16) % 16, 0);
    }
    out
}

/// A container's chunks, in order (read by the contract alone).
#[allow(dead_code)]
pub fn chunks(data: &[u8]) -> Vec<(String, Vec<u8>)> {
    assert_eq!(&data[..4], b"AIMR");
    assert_eq!(u32::from_le_bytes(data[4..8].try_into().unwrap()), 3);
    let n = u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize;
    let (mut at, mut out) = (16, Vec::new());
    for _ in 0..n {
        let kind = String::from_utf8(data[at..at + 4].to_vec()).unwrap();
        let size = u64::from_le_bytes(data[at + 4..at + 12].try_into().unwrap()) as usize;
        out.push((kind, data[at + 16..at + 16 + size].to_vec()));
        at += 16 + size + (16 - size % 16) % 16;
    }
    out
}

/// What a held door was asked: the request's JSON (`content`) and its container's chunks (None: no `aimer`).
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct Asked {
    pub req: serde_json::Value,
    pub chunks: Option<Vec<(String, Vec<u8>)>>,
}

#[allow(dead_code)]
impl Asked {
    /// The payloads of this kind, in order.
    pub fn chunk(&self, kind: &str) -> Vec<Vec<u8>> {
        self.chunks.iter().flatten().filter(|(k, _)| k == kind).map(|(_, p)| p.clone()).collect()
    }
}

/// A loopback door that speaks `held-wire/1`: each `blackboard.write` handed to `engine` as its JSON and its
/// container's chunks; its answer's JSON goes back as the text, its bytes (a container) as the resource item.
#[allow(dead_code)]
pub fn held_door(engine: impl Fn(&Asked) -> (serde_json::Value, Option<Vec<u8>>) + Send + 'static)
    -> (String, std::sync::Arc<Mutex<Vec<Asked>>>) {
    use base64::Engine as _;
    use serde_json::{json, Value};
    use std::io::{BufRead, BufReader, Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let asked = std::sync::Arc::new(Mutex::new(Vec::new()));
    let rec = asked.clone();
    std::thread::spawn(move || {
        let b64 = base64::engine::general_purpose::STANDARD;
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut len = 0usize;
            loop {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") { len = v.trim().parse().unwrap(); }
                if line == "\r\n" || line.is_empty() { break; }
            }
            let mut body = vec![0; len];
            r.read_exact(&mut body).unwrap();
            let m: Value = serde_json::from_slice(&body).unwrap();
            let (status, extra, out) = if m["method"] == "initialize" {
                ("200 OK", "mcp-session-id: h\r\n", json!({"jsonrpc": "2.0", "id": m["id"], "result": {}}).to_string())
            } else if m.get("id").is_none() {
                ("202 Accepted", "", String::new())
            } else {
                let args = &m["params"]["arguments"];
                let got = Asked {
                    req: serde_json::from_str(args["content"].as_str().unwrap()).unwrap(),
                    chunks: args["aimer"].as_str().map(|a| chunks(&b64.decode(a).unwrap())),
                };
                rec.lock().unwrap().push(got.clone());
                let (answer, back) = engine(&got);
                let mut content = vec![json!({"type": "text", "text": json!({"ok": true, "answer": answer}).to_string()})];
                if let Some(c) = back {
                    content.push(json!({"type": "resource", "resource": {"uri": "aimer:held",
                        "mimeType": "application/vnd.dieidos.aimer", "blob": b64.encode(c)}}));
                }
                ("200 OK", "", json!({"jsonrpc": "2.0", "id": m["id"], "result": {"content": content, "isError": false}}).to_string())
            };
            write!(s, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\n{extra}content-length: {}\r\nconnection: close\r\n\r\n{out}", out.len()).unwrap();
        }
    });
    (url, asked)
}

/// The tests' signed lessons (`school/4-lessons-signed`, -): RFC 8032 § 7.1 TEST 1, a published test
/// key, never the service's and never pinned. A stand-in engine signs its lessons with it, through `ring` (already
/// the SDK's dependency: nothing added); a test that crosses the public client puts it in place of the pinned keys in
/// this process alone, through the one private point.
#[allow(dead_code)] // each test file uses what it needs
pub mod lesson_key {
    use ring::digest::{digest, SHA256};
    use ring::signature::{Ed25519KeyPair, KeyPair};

    pub const TEST_KID: u8 = 1;
    pub const TEST_SEED: [u8; 32] = [
        0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60, 0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c, 0xc4, 0x44, 0x49, 0xc5,
        0x69, 0x7b, 0x32, 0x69, 0x19, 0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae, 0x7f, 0x60,
    ];

    fn pair() -> Ed25519KeyPair {
        Ed25519KeyPair::from_seed_unchecked(&TEST_SEED).expect("the RFC 8032 test seed")
    }

    pub fn test_public() -> [u8; 32] {
        pair().public_key().as_ref().try_into().expect("32 bytes")
    }

    /// The test key in place of the pinned list, in this process (idempotent: no test of a binary restores it).
    pub fn use_test_key() {
        risen_learning::held_lanes::replace_lesson_keys_for_tests(Some(vec![(TEST_KID, test_public())]));
    }

    /// A school's binding as the engine derives it: one per person, space and trail.
    pub fn binding(trail: &str) -> [u8; 32] {
        let mut data = b"v4-school-binding".to_vec();
        for part in [b"p-test".as_slice(), b"s-test", trail.as_bytes()] {
            data.extend((part.len() as u32).to_be_bytes());
            data.extend(part);
        }
        digest(&SHA256, &data).as_ref().try_into().expect("32 bytes")
    }

    /// A lesson of `rank`, signed: `DSL4` ‖ kid ‖ rank ‖ binding ‖ len ‖ clear ‖ signature.
    pub fn signed(rank: u64, clear: &[u8], bound: [u8; 32], kid: u8) -> Vec<u8> {
        let body = [b"DSL4".as_slice(), &[kid], &rank.to_be_bytes(), &bound, &(clear.len() as u32).to_be_bytes(), clear].concat();
        let contract = b"school/4-lessons-signed";
        let message = [b"v4-school-lesson".as_slice(), &(contract.len() as u32).to_be_bytes(), contract, &body].concat();
        [body, pair().sign(&message).as_ref().to_vec()].concat()
    }

    /// A lesson of `rank` of the tests' one school, signed by the test key.
    pub fn lesson(rank: u64) -> Vec<u8> {
        signed(rank, b"a lesson, in clear", binding("t-school"), TEST_KID)
    }
}
