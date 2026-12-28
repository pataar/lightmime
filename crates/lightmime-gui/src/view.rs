//! The main window: sync status and controls, pairing, area choice and the
//! live settings.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use anyhow::Result;
use gpui::{
    Animation, AnimationExt, Bounds, BoxShadow, Context, Corners, Entity, FontWeight, Hsla, Pixels,
    Point, Rgba, SharedString, Size, Task, Transformation, Window, canvas, div, hsla,
    linear_color_stop, linear_gradient, percentage, point, prelude::*, pulsating_between, px,
    relative, rgb, size, svg,
};
use lightmime_core::color::Zone;
use lightmime_core::config::{MAX_SATURATION, MAX_SMOOTHING};
use lightmime_core::hue::{self, Bridge, ChannelColor, DiscoveredBridge};
use lightmime_core::{BridgeConfig, EngineState, Setup, Status, SyncSettings};

use crate::Shared;
use crate::autostart;
use crate::decorations::{self, Drag};
use crate::motion;
use crate::theme::{self, Theme, UiFont};
use crate::widgets::{ButtonKind, TextInput, button, slider, switch, tooltip};

/// Slider changes are written to disk once dragging pauses this long.
const SAVE_DELAY: Duration = Duration::from_millis(600);

struct SliderSpec {
    key: &'static str,
    label: &'static str,
    hint: &'static str,
    max: f32,
    /// The value that changes nothing, marked on the track unless it is an end.
    mark: Option<f32>,
    get: fn(&SyncSettings) -> f32,
    set: fn(&mut SyncSettings, f32),
}

const SLIDERS: [SliderSpec; 3] = [
    SliderSpec {
        key: "brightness",
        label: "Brightness",
        hint: "Scales the light output.",
        max: 1.0,
        mark: None,
        get: |s| s.brightness,
        set: |s, v| s.brightness = v,
    },
    SliderSpec {
        key: "smoothing",
        label: "Smoothing",
        hint: "Higher is calmer, lower follows the screen faster.",
        max: MAX_SMOOTHING,
        mark: None,
        get: |s| s.smoothing,
        set: |s, v| s.smoothing = v,
    },
    SliderSpec {
        key: "saturation",
        label: "Saturation",
        hint: "100% keeps the screen's colours.",
        max: MAX_SATURATION,
        mark: Some(1.0),
        get: |s| s.saturation,
        set: |s, v| s.saturation = v,
    },
];

/// The pairing form, shown while the bridge is unpaired.
enum Pairing {
    Idle,
    Discovering,
    /// Waiting for the link button; cancelling aborts the job.
    Waiting(tokio::task::AbortHandle),
}

/// The bridge's entertainment areas, shown once paired.
enum Areas {
    Unloaded,
    /// Aborted when the bridge is forgotten or the list is reloaded, so an old
    /// answer never replaces a newer one.
    Loading(tokio::task::AbortHandle),
    Loaded(Vec<hue::EntertainmentConfiguration>),
    Failed(String),
}

impl Areas {
    fn unload(&mut self) {
        if let Self::Loading(job) = std::mem::replace(self, Self::Unloaded) {
            job.abort();
        }
    }
}

/// The login item as read from disk, and the change on its way, if any.
#[derive(Clone, Copy)]
struct LoginItemSwitch {
    saved: autostart::LoginItem,
    /// Shown while the portal or the file system works on it; further clicks
    /// wait until it lands, so one change never races another.
    saving: Option<autostart::LoginItem>,
}

impl LoginItemSwitch {
    fn shown(self) -> autostart::LoginItem {
        self.saving.unwrap_or(self.saved)
    }
}

pub struct MainView {
    shared: Shared,
    status: Status,
    settings: SyncSettings,
    bridge: BridgeConfig,
    host: Entity<TextInput>,
    pairing: Pairing,
    discovered: Vec<DiscoveredBridge>,
    areas: Areas,
    autostart: LoginItemSwitch,
    /// The last failed action, shown until the next one.
    notice: Option<String>,
    slider_bounds: [Rc<Cell<Bounds<Pixels>>>; 3],
    save_settings: Option<Task<()>>,
    drag: Drag,
    /// What each light shows and where on the screen it samples; the last of it when syncing
    /// stopped, to fade out from.
    colors: Vec<(Zone, ChannelColor)>,
    /// Whether the lights show `colors` now.
    lit: bool,
    _watchers: Vec<Task<()>>,
}

impl MainView {
    pub fn new(shared: Shared, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let bridge = shared.engine.bridge();
        let host_text = bridge.host.clone();
        let host = cx.new(|cx| TextInput::new(host_text, "e.g. 192.168.1.20", cx));
        cx.observe_window_appearance(window, |_, _, cx| cx.notify())
            .detach();

        let status_watcher = watch(shared.engine.subscribe(), Duration::ZERO, cx, |this, s| {
            this.status = s;
        });
        let settings_watcher = watch(
            shared.engine.subscribe_settings(),
            Duration::ZERO,
            cx,
            |this, s| {
                this.settings = s;
            },
        );
        // Home Assistant can choose another area.
        let bridge_watcher = watch(
            shared.engine.subscribe_bridge(),
            Duration::ZERO,
            cx,
            |this, b| {
                this.bridge = b;
            },
        );
        let colors_watcher = watch(
            shared.engine.subscribe_colors(),
            COLOUR_REFRESH,
            cx,
            |this, colors| {
                this.lit = !colors.is_empty();
                if this.lit {
                    this.colors = colors;
                }
            },
        );

        let mut view = Self {
            status: shared.engine.status(),
            settings: shared.engine.settings(),
            bridge,
            host,
            pairing: Pairing::Idle,
            discovered: Vec::new(),
            areas: Areas::Unloaded,
            autostart: LoginItemSwitch {
                saved: autostart::current(),
                saving: None,
            },
            notice: None,
            drag: Drag::default(),
            colors: Vec::new(),
            lit: false,
            slider_bounds: Default::default(),
            save_settings: None,
            _watchers: vec![
                bridge_watcher,
                colors_watcher,
                settings_watcher,
                status_watcher,
            ],
            shared,
        };
        if view.bridge.is_paired() {
            view.load_areas(cx);
        }
        view
    }

