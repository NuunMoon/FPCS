#!/bin/bash
set -ue

# Allow caller to override SSH target via env
if [ -n "${SSH_TARGET:-}" ]; then
	: # use provided SSH_TARGET
elif [ -n "${CARGO_MANIFEST_DIR:-}" ] && [ -f "${CARGO_MANIFEST_DIR}/remote-runner.toml" ]; then
	SSH_TARGET=$(yq e .ssh.target "${CARGO_MANIFEST_DIR}/remote-runner.toml")
elif [ -f "./remote-runner.toml" ]; then
	SSH_TARGET=$(yq e .ssh.target ./remote-runner.toml)
else
	# Try to locate repository root via git and use its remote-runner.toml if present
	if git_root=$(git rev-parse --show-toplevel 2>/dev/null); then
		if [ -f "${git_root}/remote-runner.toml" ]; then
			SSH_TARGET=$(yq e .ssh.target "${git_root}/remote-runner.toml")
		fi
	fi
fi

EXE_PATH="${1}"
shift || true
# If the caller passed extra args (cargo run -- <args>), forward them to the remote binary.
# Otherwise fall back to the existing default args used for programming.
REMOTE_ARGS=""
if [ "$#" -gt 0 ]; then
	REMOTE_ARGS="$*"
fi

EXE_NAME=$(basename "${EXE_PATH}")
echo "Running the application on $SSH_TARGET"
echo "exe path: $EXE_PATH"
rsync --info=progress0 --chmod=+x --mkpath "${EXE_PATH}" "${SSH_TARGET}":/tmp/runner/"${EXE_NAME}"



# shellcheck disable=SC2029
ssh -q "${SSH_TARGET}" "/tmp/runner/${EXE_NAME} ${REMOTE_ARGS}"
