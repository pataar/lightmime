//! Home Assistant integration over MQTT discovery: a sync switch, an area select, sliders for
//! the live settings, and status sensors.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use lightmime_core::config::{MAX_SATURATION, MAX_SMOOTHING};
use lightmime_core::hue::{Bridge, EntertainmentConfiguration};
use lightmime_core::{BridgeConfig, Engine, EngineState, Status, SyncSettings};
use openssl::x509::X509;
use rumqttc::tokio_native_tls::native_tls;
use rumqttc::{
    AsyncClient, Event, Incoming, LastWill, MqttOptions, QoS, TlsConfiguration, Transport,
};
use serde_json::{Value, json};
use tokio::sync::watch;

use crate::settings::{AppConfig, MqttConfig};

/// The fps sensor changes every second; publishing that often only fills the
/// recorder.
const FPS_INTERVAL: Duration = Duration::from_secs(10);

/// Dragging a slider in Home Assistant sends a burst of values; write the
/// config once it settles instead of for each one.
const SAVE_DELAY: Duration = Duration::from_secs(1);

/// A slider exposed to Home Assistant, shown as a percentage.
struct Slider {
    key: &'static str,
    name: &'static str,
    icon: &'static str,
    /// Upper bound of the setting itself; Home Assistant gets it in percent.
    max: f32,
    get: fn(&SyncSettings) -> f32,
    set: fn(&mut SyncSettings, f32),
}

const SLIDERS: &[Slider] = &[
    Slider {
        key: "brightness",
        name: "Brightness",
        icon: "mdi:brightness-6",
        max: 1.0,
        get: |s| s.brightness,
        set: |s, v| s.brightness = v,
    },
    Slider {
        key: "smoothing",
        name: "Smoothing",
        icon: "mdi:blur",
        max: MAX_SMOOTHING,
        get: |s| s.smoothing,
        set: |s, v| s.smoothing = v,
    },
    Slider {
        key: "saturation",
        name: "Saturation",
        icon: "mdi:palette",
        max: MAX_SATURATION,
        get: |s| s.saturation,
        set: |s, v| s.saturation = v,
    },
];

/// What the status topics last carried.
#[derive(Default)]
struct Published {
    /// State, area and channels.
    shown: Option<(EngineState, String, usize)>,
    /// None until the first publish; `Instant::now() - FPS_INTERVAL` panics in the first seconds after boot.
    fps_at: Option<Instant>,
}

pub struct MqttBridge {
    config: MqttConfig,
    node: String,
    engine: Engine,
    /// Settings changed from Home Assistant are written back here.
    config_path: PathBuf,
}

impl MqttBridge {
    pub fn new(config: MqttConfig, engine: Engine, config_path: PathBuf) -> Self {
        let node = if config.node_id.is_empty() {
            hostname::get()
                .ok()
                .and_then(|h| h.into_string().ok())
                .unwrap_or_else(|| "lightmime".into())
        } else {
            config.node_id.clone()
        };
        let node = node
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect();
        Self {
            config,
            node,
            engine,
            config_path,
        }
    }

    fn topic(&self, suffix: &str) -> String {
        format!("{}/{}/{suffix}", self.config.base_topic, self.node)
    }

