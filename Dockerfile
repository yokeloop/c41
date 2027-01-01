FROM node:26-alpine AS web
WORKDIR /web
RUN npm install -g pnpm@12.6.0
COPY web/package.json web/pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile
COPY web/ ./
RUN pnpm build

FROM rust:1.91-alpine AS server
RUN apk add --no-cache musl-dev
WORKDIR /server
COPY server/Cargo.toml server/Cargo.lock ./
# the libraries are a layer of their own, built again only when they change
RUN mkdir src && echo 'fn main() {}' > src/main.rs && touch src/lib.rs && cargo build --release --locked && rm -r src
COPY server/src ./src
COPY server/migrations ./migrations
RUN touch src/main.rs src/lib.rs && cargo build --release --locked && cp "$(find target -type f -name c41 -perm -100 | head -1)" /c41

FROM alpine:3.22
RUN apk add --no-cache ca-certificates libraw-tools && adduser -D -u 1000 c41
COPY --from=server /c41 /usr/local/bin/c41
COPY --from=web /web/dist /web
USER c41
ENV WEB_DIR=/web PORT=8080
EXPOSE 8080
CMD ["c41"]
