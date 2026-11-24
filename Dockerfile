# syntax=docker/dockerfile:1.7

FROM rust:1.100-bookworm AS build
WORKDIR /src

# Cache deps
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN cargo build --release -p ferron-gateway-operator     && strip target/release/ferron-gateway-operator

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /src/target/release/ferron-gateway-operator /ferron-gateway-operator
USER nonroot:nonroot
ENTRYPOINT ["/ferron-gateway-operator"]
