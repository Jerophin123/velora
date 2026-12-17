#!/usr/bin/env bash
# Builds a signed apt repository from DEB files. Needs apt-utils, and the signing key in the keyring.
# Usage: build-apt-repository.sh <folder with .deb files> <output folder>
set -euo pipefail
debs=$(realpath "$1")
page=$(realpath "$(dirname "$0")/../packaging/apt")
mkdir -p "$2"
cd "$2"

mkdir -p pool/main/v/velora
cp "$debs"/*.deb pool/main/v/velora/
for arch in amd64 arm64; do
  dir=dists/velora/main/binary-$arch
  mkdir -p "$dir"
  apt-ftparchive --arch "$arch" packages pool > "$dir/Packages"
  test -s "$dir/Packages"
  gzip -9nk "$dir/Packages"
done
apt-ftparchive \
  -o APT::FTPArchive::Release::Origin=VELORA \
  -o APT::FTPArchive::Release::Label=VELORA \
  -o APT::FTPArchive::Release::Suite=velora \
  -o APT::FTPArchive::Release::Codename=velora \
  -o APT::FTPArchive::Release::Architectures="amd64 arm64" \
  -o APT::FTPArchive::Release::Components=main \
  -o APT::FTPArchive::Release::Acquire-By-Hash=yes \
  release dists/velora > Release
mv Release dists/velora/Release
grep -q '^Acquire-By-Hash: yes' dists/velora/Release
# Found by their checksum, so an update of the server cannot mix old and new lists.
for arch in amd64 arm64; do
  dir=dists/velora/main/binary-$arch
  mkdir -p "$dir/by-hash/SHA256"
  for file in "$dir"/Packages "$dir"/Packages.gz; do
    cp "$file" "$dir/by-hash/SHA256/$(sha256sum "$file" | cut -d' ' -f1)"
  done
done

gpg --batch --yes --clearsign -o dists/velora/InRelease dists/velora/Release
gpg --batch --yes --armor --detach-sign -o dists/velora/Release.gpg dists/velora/Release
cp "$page"/velora.asc "$page"/velora.sources "$page"/index.html .
# The key that people install must be the one that signed.
gpg --dearmor < velora.asc > ../velora-check.gpg
gpgv --keyring "$(realpath ../velora-check.gpg)" dists/velora/InRelease > /dev/null
rm ../velora-check.gpg
