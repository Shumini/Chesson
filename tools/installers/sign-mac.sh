#!/usr/bin/env bash
# sign-mac.sh <folder> <signed>: signs the Mac app of the folder, its disk image and the archive that updates use, and
# puts them into another folder. CI builds them without any secret, and this is the only step that has the certificate.
#
# The variables are those of Tauri (docs/specs/release-drafts.md). Without a certificate the app gets a signature without
# a name, and without a key for Apple's check it isn't sent there.
# Verifies: NFR-SEC-04
set -euo pipefail

from="$1"
to="$2"
work="$(mktemp -d)"
identity="${APPLE_SIGNING_IDENTITY:--}"
mkdir -p "$to"

cleanup() {
	hdiutil detach "$work/image" -quiet 2> /dev/null || true
	if [ -f "$work/release.keychain" ]; then security delete-keychain "$work/release.keychain"; fi
	rm -rf "$work"
}
trap cleanup EXIT

if [ -n "${APPLE_CERTIFICATE:-}" ]; then
	password="$(uuidgen)"
	security create-keychain -p "$password" "$work/release.keychain"
	security set-keychain-settings "$work/release.keychain"
	security unlock-keychain -p "$password" "$work/release.keychain"
	base64 --decode <<< "$APPLE_CERTIFICATE" > "$work/certificate.p12"
	security import "$work/certificate.p12" -k "$work/release.keychain" -P "${APPLE_CERTIFICATE_PASSWORD:-}" \
		-T /usr/bin/codesign
	rm "$work/certificate.p12"
	# Lets codesign use the key without a window that asks for the password.
	security set-key-partition-list -S apple-tool:,apple: -s -k "$password" "$work/release.keychain" > /dev/null
	security list-keychains -d user -s "$work/release.keychain" login.keychain
elif [ "$identity" != - ]; then
	echo "::error::APPLE_SIGNING_IDENTITY is set, but APPLE_CERTIFICATE isn't"
	exit 1
else
	echo "::warning::no certificate: macOS will warn before it opens this app"
fi

sign() {
	local time=(--timestamp)
	if [ "$identity" = - ]; then time=(--timestamp=none); fi
	codesign --force --sign "$identity" "${time[@]}" "$@"
}

# Has Apple look at a file, and keeps the answer in it, so that a Mac that is offline trusts it too.
notarize() {
	local file="$1" sent="$1"
	if [ -z "${APPLE_API_KEY_FILE:-}" ] || [ "$identity" = - ]; then
		echo "::warning::$(basename "$file") isn't notarised"
		return
	fi
	if [ -d "$file" ]; then
		sent="$work/notarise.zip"
		ditto -c -k --keepParent "$file" "$sent"
	fi
	printf '%s' "$APPLE_API_KEY_FILE" > "$work/key.p8"
	xcrun notarytool submit "$sent" --wait --timeout 1h \
		--key "$work/key.p8" --key-id "$APPLE_API_KEY" --issuer "$APPLE_API_ISSUER" | tee "$work/answer"
	rm "$work/key.p8"
	grep -q 'status: Accepted' "$work/answer"
	xcrun stapler staple "$file"
}

archive=$(echo "$from"/*.app.tar.gz)
disk=$(echo "$from"/*.dmg)

mkdir "$work/app"
tar -xzf "$archive" -C "$work/app"
app=$(echo "$work"/app/*.app)
name="$(basename "$app")"
# From the inside out: the signature of the app covers those of the programs in it.
for program in "$app"/Contents/MacOS/*; do sign --options runtime "$program"; done
sign --options runtime "$app"
notarize "$app"
codesign --verify --deep --strict --verbose=2 "$app"
COPYFILE_DISABLE=1 tar -czf "$to/$(basename "$archive")" -C "$work/app" "$name"

# The disk image keeps its picture and its layout, and gets the signed app.
hdiutil convert "$disk" -format UDRW -o "$work/writable.dmg" -quiet
hdiutil resize -size "$(($(stat -f %z "$work/writable.dmg") / 1048576 + 64))m" "$work/writable.dmg"
hdiutil attach "$work/writable.dmg" -nobrowse -noautoopen -mountpoint "$work/image" -quiet
rm -rf "${work:?}/image/$name"
ditto "$app" "$work/image/$name"
hdiutil detach "$work/image" -quiet
signed="$to/$(basename "$disk")"
hdiutil convert "$work/writable.dmg" -format UDZO -imagekey zlib-level=9 -o "$signed" -quiet
sign "$signed"
notarize "$signed"
hdiutil verify "$signed" -quiet

if [ "$identity" != - ]; then
	spctl --assess --type execute --verbose=2 "$app"
	spctl --assess --type open --context context:primary-signature --verbose=2 "$signed"
fi
ls -l "$to"
