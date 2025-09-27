#!/bin/bash
set -ue

SSH_TARGET=$(yq e .ssh.target "${CARGO_MANIFEST_DIR:-.}"/remote-runner.toml)

EXE_PATH="${1}"
EXE_NAME=$(basename "${EXE_PATH}")

echo "Running the application on $SSH_TARGET"

rsync --info=progress0 --chmod=+x --mkpath "${EXE_PATH}" "${SSH_TARGET}":/tmp/runner/"${EXE_NAME}"

# shellcheck disable=SC2029
ssh -q "${SSH_TARGET}" "/tmp/runner/${EXE_NAME} --binary /home/debian/blink_green.bin --spi /dev/spidev0.0 --reset-pin 51 --cs-pin 5"