    /// Run until `shutdown` flips to true, then mark the device offline.
    pub async fn run(self, mut shutdown: watch::Receiver<bool>) -> Result<()> {
        let mut options = MqttOptions::new(
            format!("lightmime-{}", self.node),
            &self.config.host,
            self.config.port,
        );
        options.set_keep_alive(Duration::from_secs(30));
        if self.config.tls {
            options.set_transport(self.tls_transport()?);
        }
        if !self.config.username.is_empty() {
            options.set_credentials(&self.config.username, &self.config.password);
        }
        options.set_last_will(LastWill::new(
            self.topic("availability"),
            "offline",
            QoS::AtLeastOnce,
            true,
        ));
        let (client, mut events) = AsyncClient::new(options, 32);

        let mut status_rx = self.engine.subscribe();
        let mut bridge_rx = self.engine.subscribe_bridge();
        let mut published = Published::default();
        let mut save_pending = false;
        /* rumqttc only drains its request queue while connected, so publishing during an outage fills it and the next
        publish blocks this loop, which then never polls the event loop to reconnect. `announce` catches up instead. */
        let mut connected = false;
        let save_timer = tokio::time::sleep(Duration::ZERO);
        tokio::pin!(save_timer);
        tracing::info!(
            "connecting to MQTT broker {}:{}{}",
            self.config.host,
            self.config.port,
            if self.config.tls { " over TLS" } else { "" }
        );

        loop {
            tokio::select! {
                event = events.poll() => match event {
                    Ok(Event::Incoming(Incoming::ConnAck(_))) => {
                        tracing::info!("connected to MQTT");
                        connected = true;
                        self.announce(&client).await?;
                    }
                    Ok(Event::Incoming(Incoming::Publish(message))) => {
                        let payload = String::from_utf8_lossy(&message.payload).trim().to_owned();
                        let changed = self.handle_command(&client, &message.topic, &payload).await?;
                        if changed && !save_pending {
                            save_pending = true;
                            save_timer.as_mut().reset(tokio::time::Instant::now() + SAVE_DELAY);
                        }
                    }
                    Ok(_) => {}
                    Err(e) => {
                        connected = false;
                        tracing::warn!("MQTT connection error: {e}; retrying in 5 s");
                        // There is no connection to say goodbye on, so a
                        // shutdown during the wait just ends the loop.
                        tokio::select! {
                            () = tokio::time::sleep(Duration::from_secs(5)) => {}
                            _ = shutdown.wait_for(|stop| *stop) => {
                                if save_pending {
                                    self.persist_settings();
                                }
                                break;
                            }
                        }
                    }
                },
                () = &mut save_timer, if save_pending => {
                    save_pending = false;
                    self.persist_settings();
                }
                () = async { let _ = shutdown.wait_for(|stop| *stop).await; } => {
                    if save_pending {
                        self.persist_settings();
                    }
                    let status = self.engine.status();
                    self.publish_status(&client, &status).await?;
                    self.publish_fps(&client, status.fps).await?;
                    client
                        .publish(self.topic("availability"), QoS::AtLeastOnce, true, "offline")
                        .await?;
                    client.disconnect().await?;
                    // Drive the event loop until the disconnect has gone out.
                    let flush = async { while events.poll().await.is_ok() {} };
                    let _ = tokio::time::timeout(Duration::from_secs(2), flush).await;
                    break;
                }
                // A change while disconnected is published by `announce`, and once more here after it.
                Ok(()) = bridge_rx.changed(), if connected => self.publish_area(&client).await?,
                changed = status_rx.changed() => {
                    if changed.is_err() {
                        break;
                    }
                    if !connected {
                        continue;
                    }
                    let status = status_rx.borrow_and_update().clone();
                    self.publish_changes(&client, &status, &mut published).await?;
                }
            }
        }
        Ok(())
    }

    fn tls_transport(&self) -> Result<Transport> {
        // OpenSSL reads the system's CAs itself.
        let mut builder = native_tls::TlsConnector::builder();
        if !self.config.ca_file.is_empty() {
            let file = &self.config.ca_file;
            let pem =
                std::fs::read(file).with_context(|| format!("reading MQTT CA file {file}"))?;
            let certs = X509::stack_from_pem(&pem)
                .with_context(|| format!("parsing MQTT CA file {file}"))?;
            ensure!(!certs.is_empty(), "no certificates in MQTT CA file {file}");
            // Trust only the given CA, not the system's as well.
            builder.disable_built_in_roots(true);
            for cert in certs {
                builder.add_root_certificate(native_tls::Certificate::from_der(&cert.to_der()?)?);
            }
        }
        let connector = builder.build().context("setting up TLS for MQTT")?;
        Ok(Transport::tls_with_config(
            TlsConfiguration::NativeConnector(connector),
        ))
    }

