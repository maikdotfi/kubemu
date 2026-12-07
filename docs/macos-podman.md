# Run kubemu on a MacBook with Podman Machine

Kubemu builds and runs on Linux. On macOS, use Podman Machine for Linux and run kubemu as root inside the VM so it can start real pods. Run `kubectl` and Helm on the Mac through an SSH tunnel.

## Build inside the VM

Have Podman and `kubectl` installed on the Mac, and run these commands from a checkout under your macOS home directory, which the default Podman Machine shares with the VM. The examples use `podman-machine-default` and assume it is Podman's default connection.

If you don't have a machine yet, run `podman machine init --memory 8192 podman-machine-default` to give the Rust build room. Run `podman machine start podman-machine-default` if it is stopped.

```sh
machine=podman-machine-default
build_dir="$PWD/target/podman-mac"
mkdir -p "$build_dir"
podman run --rm --security-opt label=disable \
  --volume "$PWD:/src:ro" --volume "$build_dir:/out:rw" --workdir /src \
  --env CARGO_TARGET_DIR=/out --env CARGO_PROFILE_RELEASE_LTO=off \
  --env CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 --env CARGO_PROFILE_RELEASE_STRIP=debuginfo \
  docker.io/library/rust:1.100-bookworm \
  sh -c 'cargo +"$RUST_VERSION" build --locked --release -p kubemu-cli' &&
podman machine ssh --username root "$machine" \
  "install -m 0755 '$build_dir/release/kubemu' /usr/local/bin/kubemu &&
   restorecon /usr/local/bin/kubemu"
```

The build container uses the VM's native Linux architecture, which is ARM64 on Apple Silicon. The SELinux option applies to the build container and lets it use the macOS shared directories. The binary and cluster state are installed on the VM's Linux filesystem.

## Start the cluster

Install a systemd service inside the VM:

```sh
podman machine ssh --username root "$machine" \
  'cat > /etc/systemd/system/kubemu.service &&
   restorecon /etc/systemd/system/kubemu.service &&
   systemctl daemon-reload &&
   systemctl enable --now kubemu.service' <<'UNIT'
[Unit]
Description=Kubemu local Kubernetes emulator
After=network.target

[Service]
Type=exec
RuntimeDirectory=kubemu-podman
RuntimeDirectoryMode=0700
StateDirectory=kubemu
StateDirectoryMode=0700
ExecStart=/usr/local/bin/kubemu up --executor real --host 127.0.0.1 --port 6443 --ingress-port 8080 --kubeconfig /run/kubemu-podman/kubeconfig
Delegate=yes
KillMode=mixed
KillSignal=SIGINT
Restart=on-failure
RestartSec=3s

[Install]
WantedBy=multi-user.target
UNIT

podman machine ssh --username root "$machine" \
  'journalctl -u kubemu.service -n 20 --no-pager'
```

Look for `cluster "kubemu" ready` in the logs. The service runs as root, starts with the VM, and keeps images and volumes under `/var/lib/kubemu` inside the VM. Cluster API objects live in memory and are cleared on restart.

## Connect from macOS

Keep the API and ingress on loopback. The API grants admin access to requests without credentials, so use SSH to forward the ports locally.

```sh
config_dir="$HOME/.kube/kubemu-podman"
mkdir -p "$config_dir"
chmod 700 "$config_dir"
port=$(podman machine inspect --format '{{.SSHConfig.Port}}' "$machine")
identity=$(podman machine inspect --format '{{.SSHConfig.IdentityPath}}' "$machine")
host_key=$(podman machine ssh --username root "$machine" 'cat /etc/ssh/ssh_host_ed25519_key.pub')
printf '[127.0.0.1]:%s %s\n' "$port" "$host_key" > "$config_dir/known_hosts"
cat > "$config_dir/ssh-config" <<EOF
Host kubemu-podman
    HostName 127.0.0.1
    Port $port
    User core
    IdentityFile "$identity"
    IdentitiesOnly yes
    StrictHostKeyChecking yes
    HostKeyAlgorithms ssh-ed25519
    UserKnownHostsFile "$config_dir/known_hosts"
    ExitOnForwardFailure yes
    ServerAliveInterval 15
    ServerAliveCountMax 3
    ControlMaster auto
    ControlPath "$config_dir/tunnel.sock"
    LocalForward 127.0.0.1:6443 127.0.0.1:6443
    LocalForward 127.0.0.1:8080 127.0.0.1:8080
EOF
```

Once the service is ready, run the following. After a VM restart, use the same commands to reconnect and fetch the cluster's new CA. Use the same `machine` and `config_dir` values in a new shell.

```sh
ssh -F "$config_dir/ssh-config" -O check kubemu-podman ||
  ssh -F "$config_dir/ssh-config" -fN kubemu-podman
(
  umask 077
  config_tmp=$(mktemp "$config_dir/config.XXXXXX")
  podman machine ssh --username root "$machine" 'cat /run/kubemu-podman/kubeconfig' > "$config_tmp" &&
    mv "$config_tmp" "$config_dir/config"
)
export KUBECONFIG="$config_dir/config"
kubectl get nodes
```

Follow the [quickstart from step 3](quickstart.md#3-deploy-your-app) to deploy an app. Its ingress example uses `127.0.0.1:8080` on the Mac.

## Stop

```sh
podman machine ssh --username root "$machine" 'systemctl stop kubemu.service'
ssh -F "$config_dir/ssh-config" -O exit kubemu-podman
```

Use `systemctl start kubemu.service` in the VM to start it again. It stays enabled for the next VM boot.
