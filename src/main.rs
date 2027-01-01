plugin_toolkit::instrument::bootstrap!();
use plugin_toolkit::plugin::PluginServer;

fn main() -> plugin_toolkit::anyhow::Result<()> {
    PluginServer::named("mqtt", plugin_toolkit::plugin_version!())
        .service(mqtt::MqttBackend::new("mqtt"))
        .serve()
}
