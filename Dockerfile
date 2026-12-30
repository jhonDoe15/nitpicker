# Runs the nitpicker gate in any CI without a language toolchain on the host. One image per preset,
# chosen with --target; build from the repository root:
#   docker build --target typescript -t nitpicker:typescript .   TypeScript and JavaScript (the default)
#   docker build --target jvm -t nitpicker:jvm .                 Java and Kotlin, Gradle and Maven
#   docker build --target python -t nitpicker:python .           Python with uv and Poetry
#   docker build --target all -t nitpicker:all .                 every toolchain
# Run against a checkout:  docker run --rm -v "$PWD":/work nitpicker:typescript
# Every base image is pinned to an exact version; bump the versions here together.

# The engine binary: the TypeScript lint pass, the typed fact checks, the structure analyzer, the near-duplicate
# search and the Java engine steps run on it, and report an engine notice instead of running without it. The Rust
# version is the one engine/rust-toolchain.toml names, on the Debian release of the Node image. Link-time optimisation
# is off, as in the CI builds, so an image build stays within the workflow's time limit. The engine embeds the table of
# library behaviours from shared/.
FROM rust:1.100.0-bookworm AS engine
COPY engine/ /src/engine/
COPY shared/library-behaviours/ /src/shared/library-behaviours/
COPY shared/exceptions/engine/ /src/shared/exceptions/engine/
COPY shared/limits/ /src/shared/limits/
COPY shared/unused-api/ /src/shared/unused-api/
RUN cd /src/engine \
    && CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 cargo build --release --locked \
    && cp target/release/nitpicker-engine /nitpicker-engine \
    && rm -rf target /usr/local/cargo/registry

FROM node:24.22.1-bookworm-slim AS base

# The repository the image is built from; the container workflow passes its own.
ARG SOURCE_URL=https://github.com/jhonDoe15/nitpicker
LABEL org.opencontainers.image.title="nitpicker" \
      org.opencontainers.image.description="The nitpicker quality gate with a preset's toolchain" \
      org.opencontainers.image.source="${SOURCE_URL}" \
      org.opencontainers.image.licenses="MIT"

