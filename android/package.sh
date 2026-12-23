#!/usr/bin/env bash
set -euo pipefail
source android/env.sh
case ${1:-arm64-v8a} in
    arm64-v8a) abi=arm64-v8a; target=aarch64-linux-android ;;
    x86_64) abi=x86_64; target=x86_64-linux-android ;;
    *) echo "Expected arm64-v8a or x86_64" >&2; exit 2 ;;
esac
mkdir -p .tmp dist
work=$(mktemp -d "$PWD/.tmp/apk.XXXXXX")
trap 'rm -rf "$work"' EXIT
export TMPDIR=$work
cargo build --locked --release --target "$target"
tools=$(latest "$ANDROID_HOME/build-tools")
jar=$(latest "$ANDROID_HOME/platforms")/android.jar
cargo metadata --locked --format-version 1 --filter-platform "$target" > "$work/metadata.json"
mobile=$(jq -er '.packages[] | select(.name=="gpui-pre-mobile") | .manifest_path' "$work/metadata.json")
code=$(jq -er '.packages[] | select(.name=="road-crossing") | .metadata.android["version-code"]' "$work/metadata.json")
updater=$(jq -er '.packages[] | select(.name=="gpui-mobile-updater") | .manifest_path' "$work/metadata.json")
version=$(jq -er '.packages[] | select(.name=="road-crossing") | .version' "$work/metadata.json")
out=$(jq -er .target_directory "$work/metadata.json")
bridge=$(dirname "$mobile")/example/android/gradle/app/src/main/java/dev/gpui/mobile
mkdir -p "$work/lib/$abi" "$work/classes" "$work/gen" "$work/assets"
cp assets/fredoka/OFL.txt "$work/assets/Fredoka-OFL.txt"
"$tools/aapt2" compile --dir android/res -o "$work/resources.zip"
"$tools/aapt2" link -I "$jar" --manifest android/AndroidManifest.xml --version-code "$code" --version-name "$version" \
    -A "$work/assets" --java "$work/gen" -o "$work/app.apk" "$work/resources.zip"
javac -source 11 -target 11 -Xlint:-options -classpath "$jar" -d "$work/classes" \
    android/CrossingActivity.java "$bridge"/{GpuiClipboard,GpuiInputActivity,GpuiPlatformView,GpuiCamera,GpuiVideoPlayer}.java \
    "$(dirname "$updater")"/android/java/io/github/alexgorbatchev/updater/*.java
mapfile -d "" -t classes < <(find "$work/classes" -name "*.class" -print0)
"$tools/d8" --release --min-api 26 --lib "$jar" --output "$work" "${classes[@]}"
"$llvm/llvm-strip" -o "$work/lib/$abi/libroad_crossing.so" "$out/$target/release/libroad_crossing.so"
(cd "$work" && zip -q -r app.apk classes.dex lib)
"$tools/zipalign" -f -P 16 4 "$work/app.apk" "dist/road-crossing-$abi.apk"
key=.state/debug.keystore
mkdir -p .state
if [[ ! -f $key ]]; then
    keytool -genkeypair -keystore "$key" -storepass android -keypass android \
        -alias androiddebugkey -dname "CN=Android Debug" -keyalg RSA -validity 10000
fi
apk="dist/road-crossing-$abi.apk"
"$tools/apksigner" sign --ks "$key" --ks-pass pass:android "$apk"
"$tools/apksigner" verify "$apk"