    /// Run `job` on the engine's tokio runtime (reqwest needs it) and hand the
    /// result back to the view.
    fn run_job<T: Send + 'static>(
        &self,
        job: impl Future<Output = Result<T>> + Send + 'static,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut Self, Result<T>, &mut Context<Self>) + 'static,
    ) -> tokio::task::AbortHandle {
        let handle = self.shared.runtime.spawn(job);
        let abort = handle.abort_handle();
        cx.spawn(async move |this, cx| {
            let result = match handle.await {
                Ok(result) => result,
                Err(e) if e.is_cancelled() => return,
                Err(e) => Err(e.into()),
            };
            let _ = this.update(cx, |this, cx| {
                done(this, result, cx);
                cx.notify();
            });
        })
        .detach();
        abort
    }

    fn set_bridge(&mut self, bridge: BridgeConfig) {
        if let Err(e) = self.shared.store.save_bridge(&bridge) {
            self.notice = Some(format!("Could not save the settings: {e:#}"));
        }
        self.shared.engine.set_bridge(bridge.clone());
        self.bridge = bridge;
    }

    fn discover(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        self.pairing = Pairing::Discovering;
        self.run_job(hue::discover(), cx, |this, result, cx| {
            this.pairing = Pairing::Idle;
            match result {
                Ok(found) if found.is_empty() => {
                    this.notice = Some("No bridge found. Enter its IP address instead; the Hue app shows it under Settings → Bridges.".into());
                }
                Ok(found) => {
                    let first = found[0].host.clone();
                    this.host.update(cx, |input, cx| input.set_text(first, cx));
                    this.discovered = found;
                }
                Err(e) => this.notice = Some(format!("Could not search for bridges: {e:#}")),
            }
        });
    }

    fn pair(&mut self, cx: &mut Context<Self>) {
        let host = hue::bridge_host(self.host.read(cx).text()).to_owned();
        if host.is_empty() {
            self.notice = Some("Enter the bridge's IP address first.".into());
            return;
        }
        self.notice = None;
        let device = self.shared.device_name.clone();
        let job = async move {
            let credentials = hue::pair_waiting(&host, &device).await?;
            Ok((host, credentials))
        };
        let abort = self.run_job(job, cx, |this, result, cx| {
            this.pairing = Pairing::Idle;
            match result {
                Ok((host, credentials)) => {
                    this.discovered.clear();
                    this.set_bridge(BridgeConfig {
                        host,
                        app_key: credentials.app_key,
                        client_key: credentials.client_key,
                        entertainment_config_id: String::new(),
                    });
                    this.load_areas(cx);
                }
                Err(e) => this.notice = Some(format!("Pairing failed: {e:#}")),
            }
        });
        self.pairing = Pairing::Waiting(abort);
    }

    fn cancel_pairing(&mut self) {
        if let Pairing::Waiting(abort) = std::mem::replace(&mut self.pairing, Pairing::Idle) {
            abort.abort();
        }
    }

    fn forget_bridge(&mut self, cx: &mut Context<Self>) {
        self.shared.engine.stop();
        let host = self.bridge.host.clone();
        self.set_bridge(BridgeConfig::default());
        self.host.update(cx, |input, cx| input.set_text(host, cx));
        self.areas.unload();
    }

    fn load_areas(&mut self, cx: &mut Context<Self>) {
        self.areas.unload();
        let bridge = self.bridge.clone();
        let job = async move {
            Bridge::new(&bridge.host, &bridge.app_key)?
                .entertainment_configurations()
                .await
        };
        let abort = self.run_job(job, cx, |this, result, _| {
            this.areas = match result {
                Ok(areas) => Areas::Loaded(areas),
                Err(e) => Areas::Failed(format!("{e:#}")),
            };
        });
        self.areas = Areas::Loading(abort);
    }

    fn choose_area(&mut self, id: String) {
        let mut bridge = self.bridge.clone();
        bridge.entertainment_config_id = id;
        self.set_bridge(bridge);
    }

    fn set_slider(&mut self, index: usize, fraction: f32, cx: &mut Context<Self>) {
        let spec = &SLIDERS[index];
        let value = (fraction * spec.max * 100.0).round() / 100.0;
        self.shared.engine.update_settings(|s| (spec.set)(s, value));
        let store = self.shared.store.clone();
        let engine = self.shared.engine.clone();
        // Replacing the task cancels the previous wait, so a drag saves once.
        self.save_settings = Some(cx.spawn(async move |_, cx| {
            cx.background_executor().timer(SAVE_DELAY).await;
            if let Err(e) = store.save_sync(&engine.settings()) {
                tracing::warn!("could not save settings: {e:#}");
            }
        }));
    }

    fn set_autostart(&mut self, item: autostart::LoginItem, cx: &mut Context<Self>) {
        if self.autostart.saving.is_some() {
            return;
        }
        self.autostart.saving = Some(item);
        self.run_job(autostart::set(item), cx, move |this, result, _| {
            this.autostart.saving = None;
            match result {
                Ok(()) => this.autostart.saved = item,
                Err(e) => this.notice = Some(format!("Could not change the login item: {e:#}")),
            }
        });
        cx.notify();
    }

    /// The chosen entertainment area, once the list is loaded.
    fn chosen_area(&self) -> Option<&hue::EntertainmentConfiguration> {
        let Areas::Loaded(areas) = &self.areas else {
            return None;
        };
        areas
            .iter()
            .find(|area| area.id == self.bridge.entertainment_config_id)
    }

    /// The dark top of the window: the room with its lights, or the bridge while pairing. One
    /// fades into the other when the bridge is paired or forgotten.
    fn render_hero(&self, window: &Window) -> impl IntoElement + use<> {
        let titlebar = decorations::titlebar_height(window);
        // As tall as the form leaves room for.
        let free = window.viewport_size().height - titlebar - PAIRING_FORM_HEIGHT;
        let pairing_height = free.clamp(px(120.), px(316.));
        let bridge_size = (pairing_height * 0.5).max(px(88.));
        let waiting = matches!(self.pairing, Pairing::Waiting(_));

        let scene = || div().absolute().top_0().left_0().size_full();
        let room = scene()
            .child(lamp_glows(&self.colors, self.lit, titlebar))
            .child(room_map(&self.map_lights(), &self.colors, self.lit).top(titlebar));
        let bridge = scene()
            .child(link_button_glow(
                titlebar + pairing_height * 0.5,
                bridge_size * 0.5,
                waiting,
            ))
            .child(
                div()
                    .absolute()
                    .top(titlebar)
                    .w_full()
                    .h(pairing_height)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(bridge_drawing(bridge_size, waiting)),
            );

        div()
            .relative()
            .flex_none()
            .overflow_hidden()
            .rounded_t(decorations::corner_radius(window))
            .bg(theme::night())
            .with_spring(
                "hero",
                motion::light(self.bridge.is_paired()),
                move |this, paired| {
                    let height = paired.interpolate(pairing_height, ROOM_HEIGHT);
                    // The last bit is hidden under the panel.
                    this.h(titlebar + height + PANEL_RADIUS)
                        .when(paired.0 < 0.99, |this| {
                            this.child(bridge.opacity(1. - paired.0.clamp(0., 1.)))
                        })
                        .when(paired.0 > 0.01, |this| {
                            this.child(room.opacity(paired.0.clamp(0., 1.)))
                        })
                },
            )
    }

    /// The lights to draw in the room: where they sample while syncing, else where the chosen
    /// area has them. A light that just went out still has its last colour, to fade from.
    fn map_lights(&self) -> Vec<MapLight> {
        let zones = if self.lit {
            self.colors.iter().map(|(zone, _)| *zone).collect()
        } else {
            self.chosen_area()
                .map_or_default(|area| Zone::for_area(&area.channels))
        };
        zones
            .iter()
            .enumerate()
            .map(|(i, zone)| MapLight {
                x: zone.x,
                y: zone.y,
                colour: self
                    .colors
                    .get(i)
                    .map_or_else(theme::night, |(_, colour)| light_colour(*colour)),
                name: (self.lit)
                    .then(|| self.status.lights.get(i))
                    .flatten()
                    .map(|name| name.clone().into()),
            })
            .collect()
    }

    fn headline(&self) -> (&'static str, String) {
        let setup = self.bridge.setup();
        if setup == Setup::Unpaired {
            return if matches!(self.pairing, Pairing::Waiting(_)) {
                (
                    "Press the link button",
                    "The round button on top of the bridge".into(),
                )
            } else {
                (
                    "Connect your Hue Bridge",
                    "One time only, takes a few seconds".into(),
                )
            };
        }
        let area = || {
            self.chosen_area().map_or_default(|area| {
                format!(
                    "{} · {}",
                    area.metadata.name,
                    light_count(area.channels.len())
                )
            })
        };
        match &self.status.state {
            EngineState::Streaming => {
                let latency = (self.status.latency)
                    .map_or_default(|latency| format!(" · ~{} ms", latency.as_millis().max(1)));
                let detail = format!("{} · {:.0} fps{latency}", self.status.area, self.status.fps);
                ("Syncing", detail)
            }
            EngineState::Starting => ("Starting…", "Waiting for the screen and the bridge".into()),
            EngineState::Error(_) => ("Sync stopped", area()),
            EngineState::Idle if setup == Setup::NoArea => {
                ("Choose an area", "Pick an entertainment area below".into())
            }
            EngineState::Idle => ("Ready to sync", area()),
        }
    }

    fn render_status(&self, theme: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let (headline, detail) = self.headline();
        let setup = self.bridge.setup();
        let syncing = self.status.state.is_active();
        let label = match self.status.state {
            _ if syncing => "Stop",
            EngineState::Error(_) => "Try again",
            _ => "Start",
        };

        div()
            .flex()
            .items_center()
            .gap_4()
            .pt(px(18.))
            .pb_4()
            .child(motion::fade_in(
                headline,
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(22.))
                            .line_height(px(28.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(headline),
                    )
                    .child(div().text_color(theme.muted).child(detail)),
            ))
            .when(setup != Setup::Unpaired, |this| {
                this.child(
                    button(
                        "sync",
                        label,
                        if syncing {
                            ButtonKind::Plain
                        } else {
                            ButtonKind::Primary
                        },
                        syncing || setup == Setup::Ready,
                        theme,
                        cx.listener(move |this, _, _, _| {
                            if syncing {
                                this.shared.engine.stop();
                            } else {
                                this.shared.engine.start();
                            }
                        }),
                    )
                    .min_w(px(92.))
                    .rounded_full()
                    .font_weight(FontWeight::SEMIBOLD)
                    .with_spring(
                        "sync-colour",
                        motion::control(syncing),
                        move |this, phase| {
                            this.bg(motion::mix(phase, theme.primary, theme.surface))
                                .border_color(motion::mix(phase, theme.primary, theme.border))
                                .text_color(motion::mix(phase, theme.primary_text, theme.text))
                        },
                    ),
                )
            })
    }

    /// The form shown until a bridge is paired.
    fn render_pairing(&self, theme: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let waiting = matches!(self.pairing, Pairing::Waiting(_));
        let busy = !matches!(self.pairing, Pairing::Idle);
        let action = if waiting {
            button(
                "cancel-pair",
                "Cancel",
                ButtonKind::Plain,
                true,
                theme,
                cx.listener(|this, _, _, cx| {
                    this.cancel_pairing();
                    cx.notify();
                }),
            )
        } else {
            button(
                "pair",
                "Pair",
                ButtonKind::Primary,
                !busy,
                theme,
                cx.listener(|this, _, _, cx| this.pair(cx)),
            )
        };
        section(theme)
            .py_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(heading("Bridge IP address"))
            .child(div().flex().gap_2().child(self.host.clone()).child(button(
                "discover",
                if matches!(self.pairing, Pairing::Discovering) {
                    "Searching…"
                } else {
                    "Find"
                },
                ButtonKind::Plain,
                !busy,
                theme,
                cx.listener(|this, _, _, cx| this.discover(cx)),
            )))
            .when(self.discovered.len() > 1, |this| {
                this.child(div().flex().flex_wrap().gap_2().children(
                    self.discovered.iter().enumerate().map(|(i, found)| {
                        let host = found.host.clone();
                        button(
                            SharedString::from(format!("found-{i}")),
                            found.host.clone(),
                            ButtonKind::Plain,
                            !busy,
                            theme,
                            cx.listener(move |this, _, _, cx| {
                                let host = host.clone();
                                this.host.update(cx, |input, cx| input.set_text(host, cx));
                            }),
                        )
                    }),
                ))
            })
            .child(
                small()
                    .text_color(theme.muted)
                    .child("Find looks for bridges on your network. The Hue app shows the address under Settings → Bridges."),
            )
            .child(
                action
                    .h(px(44.))
                    .rounded_full()
                    .font_weight(FontWeight::SEMIBOLD),
            )
    }

    fn render_areas(&self, theme: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let loading = matches!(self.areas, Areas::Loading(_));
        let refresh = div()
            .id("refresh-areas")
            .flex_none()
            .size(px(28.))
            .mr(px(-6.))
            .rounded(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .map(|this| {
                let icon = svg()
                    .data(REFRESH_ICON)
                    .size(px(16.))
                    .text_color(theme.muted);
                if loading {
                    this.child(icon.with_animation(
                        "loading-areas",
                        Animation::new(Duration::from_secs(1)).repeat(),
                        |icon, turn| {
                            icon.with_transformation(Transformation::rotate(percentage(turn)))
                        },
                    ))
                } else {
                    this.child(icon)
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.surface))
                        .tooltip(tooltip("Reload the areas from the bridge"))
                        .on_click(cx.listener(|this, _, _, cx| this.load_areas(cx)))
                }
            });
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(28.))
            .mb_2()
            .child(
                heading("Entertainment area")
                    .id("areas-heading")
                    .tooltip(tooltip("Each light follows the part of the screen where it stands in the area. To move a light, use the Hue app: Settings → Entertainment areas.")),
            )
            .child(refresh);
        let body = match &self.areas {
            // As tall as a tile, so the rest of the panel stays in place.
            Areas::Unloaded | Areas::Loading(_) => small()
                .h(TILE_HEIGHT)
                .text_color(theme.muted)
                .child("Loading areas…")
                .into_any_element(),
            Areas::Failed(e) => {
                banner(theme, format!("Could not list the areas: {e}")).into_any_element()
            }
            Areas::Loaded(areas) if areas.is_empty() => small()
                .text_color(theme.muted)
                .child("The bridge has no entertainment areas. Create one in the Hue app under Settings → Entertainment areas.")
                .into_any_element(),
            Areas::Loaded(areas) => motion::fade_in(
                "areas",
                div()
                    .grid()
                    .grid_cols(2)
                    .gap_2()
                    .children(areas.iter().map(|area| self.area_tile(area, theme, cx))),
            )
            .into_any_element(),
        };
        section(theme).pt_3().pb_4().child(header).child(body)
    }

    fn area_tile(
        &self,
        area: &hue::EntertainmentConfiguration,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let selected = area.id == self.bridge.entertainment_config_id;
        let in_use = area.status == "active" && !(selected && self.status.state.is_active());
        let id = area.id.clone();
        let zones = Zone::for_area(&area.channels);
        let mut detail = light_count(area.channels.len());
        if in_use {
            detail.push_str(" · in use");
        }
        let text = div()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .child(area.metadata.name.clone()),
            )
            .child(small().text_color(theme.muted).truncate().child(detail));
        div()
            .id(SharedString::from(format!("area-{}", area.id)))
            .min_w_0()
            .h(TILE_HEIGHT)
            .px_3()
            .flex()
            .items_center()
            .gap_3()
            .rounded(px(12.))
            .border_2()
            .bg(theme.surface)
            .cursor_pointer()
            .when(!selected, |this| {
                this.hover(|style| style.border_color(theme.border))
            })
            .when(in_use, |this| {
                this.tooltip(tooltip("Another app is streaming to this area"))
            })
            .on_click(cx.listener(move |this, _, _, _| this.choose_area(id.clone())))
            .with_spring(
                SharedString::from(format!("chosen-{}", area.id)),
                motion::control(selected),
                move |this, phase| {
                    this.border_color(motion::mix(phase, theme.surface, theme.accent))
                        .child(area_icon(
                            &zones,
                            motion::mix(phase, theme.muted, theme.accent),
                            theme,
                        ))
                        .child(text)
                },
            )
    }

    fn render_sliders(&self, theme: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        section(theme)
            .py(px(10.))
            .children(SLIDERS.iter().enumerate().map(|(index, spec)| {
                let value = (spec.get)(&self.settings);
                div()
                    .h(px(36.))
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .id(SharedString::from(format!("{}-label", spec.key)))
                            .flex_none()
                            .w(px(82.))
                            .tooltip(tooltip(spec.hint))
                            .child(spec.label),
                    )
                    .child(div().flex_1().min_w_0().child(slider(
                        spec.key,
                        value / spec.max,
                        spec.mark.map(|mark| mark / spec.max),
                        self.slider_bounds[index].clone(),
                        theme,
                        cx.listener(move |this, fraction: &f32, _, cx| {
                            this.set_slider(index, *fraction, cx);
                        }),
                    )))
                    .child(
                        div()
                            .flex_none()
                            .w(px(42.))
                            .text_right()
                            .text_color(theme.muted)
                            .child(format!("{:.0}%", value * 100.0)),
                    )
            }))
    }

    fn render_general(&self, theme: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let item = self.autostart.shown();
        section(theme)
            .py_2()
            .child(setting_row(
                "Start at login",
                "Opens in the tray when you log in.",
                switch(
                    "autostart",
                    item.enabled,
                    theme,
                    cx.listener(move |this, _, _, cx| {
                        let enabled = !item.enabled;
                        let next = autostart::LoginItem {
                            enabled,
                            start_syncing: enabled && item.start_syncing,
                        };
                        this.set_autostart(next, cx);
                    }),
                ),
            ))
            .child(
                div()
                    .overflow_hidden()
                    .child(setting_row(
                        "Start syncing at login",
                        "Syncs to the chosen area right away instead of waiting for you.",
                        switch(
                            "autostart-sync",
                            item.start_syncing,
                            theme,
                            cx.listener(move |this, _, _, cx| {
                                let next = autostart::LoginItem {
                                    start_syncing: !item.start_syncing,
                                    ..item
                                };
                                this.set_autostart(next, cx);
                            }),
                        ),
                    ))
                    .with_spring(
                        "autostart-sync-row",
                        motion::control(item.enabled),
                        |this, open| {
                            this.h(ROW_HEIGHT * open.0.clamp(0., 1.))
                                .opacity(open.0.clamp(0., 1.))
                        },
                    ),
            )
    }

    /// The paired bridge (or the version, before pairing) and links to the docs and the source.
    /// The source link asks for a star in passing: no prompt or banner, just the label.
    fn render_footer(&self, theme: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let version = &self.shared.version;
        let about = if self.bridge.is_paired() {
            div()
                .flex()
                .gap_1()
                .child(format!("Bridge {} ·", self.bridge.host))
                .child(
                    link(theme, "Forget").on_click(cx.listener(|this, _, _, cx| {
                        this.forget_bridge(cx);
                        cx.notify();
                    })),
                )
        } else {
            div().child(format!("lightmime {version}"))
        };
        let open = |label, url: &'static str| {
            link(theme, label).on_click(move |_, _, cx| cx.open_url(url))
        };
        section(theme)
            .pt(px(11.))
            .pb(px(13.))
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(theme.muted)
            .flex()
            .flex_wrap()
            .justify_between()
            .child(about)
            .child(
                div()
                    .flex()
                    .gap(px(14.))
                    .child(
                        open("Docs", concat!(env!("CARGO_PKG_HOMEPAGE"), "/docs/"))
                            .tooltip(tooltip(format!("Documentation for lightmime {version}"))),
                    )
                    .child(open("Star on GitHub", env!("CARGO_PKG_REPOSITORY"))),
            )
    }
}

