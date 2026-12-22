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

/// The score between two friends in a rematch link ("r=2-1"): the sender's wins, then yours.
pub fn read_tally(text: &str) -> (u32, u32) {
    let part = text.find("&r=").or_else(|| text.find("?r=")).map(|i| text[i + 3..].chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect::<String>()).unwrap_or_default();
    match part.split_once('-').map(|(a, b)| (a.parse::<u32>(), b.parse::<u32>())) {
        Some((Ok(a), Ok(b))) if a < 100 && b < 100 => (a, b),
        _ => (0, 0),
    }
}

/// The score after your first try at a challenge; whole points decide, a draw counts for nobody.
pub fn tally_after(before: (u32, u32), theirs: f64, mine: f64) -> (u32, u32) {
    let (t, m) = (theirs.round(), mine.round());
    ((before.0 + (t > m) as u32).min(99), (before.1 + (m > t) as u32).min(99))
}

/// What a link can carry besides the round: the score between you two (as (theirs, yours)) and
/// your channel, both only for the browser page and newer versions; older ones skip them.
pub fn extras(tally: Option<(u32, u32)>, channel: Option<&str>) -> String {
    let r = tally.filter(|t| t.0 + t.1 > 0).map(|(theirs, mine)| format!("&r={mine}-{theirs}")).unwrap_or_default();
    format!("{r}{}", channel.map(|c| format!("&t={c}")).unwrap_or_default())
}

/// A profile link as a channel for the challenge page ("twitch:nova"); only plain channel links
/// on the four sites the page knows (docs/play/core.js, readChannel).
pub fn channel_of(url: &str) -> Option<String> {
    let rest = url.trim().strip_prefix("https://")?;
    let (host, path) = rest.split_once('/')?;
    let host = host.to_ascii_lowercase();
    let (site, name) = match host.strip_prefix("www.").unwrap_or(&host) {
        "twitch.tv" => ("twitch", path),
        "kick.com" => ("kick", path),
        "youtube.com" => ("youtube", path.strip_prefix('@')?),
        "tiktok.com" => ("tiktok", path.strip_prefix('@')?),
        _ => return None,
    };
    let name = name.trim_end_matches('/');
    ((2..=30).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))).then(|| format!("{site}:{name}"))
}

/// The page of a live duel between two friends: the room both open. `host` is the one who asked.
pub fn duel_link(room: &str, host: Option<(&str, &str, f64)>) -> String {
    let mine = host.map(|(name, game, sens)| {
        // The page's own game names (docs/sens uses them too); other games keep its default.
        let game = match game {
            "valorant" | "cs2" | "apex" | "source" => game,
            "ow2" => "overwatch",
            _ => "",
        };
        let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || "_-.".contains(*c)).take(16).collect();
        let sens = if game.is_empty() || !(sens > 0.0) { String::new() } else { format!("&game={game}&sens={}", (sens * 1e4).round() / 1e4) };
        format!("&host=1&name={name}{sens}")
    });
    format!("{PLAY_PAGE}?duel={room}{}", mine.unwrap_or_default())
}

/// A new duel's room: twelve letters nobody guesses (`random` from the system).
pub fn duel_room(random: [u8; 12]) -> String {
    const LETTERS: &[u8; 30] = b"23456789ABCDEFGHJKMNPQRSTVWXYZ";
    random.iter().map(|b| LETTERS[*b as usize % 30] as char).collect()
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

    #[test]
    fn rematch_and_channel_travel_with_the_link() {
        let c = Challenge { scenario: "skill-flick-2".into(), seed: 77, score: 140.0, name: "Nova".into() };
        // Nova had 2 wins, you 1, and you just beat her 140: she reads "you 2, her 2".
        let after = tally_after((2, 1), 140.0, 151.0);
        assert_eq!(after, (2, 2));
        assert_eq!(tally_after((2, 1), 140.2, 139.8), (2, 1), "the same whole points are a draw");
        let l = format!("{}{}", link(&c, None), extras(Some((2, 1)), channel_of("https://www.twitch.tv/Nova_1").as_deref()));
        assert!(l.ends_with("&r=1-2&t=twitch:Nova_1"), "{l}");
        assert_eq!(read_tally(&l), (1, 2));
        assert_eq!(decode(&read_shared(&l).0, &ids()).unwrap(), c);
        assert_eq!(extras(Some((0, 0)), None), "");
        for (text, want) in [("", (0, 0)), ("x?r=5", (0, 0)), ("x?r=100-1", (0, 0)), ("aimjuster://play/A?r=0-3", (0, 3))] {
            assert_eq!(read_tally(text), want, "{text}");
        }
        assert_eq!(channel_of("https://youtube.com/@Nova.Aim/").as_deref(), Some("youtube:Nova.Aim"));
        for bad in ["https://youtube.com/watch?v=1", "https://evil.com/nova", "http://twitch.tv/nova", "https://twitch.tv/a/b", "https://twitch.tv/"] {
            assert_eq!(channel_of(bad), None, "{bad}");
        }
        let room = duel_room([0, 29, 30, 255, 7, 8, 9, 10, 11, 12, 13, 14]);
        assert!(room.len() == 12 && room.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()));
        assert_eq!(duel_link(&room, Some(("No va&x=1", "ow2", 4.5))), format!("{PLAY_PAGE}?duel={room}&host=1&name=Novax1&game=overwatch&sens=4.5"));
        assert_eq!(duel_link(&room, None), format!("{PLAY_PAGE}?duel={room}"));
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
        // The sensitivity finder: a made-up player who aims best about 19% faster.
        use crate::core::{analysis::TrialMetrics, profile::V2, sensfind};
        let ks = sensfind::levels(5, 1.19, 0.0);
        let plan = sensfind::schedule(5, 12, 9);
        let mut rng = Rng::new(31);
        let trials: Vec<(usize, TrialMetrics)> = plan
            .iter()
            .map(|&l| {
                let err = (0.02 + 0.3 * (ks[l] / 1.19).ln().abs()) * (0.6 + 0.8 * rng.f64());
                (l, TrialMetrics { valid: true, reject: None, reaction: 0.0, movement_time: 0.5 + 0.2 * rng.f64(), primary_time: 0.2, primary_raw: V2::ZERO, primary_screen: V2::ZERO, primary_ratio: 1.0, angle_error: 0.0, primary_error: err, corrections: 1, peak_speed: 1000.0, hit: err < 0.06, click_error: 0.0, path_ratio: 1.0 })
            })
            .collect();
        let r = sensfind::analyze(&ks, &trials, 5).unwrap();
        let shots: Vec<Value> = trials.iter().map(|(l, m)| json!([l, m.primary_error, m.movement_time, m.hit])).collect();
        let find = json!({ "levels": ks, "planSeed": 9, "plan": plan, "trials": shots, "seed": 5, "best": r.best_k, "confidence": r.confidence, "scores": r.levels.iter().map(|l| l.score).collect::<Vec<_>>() });
        let vectors = json!({ "find": find, "rng": { "seed": 4242, "values": values }, "spawn": { "seed": 4242, "round": round.id, "targets": targets }, "code": { "from": { "id": c.scenario, "seed": c.seed, "score": c.score, "name": c.name }, "code": encode(&c) }, "scores": scores, "ghost": { "text": text, "targets": 3, "at": at } });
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
