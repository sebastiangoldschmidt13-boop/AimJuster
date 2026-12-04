// SPDX-License-Identifier: MIT
//! What a chat message holds besides text: links (open in your browser), pictures (shown in the
//! chat) and videos (a card that opens the video). Pictures are only loaded from AimJuster's own
//! storage (sent with the 📎 button), so a message can't make your PC fetch some other site;
//! other links stay plain links you choose to open. Also the small picture cache the Friends page
//! uses for chat pictures and profile pictures.

use super::online;
use egui::{ColorImage, TextureHandle};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};

#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Text(String),
    Link(String),
    Image(String),
    Video(String),
}

const PICTURE_EXT: [&str; 5] = [".png", ".jpg", ".jpeg", ".gif", ".webp"];
const VIDEO_EXT: [&str; 3] = [".mp4", ".webm", ".mov"];

/// An address from AimJuster's own storage (chat or profile pictures).
pub fn ours(url: &str) -> bool {
    let base = "https://hshcssiwdpkprootjzzu.supabase.co/storage/v1/object/public/";
    url.starts_with(&format!("{base}chat-media/")) || url.starts_with(&format!("{base}profile-media/"))
}

fn ends_with_any(url: &str, ext: &[&str]) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or(url).to_ascii_lowercase();
    ext.iter().any(|e| path.ends_with(e))
}

/// Split a message into text, links, pictures and videos (in order).
pub fn split(body: &str) -> Vec<Part> {
    let mut out: Vec<Part> = Vec::new();
    let mut text = String::new();
    for (i, word) in body.split_inclusive(char::is_whitespace).enumerate() {
        let w = word.trim_end();
        let tail = &word[w.len()..];
        // Trailing punctuation isn't part of the address ("look: https://x.com/a.png!").
        let clean = w.trim_end_matches(|c: char| ".,!?;:)]}\"'".contains(c));
        let rest = &w[clean.len()..];
        let is_url = (clean.starts_with("https://") || clean.starts_with("http://")) && clean.len() > 10 && clean.len() <= 500 && !clean.contains(['<', '>', '"']);
        if is_url {
            if !text.is_empty() {
                out.push(Part::Text(std::mem::take(&mut text)));
            }
            let part = if ours(clean) && ends_with_any(clean, &PICTURE_EXT) {
                Part::Image(clean.to_string())
            } else if ends_with_any(clean, &VIDEO_EXT) || clean.contains("youtube.com/watch") || clean.contains("youtu.be/") {
                Part::Video(clean.to_string())
            } else {
                Part::Link(clean.to_string())
            };
            out.push(part);
            text.push_str(rest);
            text.push_str(tail);
        } else {
            let _ = i;
            text.push_str(word);
        }
    }
    if !text.trim().is_empty() {
        out.push(Part::Text(text));
    }
    out
}

/// The file kind a chat attachment may be, by its name: (MIME type, is a video).
pub fn attachment_kind(name: &str) -> Option<(&'static str, bool)> {
    let n = name.to_ascii_lowercase();
    let (mime, video) = match n.rsplit('.').next()? {
        "png" => ("image/png", false),
        "jpg" | "jpeg" => ("image/jpeg", false),
        "gif" => ("image/gif", false),
        "webp" => ("image/webp", false),
        "mp4" => ("video/mp4", true),
        "webm" => ("video/webm", true),
        "mov" => ("video/quicktime", true),
        _ => return None,
    };
    Some((mime, video))
}

pub const MAX_PICTURE: usize = 8 * 1024 * 1024;
pub const MAX_VIDEO: usize = 25 * 1024 * 1024;

enum Slot {
    Loading,
    Ready(TextureHandle),
    Failed,
}

/// Pictures by address, loaded once in the background and kept for this run (at most 48).
#[derive(Default)]
pub struct PictureCache {
    slots: HashMap<String, Slot>,
    order: Vec<String>,
    rx: Option<Receiver<(String, Result<ColorImage, String>)>>,
    tx: Option<Sender<(String, Result<ColorImage, String>)>>,
}

