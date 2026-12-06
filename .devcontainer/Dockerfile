FROM mcr.microsoft.com/devcontainers/rust:1-bookworm

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        build-essential \
        pkg-config \
        libasound2-dev \
        libudev-dev \
        clang \
        cmake \
    && apt-get clean \
    && rm -rf /var/lib/apt/lists/*
