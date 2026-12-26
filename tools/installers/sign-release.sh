#!/usr/bin/env bash
# sign-release.sh <folder> <version> [--try]: signs the rpm packages, the updates of the app and the list of checksums of
# a release. Whatever has no secret stays unsigned, with a warning. `--try` signs a copy with keys that are thrown away
# and checks that, so that a pull request shows that it works; the folder then only gets its checksums.
# Verifies: NFR-SEC-04, NFR-SEC-05
set -euo pipefail

folder="$1"
version="$2"
is_try="${3:-}"
export GNUPGHOME
GNUPGHOME="$(mktemp -d)"
passphrase="$(mktemp)"
copy=
cleanup() {
	gpgconf --kill gpg-agent || true
	rm -rf "$GNUPGHOME" "$passphrase" ${copy:+"$copy"}
}
trap cleanup EXIT
unlocked=(--batch --yes --pinentry-mode loopback --passphrase-file "$passphrase")

checksums() {
	(cd "$1" && rm -f SHA256SUMS && sha256sum -- * > "$GNUPGHOME/sums" && mv "$GNUPGHOME/sums" SHA256SUMS)
}

# With the only key that is in GNUPGHOME.
sign_with_gpg() {
	local folder="$1" key database
	key="$(gpg --list-secret-keys --with-colons | awk -F: '$1 == "fpr" { print $10; exit }')"
	rpmsign --addsign --define "_gpg_name $key" \
		--define "_gpg_sign_cmd_extra_args --batch --pinentry-mode loopback --passphrase-file $passphrase" \
		"$folder"/*.rpm
	gpg --armor --export "$key" > "$folder/signing-key.asc"
	database="$GNUPGHOME/rpm"
	rpm --dbpath "$database" --import "$folder/signing-key.asc"
	for package in "$folder"/*.rpm; do
		rpm --dbpath "$database" --checksig "$package" | tee /dev/stderr | grep -q 'digests signatures OK'
	done
}

sign_all() {
	local folder="$1" has_gpg="$2"
	# The packages change when they are signed, so everything that is made from them comes after that.
	if [ -n "$has_gpg" ]; then sign_with_gpg "$folder"; fi
	target/debug/sign-updates ${is_try:+"$is_try"} "$folder" "$version"
	checksums "$folder"
	if [ -n "$has_gpg" ]; then
		gpg "${unlocked[@]}" --armor --detach-sign "$folder/SHA256SUMS"
		gpg --verify "$folder/SHA256SUMS.asc" "$folder/SHA256SUMS"
	fi
}

if [ "$is_try" = --try ]; then
	copy="$(mktemp -d)"
	cp -- "$folder"/* "$copy/"
	gpg "${unlocked[@]}" --quick-generate-key 'Only a try' rsa3072 sign 1d
	sign_all "$copy" yes
	checksums "$folder"
elif [ -n "${GPG_PRIVATE_KEY:-}" ]; then
	printf '%s' "${GPG_PASSPHRASE:-}" > "$passphrase"
	gpg "${unlocked[@]}" --import <<< "$GPG_PRIVATE_KEY"
	sign_all "$folder" yes
else
	echo '::warning::no GPG key: the rpm packages and SHA256SUMS are not signed'
	sign_all "$folder" ''
fi
cat "$folder/SHA256SUMS"
