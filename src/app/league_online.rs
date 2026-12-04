// SPDX-License-Identifier: MIT
//! The Friends league (signed in): your league points for the week go to the server after rounds,
//! and the League page shows you and your accepted friends this week, most points first. Only
//! real, signed-in players appear (no bots), and only to their friends. Points come from each
//! player's own PC, so it's a friendly table, not a ranked one; the server caps what a week can
//! hold and only takes the current week from its owner.

use super::online;
use super::App;
use aimjuster::core::store;
use aimjuster::core::training as tr;
use serde::Deserialize;
use std::sync::mpsc::{channel, Receiver};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Row {
    pub id: String,
    pub username: String,
    pub avatar: Option<u8>,
    pub level: u8,
    pub points: i64,
    pub me: bool,
}

enum Done {
    Sent(i64, i64),
    Table(i64, Result<Vec<Row>, String>),
}

#[derive(Default)]
pub struct LeagueOnline {
    /// You and your friends this week (empty until loaded).
    pub rows: Vec<Row>,
    /// The week `rows` belongs to.
    pub week: i64,
    pub loaded: bool,
    pub error: Option<String>,
    last_load: f64,
    /// (week, points) last sent to the server.
    sent: (i64, i64),
    last_send: f64,
    rx: Option<Receiver<Done>>,
}

impl LeagueOnline {
    /// Load again on the next frame (the League page just opened).
    pub fn refresh(&mut self) {
        self.last_load = -1000.0;
    }
}

impl App {
    /// This week's number and your points for it.
    pub fn league_now(&mut self) -> (i64, i64, usize) {
        let week = tr::week_of(tr::day_of(&store::now_stamp()));
        let lg = self.progress().league.clone();
        let pts = if lg.week == week { lg.points.round() as i64 } else { 0 };
        (week, pts, lg.level)
    }

    /// Every frame while signed in: send changed points (at most every 20 s) and, on the League
    /// page, read the table (every 30 s).
    pub fn league_tick(&mut self) {
        if let Some(rx) = &self.league_online.rx {
            match rx.try_recv() {
                Ok(Done::Sent(w, p)) => {
                    self.league_online.sent = (w, p);
                    self.league_online.rx = None;
                    // Our own row changed: show it.
                    self.league_online.refresh();
                }
                Ok(Done::Table(w, r)) => {
                    self.league_online.rx = None;
                    self.league_online.loaded = true;
                    match r {
                        Ok(rows) => {
                            self.league_online.rows = rows;
                            self.league_online.week = w;
                            self.league_online.error = None;
                        }
                        Err(e) => self.league_online.error = Some(e),
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.league_online.rx = None,
                Err(_) => return,
            }
        }
        let Some(s) = self.account.session.clone() else {
            // Signed out: forget what was sent, so the next account reports its own points.
            if self.league_online.loaded || self.league_online.sent != (-1, -1) {
                self.league_online.rows.clear();
                self.league_online.loaded = false;
                self.league_online.sent = (-1, -1);
            }
            return;
        };
        if self.tour.is_some() || !super::profile::is_uuid(&s.user_id) || self.league_online.rx.is_some() {
            return;
        }
        let (week, pts, level) = self.league_now();
        let tok = s.access_token.clone();
        if (week, pts) != self.league_online.sent && self.time - self.league_online.last_send > 20.0 {
            self.league_online.last_send = self.time;
            let (tx, rx) = channel();
            self.league_online.rx = Some(rx);
            std::thread::spawn(move || {
                let body = serde_json::json!({ "week": week, "level": level, "points": pts.clamp(0, 500_000) });
                let ok = matches!(online::request("POST", "/rest/v1/rpc/league_report", Some(&tok), Some(&body)), Ok((200..=204, _)));
                // On failure keep the old value so it's tried again later.
                let _ = tx.send(if ok { Done::Sent(week, pts) } else { Done::Sent(-1, -1) });
            });
            return;
        }
        if (self.page == super::Page::League || self.results.open) && self.time - self.league_online.last_load > 30.0 {
            self.league_online.last_load = self.time;
            let (tx, rx) = channel();
            self.league_online.rx = Some(rx);
            std::thread::spawn(move || {
                let r = match online::request("POST", "/rest/v1/rpc/friends_league", Some(&tok), Some(&serde_json::json!({ "week": week }))) {
                    Ok((200, b)) => serde_json::from_str::<Vec<Row>>(&b).map_err(|e| e.to_string()),
                    Ok((_, b)) => Err(online::error_text(&b)),
                    Err(e) => Err(e),
                };
                let _ = tx.send(Done::Table(week, r));
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_rows_read() {
        let rows: Vec<Row> = serde_json::from_str(r#"[{"id":"a","username":"me","avatar":2,"avatar_url":null,"level":1,"points":1200,"me":true},{"id":"b","username":"pal","avatar":null,"level":0,"points":0,"me":false}]"#).unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows[0].me && rows[0].points == 1200 && rows[1].avatar.is_none());
    }
}
