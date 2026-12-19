# Mosquitto MQTT on Docker

A standalone deployment: the Eclipse Mosquitto MQTT broker in a **Docker**
container (Podman works the same with `podman compose`). This is the message
bus that Zigbee2MQTT, Z-Wave JS UI, and Home Assistant publish to. Nothing here
needs orca.

> Placeholders: `<docker-host>` = the machine running Docker, `<ip>` = its LAN
> address, `<stack-dir>` = the directory holding `compose.yml` on
> `<docker-host>`.

- **Port**: 1883 (MQTT)
- **Image**: `eclipse-mosquitto:2.1.2-alpine`, pinned by digest
- **Footprint**: 128 MiB memory limit — Mosquitto is tiny
- **Data**: two named volumes on `<docker-host>`'s local disk — `config` and
  `data`. Never put them on an NFS/SMB mount; Mosquitto's persistence file and
  password file expect local filesystem semantics.

---

## Step 1 — Write the compose file

`<stack-dir>/compose.yml`:

```yaml
services:
  mqtt:
    image: eclipse-mosquitto:2.1.2-alpine@sha256:75d6662dee52c947dc9dd9c29f1d8d7ffef78ddaf38001caa09755681e8bbc98
    container_name: mqtt
    restart: unless-stopped
    ports:
      - "<ip>:1883:1883/tcp"
    volumes:
      - mqtt-config:/mosquitto/config
      - mqtt-data:/mosquitto/data
    mem_limit: 128m
    healthcheck:
      test: ["CMD", "nc", "-z", "127.0.0.1", "1883"]
      interval: 30s
      timeout: 5s
      retries: 3
    logging:
      driver: json-file
      options:
        max-size: "10m"
        max-file: "3"

volumes:
  mqtt-config:
  mqtt-data:
```

Bind the port to `<ip>`, not `0.0.0.0`, so the broker is only reachable on the
LAN interface you chose.

## Step 2 — Write the broker config

Anonymous access is off; every client authenticates against a password file.
Create the config inside the `config` volume:

```bash
cd <stack-dir>
docker compose run --rm --no-deps mqtt sh -c 'cat > /mosquitto/config/mosquitto.conf << EOF
listener 1883
allow_anonymous false
password_file /mosquitto/config/passwd
persistence true
persistence_location /mosquitto/data/
EOF'
docker compose run --rm --no-deps mqtt \
  mosquitto_passwd -c /mosquitto/config/passwd homeassistant
```

Add one user per client (`zigbee2mqtt`, `zwave-js-ui`, …) with
`mosquitto_passwd /mosquitto/config/passwd <user>` (no `-c`, which would
truncate the file).

## Step 3 — Start

```bash
docker compose up -d
docker compose ps          # STATUS should reach "healthy"
```

## Step 4 — Verify

```bash
# subscribe in one shell
docker compose exec mqtt mosquitto_sub -h 127.0.0.1 -u homeassistant -P <pass> -t 'test/#' -v
# publish from another
docker compose exec mqtt mosquitto_pub -h 127.0.0.1 -u homeassistant -P <pass> -t 'test/hello' -m 'ok'
```

Point Zigbee2MQTT / Z-Wave JS UI / Home Assistant at `mqtt://<ip>:1883`.

## Backup & restore

The two volumes are the whole service state. Stop the container for a clean
copy:

```bash
docker compose stop mqtt
docker run --rm -v mqtt-config:/c -v mqtt-data:/d -v "$PWD":/out alpine \
  tar czf /out/mqtt_$(date +%Y%m%d).tar.gz /c /d
docker compose start mqtt
```

## With orca

`orca service.deploy mqtt --runtime docker` renders the image, the published
port (bound to the instance's `lan_v4` address), and the `config`/`data` named
volumes. orca's deploy spec does not yet carry the memory limit, healthcheck, or
log caps above; the broker config and password file are written as in Step 2.

## Troubleshooting

**Clients can't connect** — confirm the port is published on the right address:
`docker compose port mqtt 1883`, and check the firewall on `<docker-host>`.

**Auth failures** — with `allow_anonymous false` every client needs
credentials; re-check each integration's MQTT username/password.

**Container restarts in a loop** — `docker compose logs mqtt`; a config syntax
error or a missing `passwd` file stops Mosquitto at startup.
