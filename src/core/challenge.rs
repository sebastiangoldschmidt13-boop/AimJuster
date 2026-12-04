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

#[cfg(test)]
mod tests {
    use super::*;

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
