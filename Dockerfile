FROM rust:1.94-alpine AS builder
LABEL authors="azyrite"

WORKDIR /app

COPY . .
RUN cargo build --release

FROM alpine:3
WORKDIR /usr/local/bin
COPY --from=builder /app/target/release/shelfstack .

CMD ["./shelfstack"]