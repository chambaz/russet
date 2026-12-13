FROM rust:1.99-bookworm AS build
WORKDIR /app
COPY . .
ARG APP_URL
ENV CARGO_PROFILE_DEV_DEBUG=0
RUN --mount=type=cache,target=/app/target \
    --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    APP_URL="${APP_URL:?Set APP_URL to the public origin}" cargo run --locked -- russet:build && rm _site/.russet-manifest.json

FROM caddy:2-alpine
COPY Caddyfile /etc/caddy/Caddyfile
COPY --from=build /app/_site /srv
EXPOSE 8080
