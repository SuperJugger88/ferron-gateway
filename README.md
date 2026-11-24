# Ferron Gateway

**Ferron Gateway** — Kubernetes Gateway / Ingress control plane на [kube-rs](https://kube.rs), dataplane — [Ferron 3](https://ferron.sh).

Смесь лучших идей **Cilium** (node dataplane), **Istio/Envoy** (traffic policy / canary / retries), **Traefik** (динамический routing), **nginx-ingress** (Ingress class UX) — с архитектурой Ferron: memory-safe Rust binary, production debugging, `control_plane` span links.

## Чем не «ещё один ingress»

| | nginx / Traefik | Istio / Cilium | **Ferron Gateway** |
|---|---|---|---|
| Data plane | nginx / Go proxy | Envoy / eBPF+Envoy | Ferron 3 (HTTP/3, p2c-ewma, abuse bans) |
| Control ↔ data traces | нет | частично | `control_plane` metadata + OTEL span links |
| On-demand TLS (SaaS domains) | редко | нет | встроено |
| `validate` / `doctor` before reload | нет | нет | да |
| Миграции «как VM→Prometheus» | руками | руками | CRD `FerronMigration` + enable switch |

## Архитектура

```
Gateway API / Ingress / FerronPolicy / FerronObservability / FerronMigration
                              |
                     ferron-gateway-operator (kube-rs)
                              |
              Ferron conf ConfigMaps + span-linked reconcile
                              |
                     Ferron 3 dataplane pods
```

## Crates

- `ferron-gateway-api` — CRDs
- `ferron-gateway-dataplane` — IR → `ferron.conf`
- `ferron-gateway-migrate` — nginx / Traefik / Istio / Cilium converters
- `ferron-gateway-controllers` — reconcilers
- `ferron-gateway-operator` — binary + `ferron-gateway-crdgen`

## Быстрый старт

```bash
cd ~/Desktop/Projects/Rust/ferron-gateway
cargo build -p ferron-gateway-operator
cargo run -p ferron-gateway-operator --bin ferron-gateway-crdgen > deploy/crds/ferron-gateway.crds.yaml
kubectl apply -f deploy/namespace.yaml
kubectl apply -f deploy/crds/ferron-gateway.crds.yaml
kubectl apply -f deploy/rbac/role.yaml
kubectl apply -f deploy/gatewayclass.yaml
kubectl apply -f deploy/operator.yaml
```

Миграция с nginx (observe → translate → dual-write → cutover):

```bash
kubectl apply -f examples/migration-nginx.yaml
kubectl -n default get ferronmigration from-nginx -o yaml
```

## Уникальное из Ferron KB

1. **control_plane span links** — reconcile trace → каждый request span
2. **On-demand ACME** — SaaS custom domains без pre-provision
3. **Abuse bans / fail2ban** через `FerronPolicy.spec.abuse`
4. **Retry budgets + p2c-ewma** по умолчанию
5. **validate + doctor** перед reload dataplane
6. **W3C Trace Context** always-on + JSON access logs с trace id

## Не только Ferron

Control plane на kube-rs делает то, чего нет в одном Ferron binary:

- Gateway API + Ingress dual claim
- Policy attachment (`FerronPolicy`)
- Observability profiles + ServiceMonitor hooks
- Встроенные миграции с dual-write / cutover
- DaemonSet **или** Deployment dataplane mode
