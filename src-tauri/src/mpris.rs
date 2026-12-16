use mpris_server::{Metadata, PlaybackStatus, Player, Time};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc;

#[derive(Clone)]
pub struct MprisManager {
    tx: mpsc::UnboundedSender<MprisUpdate>,
}

enum MprisUpdate {
    Playback {
        title: String,
        artist: String,
        cover: String,
        is_playing: bool,
        duration_secs: f64,
    },
    Stopped,
}

impl MprisManager {
    pub fn start(app: AppHandle) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<MprisUpdate>();

        std::thread::spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            let local = tokio::task::LocalSet::new();
            local.block_on(&rt, async move {
                let Ok(player) = Player::builder("onyx")
                    .identity("ONYX")
                    .desktop_entry("onyx")
                    .can_play(true)
                    .can_pause(true)
                    .can_go_previous(true)
                    .can_go_next(true)
                    .can_raise(true)
                    .build()
                    .await
                else {
                    return;
                };

                let emit_or_headless = |app: &AppHandle, cmd: &str| {
                    if app.get_webview_window("main").is_some() {
                        let _ = app.emit("mpris-control", cmd);
                    } else {
                        crate::handle_headless_mpris(app, cmd);
                    }
                };
                let app_pp = app.clone();
                player.connect_play_pause(move |_| {
                    emit_or_headless(&app_pp, "play_pause");
                });
                let app_play = app.clone();
                player.connect_play(move |_| {
                    emit_or_headless(&app_play, "play");
                });
                let app_pause = app.clone();
                player.connect_pause(move |_| {
                    emit_or_headless(&app_pause, "pause");
                });
                let app_next = app.clone();
                player.connect_next(move |_| {
                    emit_or_headless(&app_next, "next");
                });
                let app_prev = app.clone();
                player.connect_previous(move |_| {
                    emit_or_headless(&app_prev, "prev");
                });
                let app_stop = app.clone();
                player.connect_stop(move |_| {
                    emit_or_headless(&app_stop, "pause");
                });
                let app_raise = app.clone();
                player.connect_raise(move |_| {
                    crate::recreate_or_show_main_window(&app_raise);
                });

                tokio::task::spawn_local(player.run());

                let mut last_meta_key: Option<(String, String, String, i64)> = None;
                let mut last_status: Option<PlaybackStatus> = None;

                while let Some(mut msg) = rx.recv().await {
                    // Coalesce burst updates so rapid track changes do not emit stale D-Bus frames.
                    while let Ok(newer) = rx.try_recv() {
                        msg = newer;
                    }
                    match msg {
                        MprisUpdate::Playback {
                            title,
                            artist,
                            cover,
                            is_playing,
                            duration_secs,
                        } => {
                            let dur_ms = if duration_secs.is_finite() && duration_secs > 0.0 {
                                (duration_secs * 1000.0) as i64
                            } else {
                                0
                            };
                            let meta_key = (title.clone(), artist.clone(), cover.clone(), dur_ms);
                            if last_meta_key.as_ref() != Some(&meta_key) {
                                let mut meta = Metadata::builder()
                                    .title(title)
                                    .artist([artist])
                                    .build();
                                if cover.starts_with("http://") || cover.starts_with("https://") {
                                    meta.set_art_url(Some(cover));
                                }
                                if dur_ms > 0 {
                                    meta.set_length(Some(Time::from_millis(dur_ms)));
                                }
                                let _ = player.set_metadata(meta).await;
                                last_meta_key = Some(meta_key);
                            }
                            let status = if is_playing {
                                PlaybackStatus::Playing
                            } else {
                                PlaybackStatus::Paused
                            };
                            if last_status != Some(status) {
                                let _ = player.set_playback_status(status).await;
                                last_status = Some(status);
                            }
                        }
                        MprisUpdate::Stopped => {
                            if last_status != Some(PlaybackStatus::Stopped) {
                                let _ = player.set_playback_status(PlaybackStatus::Stopped).await;
                                last_status = Some(PlaybackStatus::Stopped);
                            }
                            last_meta_key = None;
                        }
                    }
                }
            });
        });

        Self { tx }
    }

    pub fn update(
        &self,
        title: String,
        artist: String,
        cover: String,
        is_playing: bool,
        duration_secs: f64,
    ) {
        let _ = self.tx.send(MprisUpdate::Playback {
            title,
            artist,
            cover,
            is_playing,
            duration_secs,
        });
    }

    pub fn clear(&self) {
        let _ = self.tx.send(MprisUpdate::Stopped);
    }
}
