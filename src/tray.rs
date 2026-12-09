#[cfg(not(target_os = "linux"))]
use egui::Context;

use crate::i18n::Language;

/// Commands sent from the System Tray menu/icon back to the FerriWalk UI.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    ToggleVisible,
    PlayPause,
    PrevTrack,
    NextTrack,
    Stop,
    Quit,
}

/// Snapshot of playback, visibility, and language state reflected in the System Tray.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayState {
    pub is_playing: bool,
    pub window_visible: bool,
    pub track_summary: String,
    pub language: Language,
}

impl Default for TrayState {
    fn default() -> Self {
        Self {
            is_playing: false,
            window_visible: true,
            track_summary: Language::default().tr().tray_no_track.to_owned(),
            language: Language::default(),
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::sync::mpsc::{self, Receiver, Sender};

    use egui::Context;
    use ksni::blocking::{Handle, TrayMethods};
    use ksni::menu::StandardItem;
    use ksni::{MenuItem, ToolTip, Tray};

    use super::{TrayCommand, TrayState};
    use crate::i18n::Language;
    use crate::icon::{APP_ID, tray_icon};

    struct WalkmanTray {
        tx: Sender<TrayCommand>,
        ctx: Context,
        state: TrayState,
        icon: ksni::Icon,
    }

    impl WalkmanTray {
        fn send(&self, cmd: TrayCommand) {
            let _ = self.tx.send(cmd);
            self.ctx.request_repaint();
        }
    }

    impl Tray for WalkmanTray {
        fn id(&self) -> String {
            APP_ID.to_owned()
        }

        fn activate(&mut self, _x: i32, _y: i32) {
            self.send(TrayCommand::ToggleVisible);
        }

        fn title(&self) -> String {
            "FerriWalk".to_owned()
        }

        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            vec![self.icon.clone()]
        }

        fn tool_tip(&self) -> ToolTip {
            let tr = self.state.language.tr();
            let status = if self.state.is_playing {
                tr.tray_playing
            } else {
                tr.tray_paused
            };
            ToolTip {
                title: "FerriWalk".to_owned(),
                description: format!("{status} — {}", self.state.track_summary),
                ..Default::default()
            }
        }

        fn menu(&self) -> Vec<MenuItem<Self>> {
            let tr = self.state.language.tr();
            let toggle_label = if self.state.window_visible {
                tr.tray_hide
            } else {
                tr.tray_show
            };
            let play_label = if self.state.is_playing {
                tr.tray_pause
            } else {
                tr.tray_play
            };

            vec![
                MenuItem::Standard(StandardItem {
                    label: toggle_label.to_owned(),
                    activate: Box::new(|this: &mut Self| this.send(TrayCommand::ToggleVisible)),
                    ..Default::default()
                }),
                MenuItem::Separator,
                MenuItem::Standard(StandardItem {
                    label: self.state.track_summary.clone(),
                    enabled: false,
                    ..Default::default()
                }),
                MenuItem::Standard(StandardItem {
                    label: play_label.to_owned(),
                    activate: Box::new(|this: &mut Self| this.send(TrayCommand::PlayPause)),
                    ..Default::default()
                }),
                MenuItem::Standard(StandardItem {
                    label: tr.tray_prev.to_owned(),
                    activate: Box::new(|this: &mut Self| this.send(TrayCommand::PrevTrack)),
                    ..Default::default()
                }),
                MenuItem::Standard(StandardItem {
                    label: tr.tray_next.to_owned(),
                    activate: Box::new(|this: &mut Self| this.send(TrayCommand::NextTrack)),
                    ..Default::default()
                }),
                MenuItem::Standard(StandardItem {
                    label: tr.tray_stop.to_owned(),
                    activate: Box::new(|this: &mut Self| this.send(TrayCommand::Stop)),
                    ..Default::default()
                }),
                MenuItem::Separator,
                MenuItem::Standard(StandardItem {
                    label: tr.tray_quit.to_owned(),
                    activate: Box::new(|this: &mut Self| this.send(TrayCommand::Quit)),
                    ..Default::default()
                }),
            ]
        }
    }

    pub struct TrayController {
        handle: Option<Handle<WalkmanTray>>,
        rx: Receiver<TrayCommand>,
        last_state: TrayState,
    }

    impl TrayController {
        pub fn spawn(ctx: Context, language: Language) -> Self {
            let (tx, rx) = mpsc::channel();
            let state = TrayState {
                language,
                track_summary: language.tr().tray_no_track.to_owned(),
                ..TrayState::default()
            };
            let handle = WalkmanTray {
                tx,
                ctx,
                state: state.clone(),
                icon: tray_icon(),
            }
            .spawn()
            .ok();

            Self {
                handle,
                rx,
                last_state: state,
            }
        }

        pub fn poll_commands(&self) -> Vec<TrayCommand> {
            let mut cmds = Vec::new();
            while let Ok(cmd) = self.rx.try_recv() {
                cmds.push(cmd);
            }
            cmds
        }

        pub fn sync_state(&mut self, new_state: TrayState) {
            if new_state == self.last_state {
                return;
            }
            self.last_state = new_state.clone();
            if let Some(handle) = &self.handle {
                handle.update(move |tray| {
                    tray.state = new_state;
                });
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod platform {
    use super::{Context, Language, TrayCommand, TrayState};

    /// No-op tray controller for non-Linux targets (Windows / macOS) so cross-OS builds stay clean.
    pub struct TrayController;

    impl TrayController {
        pub fn spawn(_ctx: Context, _language: Language) -> Self {
            Self
        }

        pub fn poll_commands(&self) -> Vec<TrayCommand> {
            Vec::new()
        }

        pub fn sync_state(&mut self, _new_state: TrayState) {}
    }
}

pub use platform::TrayController;
