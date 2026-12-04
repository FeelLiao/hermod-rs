#!/usr/bin/env bash
# CI-only Android build entrypoint using Tauri v2 Mobile + HermodPlatformPlugin.
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" == "true" ]] || { echo 'Android builds are allowed only in GitHub Actions' >&2; exit 1; }
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

ndk_version=28.2.13676358
: "${ANDROID_SDK_ROOT:?Android SDK required}"
ndk="$ANDROID_SDK_ROOT/ndk/$ndk_version"
[[ -f "$ndk/source.properties" ]] || { echo "Missing pinned NDK $ndk_version" >&2; exit 1; }
export ANDROID_NDK_HOME="$ndk"
export NDK_HOME="$ndk"

toolbin="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin"
[[ -z "${CARGO_ENCODED_RUSTFLAGS:-}" ]] || { echo 'CARGO_ENCODED_RUSTFLAGS would override required 16KB flags' >&2; exit 1; }
export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-z,common-page-size=16384"

pnpm install --frozen-lockfile
pnpm build
node node_modules/@tauri-apps/cli/tauri.js icon src-tauri/icons/icon.png
node node_modules/@tauri-apps/cli/tauri.js android init --ci --skip-targets-install

# Overlay custom SAF / ForegroundService Kotlin plugin and manifest permissions/service.
android_app="$root/src-tauri/gen/android/app"
mkdir -p "$android_app/src/main/kotlin/org/hermod/transfer" "$android_app/src/main/res/drawable"
cp "$root/packaging/android/kotlin/HermodPlatformPlugin.kt" \
   "$root/packaging/android/kotlin/HermodTransferCoordinator.kt" \
   "$root/packaging/android/kotlin/TransferService.kt" \
   "$android_app/src/main/kotlin/org/hermod/transfer/"
cp "$root/packaging/android/res/ic_transfer.xml" "$android_app/src/main/res/drawable/"

python3 - "$android_app/build.gradle.kts" "$android_app/src/main/AndroidManifest.xml" <<'PY'
import pathlib, re, sys, xml.etree.ElementTree as ET

gradle_path = pathlib.Path(sys.argv[1])
gradle = gradle_path.read_text(encoding="utf-8")
gradle = re.sub(r"minSdk\s*=\s*\d+", "minSdk = 34", gradle)
gradle = re.sub(r"compileSdk\s*=\s*\d+", "compileSdk = 36", gradle)
gradle = re.sub(r"targetSdk\s*=\s*\d+", "targetSdk = 36", gradle)
gradle_path.write_text(gradle, encoding="utf-8")

manifest_path = pathlib.Path(sys.argv[2])
ET.register_namespace("android", "http://schemas.android.com/apk/res/android")
ns = "{http://schemas.android.com/apk/res/android}"
tree = ET.parse(manifest_path)
root = tree.getroot()
existing_perms = {n.get(ns + "name") for n in root.findall("uses-permission")}
for perm in (
    "android.permission.INTERNET",
    "android.permission.WAKE_LOCK",
    "android.permission.POST_NOTIFICATIONS",
    "android.permission.FOREGROUND_SERVICE",
    "android.permission.FOREGROUND_SERVICE_DATA_SYNC",
):
    if perm not in existing_perms:
        el = ET.Element("uses-permission")
        el.set(ns + "name", perm)
        root.insert(0, el)

app = root.find("application")
assert app is not None
app.set(ns + "allowBackup", "false")
has_service = any((s.get(ns + "name") or "").endswith(".TransferService") for s in app.findall("service"))
if not has_service:
    svc = ET.SubElement(app, "service")
    svc.set(ns + "name", ".TransferService")
    svc.set(ns + "exported", "false")
    svc.set(ns + "foregroundServiceType", "dataSync")
    svc.set(ns + "stopWithTask", "false")
tree.write(manifest_path, encoding="utf-8", xml_declaration=True)
PY

node node_modules/@tauri-apps/cli/tauri.js android build --apk --target aarch64,x86_64

mkdir -p dist
apk_in="$(find "$android_app/build/outputs/apk" -name '*.apk' | head -n 1)"
[[ -n "$apk_in" ]] || { echo 'Built APK not found' >&2; exit 1; }

if [[ "${HERMOD_ANDROID_UNSIGNED:-false}" == 'true' ]]; then
  destination=dist/hermod-android-UNSIGNED.apk
  cp "$apk_in" "$destination"
else
  destination=dist/hermod-android-release.apk
  build_tools="$ANDROID_SDK_ROOT/build-tools/36.0.0"
  "$build_tools/zipalign" -f -P 16 4 "$apk_in" "$destination.aligned"
  "$build_tools/apksigner" sign \
    --ks "$ANDROID_KEYSTORE_PATH" \
    --ks-pass "env:ANDROID_KEYSTORE_PASSWORD" \
    --ks-key-alias "$ANDROID_KEY_ALIAS" \
    --key-pass "env:ANDROID_KEY_PASSWORD" \
    --out "$destination" \
    "$destination.aligned"
  rm -f "$destination.aligned"
  "$build_tools/apksigner" verify --verbose --print-certs "$destination" | tee dist/android-signature.txt
  if grep -qi 'Android Debug' dist/android-signature.txt; then echo 'Debug certificate is forbidden' >&2; exit 1; fi
fi

sha256sum "$destination" > "$destination.sha256"
