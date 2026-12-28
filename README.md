# Ferron Gateway

Kubernetes Gateway / Ingress operator ([kube-rs](https://kube.rs)) with a [Ferron 3](https://ferron.sh) data plane.

Takes the practical pieces of nginx-ingress, Traefik, Istio, and Cilium, plus Ferron-native ops: `control_plane` span links, validate/doctor before reload, abuse bans, p2c-ewma, and staged migrations.

## Why

| | Typical ingress / mesh | Ferron Gateway |
|---|---|---|
| Data plane | nginx / Envoy / Go proxy | Ferron 3 (HTTP/3, p2c-ewma, abuse bans) |
| Control ↔ request traces | usually none | `control_plane` metadata + OTEL span links |
| On-demand TLS | rare | built into Ferron |
| Config safety | reload and hope | `validate` / `doctor` before publish |
| Migrations | manual | `FerronMigration` (observe → cutover) |

## Architecture

```text
Gateway API / Ingress / FerronPolicy / FerronObservability / FerronMigration
                              │
                 ferron-gateway-operator (kube-rs Deployment)
                              │
                   Ferron config ConfigMaps
                              │
                    Ferron 3 data-plane pods
```

Operator stays a **Deployment** (optional HA + leader election). Data plane defaults to Deployment; DaemonSet is an explicit ops choice.

## Crates

| Crate | Role |
|---|---|
| `ferron-gateway-api` | CRDs (`ferron.dev`) |
| `ferron-gateway-dataplane` | IR → `ferron.conf` |
| `ferron-gateway-migrate` | nginx / Traefik / Istio / Cilium converters |
| `ferron-gateway-controllers` | reconcilers |
| `ferron-gateway-operator` | binary + `ferron-gateway-crdgen` |

## Quick start

```bash
cargo run -p ferron-gateway-operator --bin ferron-gateway-crdgen > deploy/crds/ferron-gateway.crds.yaml
kubectl apply -f deploy/namespace.yaml
kubectl apply -f deploy/crds/ferron-gateway.crds.yaml
kubectl apply -f deploy/rbac/role.yaml
kubectl apply -f deploy/gatewayclass.yaml

# Local (current kubecontext)
cargo run -p ferron-gateway-operator

# Or in-cluster (local tag, imagePullPolicy: Never)
kubectl apply -f deploy/operator.yaml
```

IngressClass / GatewayClass name: `ferron` (not the cluster default).

### Migration

```bash
kubectl apply -f examples/migration-nginx.yaml
kubectl get fmig from-nginx -o yaml
```

Modes: `observe` → `translate` → `dual-write` → `cutover` (`spec.enabled` must be true).

## Defaults

**On:** validate-before-reload, p2c-ewma, health checks, circuit breaking, retry budgets, W3C trace propagation, JSON access logs.

**Off** (ops choice): ACME, on-demand TLS, ServiceMonitor, full OTLP sampling (default ratio `0.1`), DaemonSet mode, abuse bans (`FerronPolicy`).

## Dev

```bash
mise install   # optional: pin local tool versions
mise run check    # fmt + clippy + test
mise run ci       # full local gate
mise run image    # docker build --load
```

CI: `ci.yml` (quality/security) · `build.yml` (image, no push) · `publish.yml` (tag → GHCR + Syft SBOM + cosign).

Branching: [docs/BRANCHING.md](docs/BRANCHING.md).

## License

[MIT](LICENSE)
