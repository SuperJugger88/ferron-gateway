# syntax=docker/dockerfile:1
FROM rust:1.100-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release -p ferron-gateway-operator

FROM gcr.io/distroless/cc-debian12
COPY --from=build /src/target/release/ferron-gateway-operator /ferron-gateway-operator
USER 65532:65532
ENTRYPOINT ["/ferron-gateway-operator"]