# The gate diffs against the merge base, so git is required; mutation testing (Stryker, PIT) looks up
# its child processes with ps.
RUN apt-get update \
    && apt-get install -y --no-install-recommends git ca-certificates procps \
    && rm -rf /var/lib/apt/lists/*

# The base dependency install runs the package manager the project uses: Corepack serves pnpm and
# Yarn, Bun comes from npm. The Corepack cache is writable for any user (docker run --user), and so
# is the home directory that holds the package managers' caches. The build steps leave nothing
# behind there, since files owned by root would block another user.
ENV COREPACK_HOME=/opt/corepack \
    HOME=/home/nitpicker
RUN corepack enable \
    && mkdir -m 1777 /opt/corepack /home/nitpicker \
    && npm install --global bun@1.4.2 \
    && rm -rf /home/nitpicker/.npm

# Install the package from the repo source with its locked dependencies.
COPY package.json package-lock.json .npmrc LICENSE README.md /opt/nitpicker/
COPY core/ /opt/nitpicker/core/
COPY shared/ /opt/nitpicker/shared/
COPY languages/ /opt/nitpicker/languages/
# The rule reference data is build output: it is built here from the catalogs, the guides and the
# generator, which the image then drops.
COPY docs/ /opt/nitpicker/docs/
COPY spec/ /opt/nitpicker/spec/
COPY scripts/reference/ /opt/nitpicker/scripts/reference/
COPY scripts/typescript/emit.mjs /opt/nitpicker/scripts/typescript/emit.mjs
COPY scripts/typescript/ship-compilers.mjs /opt/nitpicker/scripts/typescript/ship-compilers.mjs
COPY --from=engine /nitpicker-engine /opt/nitpicker/engine/target/release/nitpicker-engine
RUN cd /opt/nitpicker \
    && npm ci --no-audit --no-fund \
    && node scripts/typescript/ship-compilers.mjs \
    && node scripts/typescript/emit.mjs \
    && npm prune --omit=dev --no-audit --no-fund \
    && chmod +x core/cli.mjs \
    && find core shared languages -name '*.mts' -delete \
    && node scripts/reference/gen-rules.mjs --data \
    && rm -rf docs spec scripts /home/nitpicker/.npm \
    && ln -s /opt/nitpicker/core/cli.mjs /usr/local/bin/nitpicker

# The mounted checkout is owned by the host user, not by this container's user.
RUN git config --system --add safe.directory /work

WORKDIR /work
ENTRYPOINT ["nitpicker"]
CMD ["--help"]

# The JVM toolchain: Temurin JDK 21 (the Java the Java and Kotlin presets need), plus Maven and
# Gradle for projects without a wrapper. A project's own mvnw and gradlew win when it has them.
# The JVM takes user.home from the passwd entry (/root for root, $HOME only for a uid without one),
# so the Gradle and Maven caches are pointed at $HOME explicitly, where a volume can keep them.
# The images are pinned by digest, so a tag that is pushed again cannot change the JDK.
FROM eclipse-temurin:21.0.12_8-jdk-noble@sha256:4d271cd5e0624598cf563342f47281b09cb364bc13acbbd7251f49f83470018d AS jdk
FROM maven:3.9.16-eclipse-temurin-21-noble@sha256:99e61abcff91a9b1333463bd8451fb18495d6eba9250ac66a338b518f8278320 AS maven
FROM gradle:8.14.3-jdk21-noble@sha256:21bd311ed01360c189b8870c6b6e988199ff10f72d445d02fb39d3cff9da91d7 AS gradle

FROM scratch AS jvm-files
COPY --from=jdk /opt/java/openjdk /opt/java/openjdk
COPY --from=maven /usr/share/maven /opt/maven
COPY --from=gradle /opt/gradle /opt/gradle

FROM base AS jvm
COPY --from=jvm-files /opt/ /opt/
ENV JAVA_HOME=/opt/java/openjdk \
    PATH=/opt/java/openjdk/bin:/opt/maven/bin:/opt/gradle/bin:${PATH} \
    GRADLE_USER_HOME=/home/nitpicker/.gradle \
    MAVEN_OPTS=-Duser.home=/home/nitpicker

# The Python toolchain: uv, CPython 3.13 managed by uv and Poetry. Other Python versions download on
# demand into /opt/python, which any user can write, but last only as long as the container unless
# /opt/python is a volume (docs/usage.md). The project's own tools (ruff, mypy, pytest, coverage)
# come from the environment that `uv sync` or `poetry install` creates in the mounted checkout;
# Poetry keeps it in the project's .venv, so it outlives the container.
FROM base AS python
ENV UV_PYTHON_INSTALL_DIR=/opt/python \
    UV_TOOL_DIR=/opt/uv-tools \
    UV_TOOL_BIN_DIR=/usr/local/bin \
    UV_LINK_MODE=copy \
    POETRY_VIRTUALENVS_IN_PROJECT=true
COPY --from=ghcr.io/astral-sh/uv:0.11.32 /uv /uvx /usr/local/bin/
RUN mkdir -m 1777 /opt/python \
    && uv python install 3.13.12 \
    && ln -s "$(uv python find 3.13)" /usr/local/bin/python3 \
    && ln -s python3 /usr/local/bin/python \
    && uv tool install poetry==2.4.3 \
    && chmod -R a+rwX /opt/python \
    && rm -rf /home/nitpicker/.cache /home/nitpicker/.local

FROM python AS all
COPY --from=jvm-files /opt/ /opt/
ENV JAVA_HOME=/opt/java/openjdk \
    PATH=/opt/java/openjdk/bin:/opt/maven/bin:/opt/gradle/bin:${PATH} \
    GRADLE_USER_HOME=/home/nitpicker/.gradle \
    MAVEN_OPTS=-Duser.home=/home/nitpicker

# The last stage is the default target: TypeScript and JavaScript, as before.
FROM base AS typescript