    /// Publish discovery configs, subscribe to commands and push current state.
    /// Runs on every (re)connect so Home Assistant restarts are handled too.
    async fn announce(&self, client: &AsyncClient) -> Result<()> {
        let mut entities: Vec<(&str, &str, Value)> = vec![
            (
                "switch",
                "sync",
                json!({
                    "name": "Sync",
                    "icon": "mdi:television-ambient-light",
                    "state_topic": self.topic("sync/state"),
                    "command_topic": self.topic("sync/set"),
                }),
            ),
            (
                "sensor",
                "status",
                json!({
                    "name": "Status",
                    "icon": "mdi:information-outline",
                    "state_topic": self.topic("status/state"),
                    "json_attributes_topic": self.topic("status/attributes"),
                    "device_class": "enum",
                    "options": EngineState::LABELS,
                }),
            ),
            (
                "sensor",
                "fps",
                json!({
                    "name": "Frame rate",
                    "icon": "mdi:speedometer",
                    "state_topic": self.topic("fps/state"),
                    "unit_of_measurement": "fps",
                    "state_class": "measurement",
                    "entity_category": "diagnostic",
                }),
            ),
        ];
        for slider in SLIDERS {
            entities.push((
                "number",
                slider.key,
                json!({
                    "name": slider.name,
                    "icon": slider.icon,
                    "state_topic": self.topic(&format!("{}/state", slider.key)),
                    "command_topic": self.topic(&format!("{}/set", slider.key)),
                    "min": 0,
                    "max": (slider.max * 100.0).round(),
                    "step": 1,
                    "unit_of_measurement": "%",
                    "mode": "slider",
                    "entity_category": "config",
                }),
            ));
        }

        for (component, key, config) in entities {
            self.publish_entity(client, component, key, config).await?;
        }

        client
            .subscribe(self.topic("+/set"), QoS::AtLeastOnce)
            .await?;
        // Re-announce when Home Assistant restarts.
        client
            .subscribe(
                format!("{}/status", self.config.discovery_prefix),
                QoS::AtLeastOnce,
            )
            .await?;
        client
            .publish(self.topic("availability"), QoS::AtLeastOnce, true, "online")
            .await?;
        self.publish_settings(client).await?;
        let status = self.engine.status();
        self.publish_status(client, &status).await?;
        self.publish_fps(client, status.fps).await?;
        self.publish_area(client).await
    }

    /// Publish one entity's discovery config, with what every entity shares added.
    async fn publish_entity(
        &self,
        client: &AsyncClient,
        component: &str,
        key: &str,
        mut config: Value,
    ) -> Result<()> {
        let object = config.as_object_mut().expect("entity config is an object");
        let id = format!("lightmime_{}_{key}", self.node);
        object.insert("unique_id".into(), json!(id));
        object.insert("object_id".into(), json!(id));
        object.insert(
            "availability_topic".into(),
            json!(self.topic("availability")),
        );
        object.insert(
            "device".into(),
            json!({
                "identifiers": [format!("lightmime_{}", self.node)],
                "name": format!("lightmime ({})", self.node),
                "manufacturer": "lightmime",
                "model": "Hue Entertainment screen sync",
                "sw_version": env!("CARGO_PKG_VERSION"),
            }),
        );
        let topic = format!(
            "{}/{component}/lightmime_{}/{key}/config",
            self.config.discovery_prefix, self.node
        );
        client
            .publish(topic, QoS::AtLeastOnce, true, config.to_string())
            .await?;
        Ok(())
    }

    /// Publish the area select with the bridge's areas as its options, and the chosen one.
    /// Left as it was when the bridge does not answer.
    ///
    /// shortcut: areas added or renamed in the Hue app show up on the next (re)connect or bridge change.
    async fn publish_area(&self, client: &AsyncClient) -> Result<()> {
        let bridge = self.engine.bridge();
        let Some(areas) = list_areas(&bridge).await else {
            return Ok(());
        };
        let names: Vec<&str> = areas.iter().map(|a| a.metadata.name.as_str()).collect();
        let config = json!({
            "name": "Area",
            "icon": "mdi:sofa",
            "state_topic": self.topic("area/state"),
            "command_topic": self.topic("area/set"),
            "options": names,
        });
        self.publish_entity(client, "select", "area", config)
            .await?;
        // Home Assistant shows "None" as unknown.
        let chosen = areas
            .iter()
            .find(|a| a.id == bridge.entertainment_config_id)
            .map_or("None", |a| a.metadata.name.as_str());
        client
            .publish(self.topic("area/state"), QoS::AtLeastOnce, true, chosen)
            .await?;
        Ok(())
    }

    /// Use the area Home Assistant chose, and keep it across restarts. The bridge watch in
    /// [`Self::run`] publishes the new state.
    async fn choose_area(&self, wanted: &str) {
        let mut bridge = self.engine.bridge();
        let Some(areas) = list_areas(&bridge).await else {
            return;
        };
        // The window may have forgotten or re-paired the bridge while the areas loaded.
        if self.engine.bridge() != bridge {
            return;
        }
        let Some(area) = EntertainmentConfiguration::find(&areas, wanted) else {
            tracing::warn!("ignoring unknown entertainment area {wanted:?}");
            return;
        };
        // Choosing it again would restart a running session for nothing.
        if area.id == bridge.entertainment_config_id {
            return;
        }
        bridge.entertainment_config_id.clone_from(&area.id);
        let result = AppConfig::update(&self.config_path, |config| {
            config
                .core
                .bridge
                .entertainment_config_id
                .clone_from(&area.id);
        });
        if let Err(e) = result {
            tracing::warn!("could not save the entertainment area: {e:#}");
        }
        self.engine.set_bridge(bridge);
    }

