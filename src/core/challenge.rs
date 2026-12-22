// SPDX-License-Identifier: MIT
//! Challenge a friend: a short code ("AJ1-…") that holds a round (which exercise and which
//! targets), the score to beat and who set it. Your friend pastes it and plays exactly your
//! round; the results show who won. It's a friendly challenge, not a ranked result: the code can
//! be read and changed by anyone who wants to, so it never counts toward rank or leaderboards.
//! A small check value catches typos.

/// What a challenge holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Challenge {
    pub scenario: String,
    pub seed: u32,
    pub score: f64,
    pub name: String,
}

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ"; // Crockford base32

fn fnv(s: &str) -> u32 {
    s.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

fn b32_encode(data: &[u8]) -> String {
    let mut out = String::new();
    let (mut buf, mut bits) = (0u32, 0u32);
    for &b in data {
        buf = (buf << 8) | b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[((buf >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(ALPHABET[((buf << (5 - bits)) & 31) as usize] as char);
    }
    out
}

fn b32_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut buf, mut bits) = (0u32, 0u32);
    for c in s.chars() {
        let c = match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            x => x,
        };
        let v = ALPHABET.iter().position(|&a| a as char == c)? as u32;
        buf = (buf << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Some(out)
}

/// A name as a challenge carries it: letters, digits, _ and -, at most 16.
pub fn clean_name(n: &str) -> String {
    let s: String = n.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').take(16).collect();
    if s.is_empty() {
        "Player".into()
    } else {
        s
    }
}

/// The code for a challenge.
pub fn encode(c: &Challenge) -> String {
    let name = clean_name(&c.name);
    let mut d = vec![1u8];
    d.extend_from_slice(&fnv(&c.scenario).to_be_bytes());
    d.extend_from_slice(&c.seed.to_be_bytes());
    d.extend_from_slice(&((c.score.clamp(0.0, 6553.5) * 10.0).round() as u16).to_be_bytes());
    d.push(name.len() as u8);
    d.extend_from_slice(name.as_bytes());
    let check = d.iter().fold(0u8, |a, b| a.wrapping_mul(31).wrapping_add(*b));
    d.push(check);
    let body = b32_encode(&d);
    // Groups of 5 so it's easy to read out and type.
    let grouped: Vec<String> = body.as_bytes().chunks(5).map(|c| String::from_utf8_lossy(c).to_string()).collect();
    format!("AJ1-{}", grouped.join("-"))
}

/// Read a code back. `ids` = every exercise this version knows (the code stores a fingerprint
/// of the exercise's id, so codes keep working as long as the exercise exists).
pub fn decode(code: &str, ids: &[String]) -> Result<Challenge, String> {
    let t = code.trim();
    let body: String = t.strip_prefix("AJ1-").or_else(|| t.strip_prefix("aj1-")).ok_or("That isn't an AimJuster challenge code (they start with AJ1-).")?.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
    let d = b32_decode(&body).ok_or("That code has a letter that doesn't belong in it.")?;
    if d.len() < 13 || d[0] != 1 {
        return Err("That code is too short or from a newer AimJuster.".into());
    }
    let n = d[11] as usize;
    if d.len() < 13 + n || n > 16 {
        return Err("That code is cut off: copy all of it.".into());
    }
    let check = d[..12 + n].iter().fold(0u8, |a, b| a.wrapping_mul(31).wrapping_add(*b));
    if check != d[12 + n] {
        return Err("That code has a typo: copy it again.".into());
    }
    let fp = u32::from_be_bytes([d[1], d[2], d[3], d[4]]);
    let scenario = ids.iter().find(|id| fnv(id) == fp).cloned().ok_or("That exercise isn't in this version of AimJuster: update it to play this challenge.")?;
    let seed = u32::from_be_bytes([d[5], d[6], d[7], d[8]]);
    let score = u16::from_be_bytes([d[9], d[10]]) as f64 / 10.0;
    let name = String::from_utf8(d[12..12 + n].to_vec()).map_err(|_| "That code is damaged.".to_string())?;
    Ok(Challenge { scenario, seed, score, name })
}

/// The browser flick test: it plays a challenge link without the app (same targets and score).
pub const PLAY_PAGE: &str = "https://sebastiangoldschmidt13-boop.github.io/AimJuster/play/";

/// The link to send: the code and, for flick rounds, your ghost.
pub fn link(c: &Challenge, ghost: Option<&crate::core::ghost::Ghost>) -> String {
    let g = ghost.map(|g| format!("&g={}", g.pack())).unwrap_or_default();
    format!("{PLAY_PAGE}?c={}{g}", encode(c))
}

/// What a friend sent: a code, a link (also inside a whole message), or aimjuster://play/CODE.
/// Gives the code and the ghost, if the link carries one.
pub fn read_shared(text: &str) -> (String, Option<crate::core::ghost::Ghost>) {
    let t = text.trim();
    if !t.contains("://") {
        return (t.to_string(), None);
    }
    let lower = t.to_ascii_lowercase();
    let code: String = lower.find("aj1-").map(|i| t[i..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect()).unwrap_or_default();
    let ghost = t.find("&g=").or_else(|| t.find("?g=")).and_then(|i| {
        let g: String = t[i + 3..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
        crate::core::ghost::Ghost::unpack(&g)
    });
    (code, ghost)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_carry_the_code_and_the_ghost() {
        let c = Challenge { scenario: "skill-flick-2".into(), seed: 77, score: 140.0, name: "Nova".into() };
        let mut g = crate::core::ghost::Ghost::default();
        g.record(0, 0.0, 10.0, 0.0);
        g.finish(0, 0.3, 0.0, 0.0);
        let l = link(&c, Some(&g));
        for text in [l.clone(), format!("I hit 140 on AimJuster. Race my ghost: {l} gl"), format!("aimjuster://play/{}?g={}", encode(&c), g.pack())] {
            let (code, ghost) = read_shared(&text);
            assert_eq!(decode(&code, &ids()).unwrap(), c, "{text}");
            assert_eq!(ghost.unwrap().targets.len(), 1);
        }
        assert_eq!(read_shared(&encode(&c)).0, encode(&c), "a plain code still works");
        assert!(read_shared("https://example.com/").0.is_empty());
        // Any letters at all: never a panic.
        read_shared("héllo ://ÄAJ1-ß&g=é");
    }

    /// Equal, with a hair of room for numbers: each system's sin and cos differ in the last digit.
    fn same(a: &serde_json::Value, b: &serde_json::Value) -> bool {
        use serde_json::Value::*;
        match (a, b) {
            (Number(x), Number(y)) => (x.as_f64().unwrap() - y.as_f64().unwrap()).abs() < 1e-6,
            (Array(x), Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
            (Object(x), Object(y)) => x.len() == y.len() && x.iter().all(|(k, p)| y.get(k).is_some_and(|q| same(p, q))),
            _ => a == b,
        }
    }

    /// The browser test (docs/play) plays the same rounds as the app: its round list and the test
    /// vectors it is checked with are written here. AJ_WRITE_VECTORS=1 rewrites both files.
    #[test]
    fn the_browser_test_matches_the_app() {
        use crate::core::{ghost::Ghost, rng::Rng, training as tr};
        use serde_json::{json, Map, Value};
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs").join("play");
        let write = std::env::var("AJ_WRITE_VECTORS").is_ok();
        let r6 = |x: f64| (x * 1e6).round() / 1e6;
        let mut rounds = Map::new();
        for s in tr::path_levels().into_iter().chain(tr::skills().into_iter().flat_map(|s| s.levels)).filter(|s| s.plain_flick()) {
            rounds.insert(s.id.clone(), json!({ "name": s.name, "targets": s.targets, "radius": r6(s.radius_deg), "min": r6(s.min_deg), "max": r6(s.max_deg), "vertical": s.vertical }));
        }
        let round = tr::Progress::find("skill-flick-2").unwrap();
        let mut rng = Rng::new(4242);
        let values: Vec<f64> = (0..8).map(|_| rng.f64()).collect();
        let mut rng = Rng::new(4242);
        let mut view = (0.0, 0.0);
        let targets: Vec<[f64; 2]> = (0..20)
            .map(|_| {
                view = tr::flick_target(&mut rng, round.min_deg, round.max_deg, round.vertical, view).0;
                [view.0, view.1]
            })
            .collect();
        let c = Challenge { scenario: round.id.clone(), seed: 4242, score: 131.5, name: "FrSpeefe".into() };
        let scores: Vec<Value> = [(0.42, 0.9), (0.8, 0.5), (0.3, 1.0)]
            .iter()
            .map(|&(time, first_hit)| json!({ "round": round.id, "hits": 20, "time": time, "firstHit": first_hit, "score": tr::score(&round, &tr::RoundResult { hits: 20, clicks: 24, time, first_hit, ..Default::default() }) }))
            .collect();
        let mut g = Ghost::default();
        for k in 0..3 {
            for i in 0..12 {
                g.record(k, i as f32 * 0.04, 20.0 - 1.7 * i as f32, 3.0 - 0.25 * i as f32);
            }
            g.finish(k, 0.45 + k as f32 * 0.1, 0.0, 0.0);
        }
        let text = g.pack();
        let u = Ghost::unpack(&text).unwrap();
        let at: Vec<Value> = [(0usize, 0.0f32), (0, 0.1), (1, 0.33), (2, 0.6), (2, 0.7)].iter().map(|&(k, t)| { let ((x, y), done) = u.at(k, t).unwrap(); json!({ "k": k, "t": t, "x": x, "y": y, "done": done }) }).collect();
        let vectors = json!({ "rng": { "seed": 4242, "values": values }, "spawn": { "seed": 4242, "round": round.id, "targets": targets }, "code": { "from": { "id": c.scenario, "seed": c.seed, "score": c.score, "name": c.name }, "code": encode(&c) }, "scores": scores, "ghost": { "text": text, "targets": 3, "at": at } });
        for (name, value) in [("rounds.json", Value::Object(rounds)), ("vectors.json", vectors)] {
            let f = dir.join(name);
            if write {
                std::fs::write(&f, serde_json::to_string(&value).unwrap() + "\n").unwrap();
            }
            let on_disk: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
            assert!(same(&on_disk, &value), "docs/play/{name} is out of date: run the tests once with AJ_WRITE_VECTORS=1");
        }
    }

    fn ids() -> Vec<String> {
        vec!["path-1-1".into(), "skill-flick-2".into(), "ranked-wide".into()]
    }

    #[test]
    fn codes_round_trip() {
        let c = Challenge { scenario: "skill-flick-2".into(), seed: 0xDEAD_BEEF, score: 132.4, name: "FrSpeefe".into() };
        let code = encode(&c);
        assert!(code.starts_with("AJ1-"), "{code}");
        assert!(code.len() < 50, "short enough to paste in a chat: {code}");
        assert_eq!(decode(&code, &ids()).unwrap(), c);
        // Typed in lower case, with spaces, O for 0: still works.
        let messy = code.to_lowercase().replace('-', " - ").replace('0', "o");
        assert_eq!(decode(&messy.replacen("aj1 - ", "aj1-", 1), &ids()).unwrap().seed, c.seed);
    }

    #[test]
    fn bad_codes_say_why() {
        let c = Challenge { scenario: "path-1-1".into(), seed: 7, score: 88.0, name: "a b!c".into() };
        let code = encode(&c);
        assert_eq!(decode(&code, &ids()).unwrap().name, "abc", "names are cleaned");
        assert!(decode("hello", &ids()).is_err());
        assert!(decode("AJ1-UUUU", &ids()).is_err());
        // One changed letter: the check catches it.
        let mut chars: Vec<char> = code.chars().collect();
        let i = 8;
        chars[i] = if chars[i] == 'A' { 'B' } else { 'A' };
        assert!(decode(&chars.into_iter().collect::<String>(), &ids()).is_err());
        // An exercise this version doesn't know.
        let other = encode(&Challenge { scenario: "future-mode".into(), seed: 1, score: 1.0, name: "x".into() });
        assert!(decode(&other, &ids()).unwrap_err().contains("update"));
        assert_eq!(clean_name("   "), "Player");
    }
}
