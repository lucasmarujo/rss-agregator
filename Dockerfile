FROM node:24-slim AS scripts
WORKDIR /app/web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web/tsconfig.json ./
COPY web/ts ts
RUN npm run build

FROM rust:1.97-slim-trixie AS build
RUN apt-get update && apt-get install -y --no-install-recommends cmake g++ make && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY Cargo.toml Cargo.lock build.rs ./
COPY src src
COPY web/Cargo.toml web/Cargo.lock web/
COPY web/src web/src
COPY web/templates web/templates
RUN cd web && cargo build --release --locked

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=build /app/web/target/release/rss-agregator-web ./
COPY web/static static
COPY --from=scripts /app/web/static/js static/js
ENV WEB_HOST=0.0.0.0 WEB_PORT=8080 WEB_STATIC_DIR=/app/static RSS_DATA_DIR=/data
EXPOSE 8080
CMD ["./rss-agregator-web"]