    /// Handle one incoming message; returns whether the settings changed and
    /// need saving.
    async fn handle_command(
        &self,
        client: &AsyncClient,
        topic: &str,
        payload: &str,
    ) -> Result<bool> {
        if topic == format!("{}/status", self.config.discovery_prefix) {
            if payload == "online" {
                self.announce(client).await?;
            }
            return Ok(false);
        }
        let Some(key) = topic
            .strip_prefix(&self.topic(""))
            .and_then(|rest| rest.strip_suffix("/set"))
        else {
            return Ok(false);
        };

        if key == "area" {
            self.choose_area(payload).await;
            return Ok(false);
        }
        if key == "sync" {
            match payload {
                "ON" => self.engine.start(),
                "OFF" => self.engine.stop(),
                other => tracing::warn!("ignoring sync command {other:?}"),
            }
            return Ok(false);
        }
        let Some(slider) = SLIDERS.iter().find(|s| s.key == key) else {
            return Ok(false);
        };
        let Ok(percent) = payload.parse::<f32>() else {
            tracing::warn!("ignoring non-numeric {key} value {payload:?}");
            return Ok(false);
        };
        self.engine
            .update_settings(|s| (slider.set)(s, percent / 100.0));
        self.publish_settings(client).await?;
        Ok(true)
    }

    async fn publish_settings(&self, client: &AsyncClient) -> Result<()> {
        let settings = self.engine.settings();
        for slider in SLIDERS {
            let value = ((slider.get)(&settings) * 100.0).round();
            client
                .publish(
                    self.topic(&format!("{}/state", slider.key)),
                    QoS::AtLeastOnce,
                    true,
                    value.to_string(),
                )
                .await?;
        }
        Ok(())
    }

    async fn publish_status(&self, client: &AsyncClient, status: &Status) -> Result<()> {
        client
            .publish(
                self.topic("sync/state"),
                QoS::AtLeastOnce,
                true,
                if status.state.is_active() {
                    "ON"
                } else {
                    "OFF"
                },
            )
            .await?;
        client
            .publish(
                self.topic("status/state"),
                QoS::AtLeastOnce,
                true,
                status.state.label(),
            )
            .await?;
        let attributes = json!({
            "area": status.area,
            "channels": status.channels,
            "error": status.state.error(),
        });
        client
            .publish(
                self.topic("status/attributes"),
                QoS::AtLeastOnce,
                true,
                attributes.to_string(),
            )
            .await?;
        Ok(())
    }

    /// Publish what changed since `published`: the engine notifies for every fps update, which is
    /// throttled to [`FPS_INTERVAL`] while streaming.
    async fn publish_changes(
        &self,
        client: &AsyncClient,
        status: &Status,
        published: &mut Published,
    ) -> Result<()> {
        let shown = (status.state.clone(), status.area.clone(), status.channels);
        if published.shown.as_ref() != Some(&shown) {
            self.publish_status(client, status).await?;
            published.shown = Some(shown);
        }
        if published.fps_at.is_none_or(|t| t.elapsed() >= FPS_INTERVAL)
            || status.state != EngineState::Streaming
        {
            self.publish_fps(client, status.fps).await?;
            published.fps_at = Some(Instant::now());
        }
        Ok(())
    }

    async fn publish_fps(&self, client: &AsyncClient, fps: f32) -> Result<()> {
        client
            .publish(
                self.topic("fps/state"),
                QoS::AtMostOnce,
                false,
                fps.to_string(),
            )
            .await?;
        Ok(())
    }

    /// Keep slider changes across restarts.
    fn persist_settings(&self) {
        let settings = self.engine.settings();
        let result = AppConfig::update(&self.config_path, |config| config.core.sync = settings);
        if let Err(e) = result {
            tracing::warn!("could not save settings: {e:#}");
        }
    }
}

/// The bridge's entertainment areas, none when not paired; None, logged, when the bridge does not answer.
async fn list_areas(bridge: &BridgeConfig) -> Option<Vec<EntertainmentConfiguration>> {
    if !bridge.is_paired() {
        return Some(Vec::new());
    }
    let areas = async {
        Bridge::new(&bridge.host, &bridge.app_key)?
            .entertainment_configurations()
            .await
    };
    areas
        .await
        .inspect_err(|e| tracing::warn!("could not list the entertainment areas: {e:#}"))
        .ok()
}
