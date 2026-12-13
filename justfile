# ferron-gateway task runner (local + CI)

# cargo-* / CLIs from `mise install` are not on PATH unless mise is activated
export PATH := `bash -c 'if command -v mise >/dev/null; then mise bin-paths | paste -sd: -; fi'` + ":" + env_var("PATH")

fmt:
    cargo fmt --all -- --check

fmt-fix:
    cargo fmt --all

lint:
    cargo clippy --workspace --all-targets -- -D warnings

test:
    cargo nextest run --workspace

cov:
    cargo llvm-cov -p ferron-gateway-api -p ferron-gateway-dataplane -p ferron-gateway-migrate --fail-under-lines 70 --lcov --output-path target/lcov.info

deny:
    cargo deny check

audit:
    cargo audit

hadolint:
    hadolint Dockerfile

secrets:
    gitleaks detect --source . --verbose --redact

trivy-fs:
    trivy fs --severity HIGH,CRITICAL --exit-code 1 --scanners vuln,secret,misconfig .

image:
    docker buildx build --load -t ferron-gateway:0.1.0 .

trivy-image: image
    trivy image --severity HIGH,CRITICAL --exit-code 1 ferron-gateway:0.1.0

bench:
    cargo build -p ferron-gateway-operator --release --bin ferron-gateway-crdgen
    hyperfine --warmup 3 --runs 20 --shell=none -- target/release/ferron-gateway-crdgen

actionlint:
    actionlint

ci: fmt lint test cov hadolint secrets trivy-fs actionlint

check:
    cargo fmt --all
    cargo clippy --workspace --all-targets -- -D warnings
    cargo nextest run --workspace

crdgen:
    cargo run -p ferron-gateway-operator --bin ferron-gateway-crdgen > deploy/crds/ferron-gateway.crds.yaml