/// Of one login setting.
const ROW_HEIGHT: Pixels = px(38.);
/// Of an entertainment area.
const TILE_HEIGHT: Pixels = px(60.);

fn setting_row(
    label: &'static str,
    hint: &'static str,
    control: impl IntoElement,
) -> impl IntoElement {
    div()
        .h(ROW_HEIGHT)
        .flex()
        .items_center()
        .gap_3()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .child(div().id(label).tooltip(tooltip(hint)).child(label)),
        )
        .child(control)
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(window, cx);
        let paired = self.bridge.is_paired();
        let panel = div()
            .id("main")
            .flex_1()
            .min_h_0()
            .mt(-PANEL_RADIUS)
            .overflow_y_scroll()
            .rounded_t(PANEL_RADIUS)
            .rounded_b(decorations::corner_radius(window))
            .bg(theme.bg)
            .child(
                // At least the panel's height, so the footer sits at the bottom.
                div()
                    .min_h_full()
                    .px_5()
                    .flex()
                    .flex_col()
                    .child(self.render_status(theme, cx))
                    .children(
                        self.status
                            .state
                            .error()
                            .map(ToOwned::to_owned)
                            .into_iter()
                            .chain(self.notice.clone())
                            .map(|message| {
                                motion::fade_in(
                                    SharedString::from(message.clone()),
                                    banner(theme, message).mb_4(),
                                )
                            }),
                    )
                    .child(if paired {
                        motion::fade_in(
                            "settings",
                            div()
                                .child(self.render_areas(theme, cx))
                                .child(self.render_sliders(theme, cx))
                                .child(self.render_general(theme, cx)),
                        )
                    } else {
                        motion::fade_in("pairing", div().child(self.render_pairing(theme, cx)))
                    })
                    .child(div().flex_1())
                    .child(self.render_footer(theme, cx)),
            );
        let content = div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.render_hero(window))
            .child(panel)
            .into_any_element();
        div()
            .size_full()
            .font_family(cx.global::<UiFont>().0.clone())
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(theme.text)
            .child(decorations::frame(
                window,
                theme,
                "lightmime",
                &self.drag,
                content,
            ))
    }
}