fn decode(bytes: &[u8], max: u32) -> Result<ColorImage, String> {
    let img = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    let img = if img.width() > max || img.height() > max { img.thumbnail(max, max) } else { img };
    let rgba = img.to_rgba8();
    Ok(ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()))
}

impl PictureCache {
    /// The picture at `url` if it's loaded; starts loading it otherwise (AimJuster storage only).
    pub fn get(&mut self, ctx: &egui::Context, url: &str) -> Option<TextureHandle> {
        if self.tx.is_none() {
            let (tx, rx) = channel();
            self.tx = Some(tx);
            self.rx = Some(rx);
        }
        if let Some(rx) = &self.rx {
            while let Ok((u, r)) = rx.try_recv() {
                let slot = match r {
                    Ok(img) => Slot::Ready(ctx.load_texture(format!("pic:{u}"), img, egui::TextureOptions::LINEAR)),
                    Err(_) => Slot::Failed,
                };
                self.slots.insert(u, slot);
            }
        }
        match self.slots.get(url) {
            Some(Slot::Ready(t)) => return Some(t.clone()),
            Some(_) => return None,
            None => {}
        }
        if !ours(url) {
            return None;
        }
        self.slots.insert(url.to_string(), Slot::Loading);
        self.order.push(url.to_string());
        while self.order.len() > 48 {
            let old = self.order.remove(0);
            self.slots.remove(&old);
        }
        let (u, tx, c) = (url.to_string(), self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = online::download_media(&u).and_then(|b| decode(&b, 640));
            if let Some(tx) = tx {
                let _ = tx.send((u, r));
            }
            c.request_repaint();
        });
        None
    }

    pub fn failed(&self, url: &str) -> bool {
        matches!(self.slots.get(url), Some(Slot::Failed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_split_into_parts() {
        let pic = "https://hshcssiwdpkprootjzzu.supabase.co/storage/v1/object/public/chat-media/abc/x.png";
        let parts = split(&format!("look {pic} and https://youtu.be/xyz, also https://example.com/page."));
        assert_eq!(parts[0], Part::Text("look ".into()));
        assert_eq!(parts[1], Part::Image(pic.into()));
        assert_eq!(parts[3], Part::Video("https://youtu.be/xyz".into()));
        assert!(parts.contains(&Part::Link("https://example.com/page".into())), "{parts:?}");
        // A picture from another site is only a link (nothing is fetched from it).
        assert_eq!(split("https://evil.example.com/a.png"), vec![Part::Link("https://evil.example.com/a.png".into())]);
        assert_eq!(split("just text"), vec![Part::Text("just text".into())]);
        assert_eq!(split("https://x.com/v.MP4?t=1"), vec![Part::Video("https://x.com/v.MP4?t=1".into())]);
    }

    #[test]
    fn attachments_by_name() {
        assert_eq!(attachment_kind("Clip.MP4"), Some(("video/mp4", true)));
        assert_eq!(attachment_kind("a.jpeg"), Some(("image/jpeg", false)));
        assert_eq!(attachment_kind("virus.exe"), None);
        assert_eq!(attachment_kind("noext"), None);
    }
}

#[cfg(test)]
mod invite_tests {
    use crate::app::friends::invite_name;

    #[test]
    fn invite_links_read_safely() {
        assert_eq!(invite_name("aimjuster://add/FrSpeefe").as_deref(), Some("FrSpeefe"));
        assert_eq!(invite_name("aimjuster://add/flick_queen/").as_deref(), Some("flick_queen"));
        assert_eq!(invite_name("aimjuster://add/ab"), None, "too short");
        assert_eq!(invite_name("aimjuster://add/bad%20name"), None);
        assert_eq!(invite_name("aimjuster://other/FrSpeefe"), None);
        assert_eq!(invite_name("https://evil.com/add/FrSpeefe"), None);
    }
}
