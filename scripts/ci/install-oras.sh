#!/usr/bin/env bash
set -euo pipefail

# The archive's digest is pinned with the version: change both together.
ORAS_VERSION="1.5.0"
ORAS_SHA256="a3f9600ede822fa0eacc1160cb27243c1253f62cf2ddada7bebe203c551e6bb6"
INSTALL_DIR="${INSTALL_DIR:-/usr/local/bin}"

ARCHIVE="oras_${ORAS_VERSION}_linux_amd64.tar.gz"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

curl --fail --silent --show-error --location --proto "=https" --proto-redir "=https" \
  "https://github.com/oras-project/oras/releases/download/v${ORAS_VERSION}/${ARCHIVE}" \
  -o "${TMP_DIR}/${ARCHIVE}"
echo "${ORAS_SHA256}  ${TMP_DIR}/${ARCHIVE}" | sha256sum -c -

tar -xzf "${TMP_DIR}/${ARCHIVE}" -C "${TMP_DIR}" oras
install -m 0755 "${TMP_DIR}/oras" "${INSTALL_DIR}/oras"