/// The room map follows the lights at most this often: every update repaints the whole
/// window, and the colours change on every frame sent (30–60 a second).
const COLOUR_REFRESH: Duration = Duration::from_millis(50);

/// Copy the latest value from `rx` into the view, at most once per `min_interval`, until either side goes away.
fn watch<T: Clone + 'static>(
    mut rx: tokio::sync::watch::Receiver<T>,
    min_interval: Duration,
    cx: &mut Context<MainView>,
    apply: fn(&mut MainView, T),
) -> Task<()> {
    cx.spawn(async move |this, cx| {
        while rx.changed().await.is_ok() {
            let value = rx.borrow_and_update().clone();
            let updated = this.update(cx, |this, cx| {
                apply(this, value);
                cx.notify();
            });
            if updated.is_err() {
                break;
            }
            if !min_interval.is_zero() {
                cx.background_executor().timer(min_interval).await;
            }
        }
    })
}

/// Part of the panel, set off from what is above it by a line.
fn section(theme: Theme) -> gpui::Div {
    div().flex_none().border_t_1().border_color(theme.divider)
}

fn heading(text: &'static str) -> gpui::Div {
    div().font_weight(FontWeight::SEMIBOLD).child(text)
}

fn small() -> gpui::Div {
    div().text_size(px(13.)).line_height(px(18.))
}

