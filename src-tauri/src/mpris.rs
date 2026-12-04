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

                let app_pp = app.clone();
                player.connect_play_pause(move |_| {
                    let _ = app_pp.emit("mpris-control", "play_pause");
                });
                let app_play = app.clone();
                player.connect_play(move |_| {
                    let _ = app_play.emit("mpris-control", "play");
                });
                let app_pause = app.clone();
                player.connect_pause(move |_| {
                    let _ = app_pause.emit("mpris-control", "pause");
                });
                let app_next = app.clone();
                player.connect_next(move |_| {
                    let _ = app_next.emit("mpris-control", "next");
                });
                let app_prev = app.clone();
                player.connect_previous(move |_| {
                    let _ = app_prev.emit("mpris-control", "prev");
                });
                let app_stop = app.clone();
                player.connect_stop(move |_| {
                    let _ = app_stop.emit("mpris-control", "pause");
                });
                let app_raise = app.clone();
                player.connect_raise(move |_| {
                    if let Some(w) = app_raise.get_webview_window("main") {
                        let _ = w.set_skip_taskbar(false);
                        let _ = w.show();
                        let _ = w.unminimize();
                        let _ = w.set_focus();
                    }
                });

                tokio::task::spawn_local(player.run());

                while let Some(msg) = rx.recv().await {
                    match msg {
                        MprisUpdate::Playback {
                            title,
                            artist,
                            cover,
                            is_playing,
                            duration_secs,
                        } => {
                            let mut meta = Metadata::builder()
                                .title(title)
                                .artist([artist])
                                .build();
                            if cover.starts_with("http://") || cover.starts_with("https://") {
                                meta.set_art_url(Some(cover));
                            }
                            if duration_secs.is_finite() && duration_secs > 0.0 {
                                meta.set_length(Some(Time::from_millis(
                                    (duration_secs * 1000.0) as i64,
                                )));
                            }
                            let _ = player.set_metadata(meta).await;
                            let status = if is_playing {
                                PlaybackStatus::Playing
                            } else {
                                PlaybackStatus::Paused
                            };
                            let _ = player.set_playback_status(status).await;
                        }
                        MprisUpdate::Stopped => {
                            let _ = player.set_playback_status(PlaybackStatus::Stopped).await;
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
