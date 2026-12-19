//! mqtt service backend — Mosquitto MQTT broker.
//!
//! Implements `ServiceBackend` so the generic `service.*` tools
//! (deploy/backup/restore/configure/status/connect/sync) drive mqtt. No
//! `#[orca_tool]`s — the only orca dep is `plugin-toolkit`. Modeled on the
//! nfs StorageBackend. See orca/docs/PLUGIN-PROGRAM.md.
#![allow(clippy::disallowed_types)]

use plugin_toolkit::service::{
    BoxFuture, Mount, Routes, Runtime, ServiceBackend, ServiceCapability, ServiceError,
    ServiceStatus, WorkloadSpec,
};

pub const MOSQUITTO_IMAGE: &str = "eclipse-mosquitto:2.1.2-alpine@sha256:75d6662dee52c947dc9dd9c29f1d8d7ffef78ddaf38001caa09755681e8bbc98";
pub const PORT: u16 = 1883;
pub const CONFIG_DIR: &str = "/mosquitto/config";
pub const DATA_DIR: &str = "/mosquitto/data";

/// mqtt backend. Holds only the provider name; per-instance endpoint/creds
/// come from the instance id and `Routes` the generic `service.*` tools hand each op.
#[derive(Debug, Clone)]
pub struct MqttBackend {
    provider: &'static str,
}

impl MqttBackend {
    pub fn new(provider: &'static str) -> Self {
        Self { provider }
    }
}

impl ServiceBackend for MqttBackend {
    fn provider(&self) -> &str {
        self.provider
    }

    /// Runtimes mqtt can be placed on. `service.deploy` hands the
    /// `workload_spec` below to a matching deploy target — this backend never
    /// drives pct/docker itself (that mechanic lives in the deploy-target domain).
    fn runtimes(&self) -> Vec<Runtime> {
        vec![Runtime::Docker, Runtime::Podman, Runtime::Lxc, Runtime::Vm]
    }

    fn capabilities(&self) -> Vec<ServiceCapability> {
        vec![
            ServiceCapability::Deploy,
            ServiceCapability::Backup,
            ServiceCapability::Restore,
            ServiceCapability::Configure,
            ServiceCapability::Status,
        ]
    }

    fn default_port(&self) -> u16 {
        PORT
    }

    /// In-workload paths holding config/data. This is ALL mqtt declares for
    /// backup — the generic pluggable backup (tar for containers/LXC, PBS for
    /// Proxmox guests when available) snapshots these. No backup/restore code
    /// here; those are inherited from ServiceBackend's defaults.
    fn data_paths(&self) -> Vec<String> {
        vec![CONFIG_DIR.to_string(), DATA_DIR.to_string()]
    }

    fn workload_spec<'a>(
        &'a self,
        runtime: Runtime,
        instance: &'a str,
        routes: &'a Routes,
    ) -> BoxFuture<'a, Result<WorkloadSpec, ServiceError>> {
        Box::pin(async move {
            match runtime {
                Runtime::Docker | Runtime::Podman => Ok(WorkloadSpec {
                    name: instance.to_string(),
                    image: Some(MOSQUITTO_IMAGE.to_string()),
                    env: Vec::new(),
                    mounts: vec![
                        Mount::volume(format!("{instance}-config"), CONFIG_DIR),
                        Mount::volume(format!("{instance}-data"), DATA_DIR),
                    ],
                    ports: vec![format!("{}:{PORT}", routes.publish_port(PORT))],
                    loopback_publish: false,
                }),
                Runtime::Lxc | Runtime::Vm => {
                    Err(ServiceError::unimplemented("mqtt.workload_spec (lxc/vm)"))
                }
            }
        })
    }

    fn configure<'a>(
        &'a self,
        _instance: &'a str,
        _routes: &'a Routes,
        _config: &'a str,
    ) -> BoxFuture<'a, Result<(), ServiceError>> {
        // TODO: apply mqtt-specific config idempotently.
        Box::pin(async move { Err(ServiceError::unimplemented("mqtt.configure")) })
    }

    fn status<'a>(
        &'a self,
        _instance: &'a str,
        _routes: &'a Routes,
    ) -> BoxFuture<'a, Result<ServiceStatus, ServiceError>> {
        // TODO: real health/diagnostics.
        Box::pin(async move { Err(ServiceError::unimplemented("mqtt.status")) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declares_provider() {
        let b = MqttBackend::new("mqtt");
        assert_eq!(b.provider(), "mqtt");
    }

    #[tokio::test]
    async fn workload_spec_pins_image_ports_and_mounts() {
        let b = MqttBackend::new("mqtt");
        let spec = b
            .workload_spec(Runtime::Docker, "mqtt", &Routes::new())
            .await
            .unwrap();
        assert_eq!(spec.name, "mqtt");
        assert_eq!(spec.image.as_deref(), Some(MOSQUITTO_IMAGE));
        assert!(MOSQUITTO_IMAGE.contains("@sha256:"));
        assert_eq!(spec.ports, vec!["1883:1883"]);
        let targets: Vec<&str> = spec.mounts.iter().map(|m| m.target.as_str()).collect();
        assert_eq!(targets, vec!["/mosquitto/config", "/mosquitto/data"]);
        for m in &spec.mounts {
            assert_eq!(format!("{:?}", m.kind), "Volume", "{m:?}");
            assert_eq!(m.validation_error(), None);
        }
        let sources: Vec<&str> = spec.mounts.iter().map(|m| m.source.as_str()).collect();
        assert_eq!(sources, vec!["mqtt-config", "mqtt-data"]);
        assert_eq!(b.data_paths(), vec!["/mosquitto/config", "/mosquitto/data"]);
    }

    #[tokio::test]
    async fn workload_spec_lxc_and_vm_are_not_yet_implemented() {
        let b = MqttBackend::new("mqtt");
        for runtime in [Runtime::Lxc, Runtime::Vm] {
            assert!(b
                .workload_spec(runtime, "mqtt", &Routes::new())
                .await
                .is_err());
        }
    }
}