/// An error, until the next action.
fn banner(theme: Theme, message: String) -> gpui::Div {
    small()
        .px_3()
        .py(px(10.))
        .rounded(px(10.))
        .bg(theme.danger_bg)
        .text_color(theme.danger)
        .child(message)
}

fn link(theme: Theme, label: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(label)
        .text_color(theme.link)
        .cursor_pointer()
        .hover(Styled::underline)
        .child(label)
}

fn light_count(lights: usize) -> String {
    format!("{lights} {}", if lights == 1 { "light" } else { "lights" })
}

/// The panel's top corners, and how far it reaches over the room.
const PANEL_RADIUS: Pixels = px(16.);

/// The panel's height while pairing, with room for a message.
const PAIRING_FORM_HEIGHT: Pixels = px(400.);

const REFRESH_ICON: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="#000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M13.5 8A5.5 5.5 0 1 1 11.6 3.8L13.5 5.5M13.5 2.2V5.5H10.2"/></svg>"##;

/// A small screen with the area's lights around it.
fn area_icon(lights: &[Zone], colour: Hsla, theme: Theme) -> impl IntoElement + use<> {
    const DOT: f32 = 10.;
    let dots: Vec<_> = lights
        .iter()
        .map(|zone| {
            div()
                .absolute()
                .left(relative(zone.x))
                .top(relative(zone.y))
                .ml(px(-DOT / 2.))
                .mt(px(-DOT / 2.))
                .size(px(DOT))
                .rounded_full()
                // Sets the dot off from the screen's outline.
                .border(px(1.5))
                .border_color(theme.surface)
                .bg(colour)
        })
        .collect();
    div()
        .relative()
        .flex_none()
        .w(px(36.))
        .h(px(22.))
        .child(
            div()
                .size_full()
                .rounded(px(4.))
                .border(px(1.5))
                .border_color(theme.muted),
        )
        .children(dots)
}

