FROM node:24-bookworm-slim AS node
FROM rust:1.99-bookworm AS build
COPY --from=node /usr/local/ /usr/local/
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY . .
ARG APP_URL
RUN --mount=type=cache,target=/app/target \
    --mount=type=cache,target=/usr/local/cargo/registry \
    APP_URL="${APP_URL:?Set APP_URL to the public origin}" npm run export && rm _site/.russet-manifest.json

FROM caddy:2-alpine
COPY Caddyfile /etc/caddy/Caddyfile
COPY --from=build /app/_site /srv
EXPOSE 8080