/// The bridge with its link button, lit while it waits to be pressed.
fn bridge_drawing(size: Pixels, waiting: bool) -> impl IntoElement {
    let led = || div().size(px(4.)).rounded_full().bg(rgb(0x22_a5_c8));
    let button = size * 0.42;
    div()
        .relative()
        .size(size)
        .rounded(size * 0.2)
        .bg(linear_gradient(
            180.,
            linear_color_stop(rgb(0xf4_f2_ff), 0.),
            linear_color_stop(rgb(0xcf_cc_e6), 1.),
        ))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .absolute()
                .top(size * 0.125)
                .left_0()
                .w_full()
                .flex()
                .justify_center()
                .gap_3()
                .children([led(), led(), led()]),
        )
        .child(
            div()
                .size(button)
                .rounded_full()
                .border_4()
                .bg(rgb(0xe6_e3_f6))
                .with_spring("link-button-ring", motion::light(waiting), |this, lit| {
                    let (off, on) = (rgb(0xa9_a6_c6).into(), rgb(0x7c_5c_ff).into());
                    this.border_color(motion::mix(lit, off, on))
                }),
        )
}

/// Light on the wall around `centre`, a distance from the top left of the hero.
struct Glow {
    centre: Point<Pixels>,
    colour: Hsla,
    /// Of the bright middle, before it falls off.
    radius: Pixels,
}

/// Paints glows over the whole hero. gpui has no radial gradients, but a blurred shadow is one.
/// It stacks a shadow by its size without the blur, so a plain `.shadow()` would shine over the
/// panel next to it; a layer of the hero's size keeps them all below what is painted later.
fn glow_layer(glows: impl Fn(Size<Pixels>) -> Vec<Glow> + 'static) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            window.paint_layer(|window| {
                for glow in glows(bounds.size) {
                    let middle = size(glow.radius * 2., glow.radius * 2.);
                    window.paint_drop_shadows(
                        Bounds::centered_at(bounds.origin + glow.centre, middle),
                        Corners::all(glow.radius),
                        &[BoxShadow::new(px(0.), px(0.), glow.colour).blur_radius(px(48.))],
                    );
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The light each lamp throws on the wall behind the screen, pushed outward from the screen's
/// centre.
fn lamp_glows(
    colors: &[(Zone, ChannelColor)],
    lit: bool,
    titlebar: Pixels,
) -> impl IntoElement + use<> {
    let lamps: Vec<_> = colors
        .iter()
        .map(|(zone, colour)| (zone.x - 0.5, zone.y - 0.5, light_colour(*colour)))
        .collect();
    let glows = glow_layer(move |hero| {
        let middle = titlebar + ROOM_HEIGHT * 0.5;
        lamps
            .iter()
            .map(|&(x, y, colour)| Glow {
                centre: point(
                    hero.width * 0.5 + (SCREEN.width + px(60.)) * x,
                    middle + (SCREEN.height + px(34.)) * y,
                ),
                colour: colour.opacity(0.65),
                radius: px(40.),
            })
            .collect()
    });
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(glows)
        .with_spring("lamp-glows", motion::light(lit), |this, lit| {
            this.opacity(lit.0.clamp(0., 1.))
        })
}

/// Pulses behind the bridge while it waits for its link button.
fn link_button_glow(middle: Pixels, radius: Pixels, waiting: bool) -> impl IntoElement {
    let fill = || div().absolute().top_0().left_0().size_full();
    fill().with_spring("link-button", motion::light(waiting), move |this, lit| {
        // Not there at all when out, as the pulse keeps the window drawing.
        if lit.0 < 0.01 {
            return this;
        }
        this.opacity(lit.0.clamp(0., 1.)).child(
            fill().with_animation(
                "link-button-pulse",
                Animation::new(Duration::from_secs(2))
                    .repeat()
                    .with_easing(pulsating_between(0.4, 0.9))
                    .with_max_fps(30.),
                move |this, strength| {
                    this.child(glow_layer(move |hero| {
                        vec![Glow {
                            centre: point(hero.width * 0.5, middle),
                            colour: Hsla::from(rgb(0x7c_5c_ff)).opacity(strength),
                            radius: radius + px(16.),
                        }]
                    }))
                },
            ),
        )
    })
}

/// A light in the room map, at its place on the screen (0..1).
struct MapLight {
    x: f32,
    y: f32,
    /// While lit.
    colour: Hsla,
    name: Option<SharedString>,
}

/// The screen, with each light as a dot where it samples it. Hovering a dot names its light.
fn room_map(lights: &[MapLight], colors: &[(Zone, ChannelColor)], lit: bool) -> gpui::Div {
    const DOT: f32 = 14.;
    /// Larger than the dot, so it is easy to hover.
    const TARGET: f32 = 22.;
    let over_screen = || {
        div()
            .absolute()
            .left(relative(0.5))
            .top(MAP_MARGIN)
            .ml(SCREEN.width * -0.5)
            .w(SCREEN.width)
            .h(SCREEN.height)
    };
    let dots = lights.iter().enumerate().map(|(i, light)| {
        let colour = light.colour;
        let dot = div().size(px(DOT)).rounded_full().border_2().with_spring(
            ("light-colour", i),
            motion::light(lit),
            move |this, lit| {
                let edge = motion::mix(lit, rgb(0x6f_71_96).into(), theme::night().opacity(0.75));
                this.border_color(edge)
                    .bg(motion::mix(lit, theme::night(), colour))
            },
        );
        let target = div()
            .id(("light", i))
            .absolute()
            .ml(px(-TARGET / 2.))
            .mt(px(-TARGET / 2.))
            .size(px(TARGET))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .when_some(light.name.clone(), |this, name| {
                this.hover(|style| style.bg(hsla(0., 0., 1., 0.25)))
                    .tooltip_show_delay(TOOLTIP_DELAY)
                    .tooltip(tooltip(name))
            })
            .child(dot);
        // Glides to its new place when another area is chosen: across in the outer element, up
        // and down in the inner one.
        div()
            .absolute()
            .top_0()
            .h_full()
            .child(
                target.with_spring(("light-y", i), motion::light(light.y), |this, y| {
                    this.top(relative(y))
                }),
            )
            .with_spring(("light-x", i), motion::light(light.x), |this, x| {
                this.left(relative(x))
            })
    });
    let picture = div().size_full().child(picture(colors)).with_spring(
        "picture",
        motion::light(lit),
        |this, lit| this.opacity(lit.0.clamp(0., 1.)),
    );

    div()
        .absolute()
        .left_0()
        .w_full()
        .h(ROOM_HEIGHT)
        .child(
            over_screen()
                .p(px(4.))
                .rounded(px(8.))
                .bg(hsla(0., 0., 0., 1.))
                .border_1()
                .border_color(rgb(0x2c_2d_4a))
                .child(
                    div()
                        .size_full()
                        .rounded(PICTURE_RADIUS)
                        .bg(rgb(0x14_15_2a))
                        .child(picture),
                ),
        )
        .child(over_screen().children(dots))
}

const PICTURE_RADIUS: Pixels = px(4.);

/// The screen in the room map.
const SCREEN: Size<Pixels> = Size {
    width: px(208.),
    height: px(117.),
};

/// Above and below the screen in the room map.
const MAP_MARGIN: Pixels = px(34.);
const ROOM_HEIGHT: Pixels = px(117. + 2. * 34.);

/// What the lights say is on the screen. gpui's gradients have two colours, so it is a row of
/// them, each running from one light to the next.
fn picture(colors: &[(Zone, ChannelColor)]) -> impl IntoElement {
    let stops = picture_stops(colors);
    let last = stops.len().saturating_sub(2);
    let strips = stops.windows(2).enumerate().map(|(i, pair)| {
        let [(from, left), (to, right)] = [pair[0], pair[1]];
        div()
            .absolute()
            .top_0()
            .h_full()
            .left(relative(from))
            .w(relative(to - from))
            .when(i == 0, |this| this.rounded_l(PICTURE_RADIUS))
            .when(i == last, |this| this.rounded_r(PICTURE_RADIUS))
            .bg(linear_gradient(
                90.,
                linear_color_stop(left, 0.),
                linear_color_stop(right, 1.),
            ))
    });
    div().relative().size_full().children(strips)
}

/// The picture's colours from left to right, from 0 to 1: one stop per column of lights, the
/// average of the lights in it. Empty without lights.
fn picture_stops(colors: &[(Zone, ChannelColor)]) -> Vec<(f32, Rgba)> {
    /// Lights closer together than this share a stop.
    const COLUMN: f32 = 0.05;
    /// Dimmer than the lights, so their dots stand out.
    const DIM: f32 = 0.85;
    let mut lights: Vec<_> = colors.iter().collect();
    lights.sort_by(|(a, _), (b, _)| a.x.total_cmp(&b.x));
    let mut stops: Vec<_> = lights
        .chunk_by(|(a, _), (b, _)| b.x - a.x < COLUMN)
        .map(|column| {
            let count = column.len() as f32;
            let x = column.iter().map(|(zone, _)| zone.x).sum::<f32>() / count;
            let channel = |i: usize| {
                let sum: f32 = column.iter().map(|(_, c)| f32::from(c.rgb[i])).sum();
                sum / count / f32::from(u16::MAX) * DIM
            };
            let colour = Rgba {
                r: channel(0),
                g: channel(1),
                b: channel(2),
                a: 1.0,
            };
            (x, colour)
        })
        .collect();
    if let (Some(&(first, left)), Some(&(last, right))) = (stops.first(), stops.last()) {
        if first > 0.0 {
            stops.insert(0, (0.0, left));
        }
        if last < 1.0 {
            stops.push((1.0, right));
        }
    }
    stops
}

/// Short, as the dots are small and you look for one light after another.
const TOOLTIP_DELAY: Duration = Duration::from_millis(150);

fn light_colour(color: ChannelColor) -> Hsla {
    let channel = |i: usize| f32::from(color.rgb[i]) / f32::from(u16::MAX);
    Hsla::from(Rgba {
        r: channel(0),
        g: channel(1),
        b: channel(2),
        a: 1.0,
    })
}

#[cfg(test)]
impl MainView {
    /// Fill the window with a paired bridge, two areas and a running sync,
    /// without touching the network.
    pub(crate) fn show_demo(&mut self) {
        self.bridge = BridgeConfig {
            host: "192.168.1.20".into(),
            app_key: "demo".into(),
            client_key: "demo".into(),
            entertainment_config_id: "living-room".into(),
        };
        let area = |id: &str, name: &str, lights: &[(f32, f32)]| {
            let channels: Vec<_> = lights
                .iter()
                .enumerate()
                .map(|(i, (x, z))| serde_json::json!({ "channel_id": i, "position": { "x": x, "y": 0, "z": z } }))
                .collect();
            serde_json::from_value(serde_json::json!({
                "id": id,
                "metadata": { "name": name },
                "status": "inactive",
                "channels": channels,
            }))
            .expect("demo area")
        };
        self.areas = Areas::Loaded(vec![
            area(
                "living-room",
                "Living room",
                &[
                    (-1.0, 0.6),
                    (-1.0, -0.5),
                    (-0.3, 1.0),
                    (0.4, 1.0),
                    (1.0, 0.4),
                    (1.0, -0.6),
                ],
            ),
            area("desk", "Desk", &[(-1.0, 0.0), (1.0, 0.0)]),
        ]);
        self.autostart.saved = autostart::LoginItem {
            enabled: true,
            start_syncing: false,
        };
        self.status = Status::default();
        self.status.state = EngineState::Streaming;
        self.status.fps = 30.0;
        self.status.latency = Some(Duration::from_millis(3));
        self.status.area = "Living room".into();
        self.status.channels = 6;
        self.status.lights = [
            "Floor lamp left",
            "Hue Play left",
            "TV lightstrip (1/2)",
            "TV lightstrip (2/2)",
            "Floor lamp right",
            "Hue Play right",
        ]
        .map(String::from)
        .into();
        // Six lights around a film still: warm on the left, cool on the right. The landing page
        // (docs/site/index.html) puts hover targets on these dots with these names (`.lights`), and its
        // live hero (`.lamps`, hero.js) has the same six lights.
        self.lit = true;
        self.colors = vec![
            tests::light(0.0, 0.2, [65_535, 30_000, 8_000]),
            tests::light(0.0, 0.75, [65_535, 22_000, 4_000]),
            tests::light(0.35, 0.0, [61_000, 12_000, 40_000]),
            tests::light(0.7, 0.0, [36_000, 24_000, 65_535]),
            tests::light(1.0, 0.3, [8_000, 50_000, 60_000]),
            tests::light(1.0, 0.8, [10_000, 44_000, 58_000]),
        ];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn light(x: f32, y: f32, rgb: [u16; 3]) -> (Zone, ChannelColor) {
        (
            Zone {
                channel_id: 0,
                x,
                y,
            },
            ChannelColor { channel_id: 0, rgb },
        )
    }

    #[test]
    fn picture_runs_through_each_column_of_lights() {
        let max = u16::MAX;
        assert_eq!(picture_stops(&[]), []);
        let stops = picture_stops(&[
            light(1.0, 0.5, [0, 0, max]),
            light(0.2, 0.2, [max, 0, 0]),
            light(0.2, 0.8, [0, 0, 0]),
        ]);
        let xs: Vec<_> = stops.iter().map(|(x, _)| *x).collect();
        assert_eq!(xs, [0.0, 0.2, 1.0]);
        assert_eq!(stops[0].1, stops[1].1);
        assert!((stops[1].1.r - 0.425).abs() < 1e-6);
        assert!((stops[2].1.b - 0.85).abs() < 1e-6);
    }

    #[test]
    fn picture_of_one_light_is_one_colour() {
        let stops = picture_stops(&[light(0.5, 0.0, [u16::MAX; 3])]);
        assert_eq!(stops.len(), 3);
        assert!(stops.iter().all(|(_, colour)| *colour == stops[0].1));
    }
}
