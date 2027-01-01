#!/bin/sh
# The `ardia` command of the version Ardia ships, from its sources with our patches, into <out>/bin.
#   savannah/cli/build.sh <Ardia's sources> <cache> <out>
# Built once per version, patches and this script, which BUILD in it names: the browser asks whether to let a program in once for each build of it.
# When it can't be built <out> is left empty, and savannardia uses Ardia's own command.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
pins=$1/apps/browser/official-plugins.json cache=$2 out=$3
rm -rf "$out"

without() { echo "  Ardia's own command is used, so the page flickers when an agent takes a picture of it: $1"; exit 0; }

# What `savannardia scripts` bundles with, the one Ardia packs: its version and sum are in Ardia's own script.
bundler() {
  case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) on=macos-arm64 npm=darwin-arm64 ;;
    Linux-x86_64) on=linux-x64 npm=linux-x64 ;;
    Linux-aarch64 | Linux-arm64) on=linux-arm64 npm=linux-arm64 ;;
    *) without "there is no esbuild for this machine" ;;
  esac
  pinned=$work/src/plugins/cli/scripts/build.sh
  esbuild=$(sed -n 's/^esbuild_version=//p' "$pinned")
  sum=$(awk -v on="  $on)" '$0 == on { here = 1 } here && sub(/^ *esbuild_sha256=/, "") { print; exit }' "$pinned")
  [ -n "$esbuild" ] && [ -n "$sum" ] || without "esbuild's version isn't in Ardia's script"
  curl -fsSL --proto =https --max-time 120 "https://registry.npmjs.org/@esbuild/$npm/-/$npm-$esbuild.tgz" -o "$work/esbuild.tgz" \
    || without "esbuild $esbuild couldn't be fetched"
  [ "$(shasum -a 256 <"$work/esbuild.tgz" | cut -d' ' -f1)" = "$sum" ] || without "esbuild $esbuild isn't the one Ardia packs"
  mkdir "$work/built/libexec"
  tar xzf "$work/esbuild.tgz" -C "$work/built/libexec" --strip-components 2 package/bin/esbuild
  [ "$("$work/built/libexec/esbuild" --version)" = "$esbuild" ] || without "esbuild doesn't run"
}

version=$(awk '/"name": "cli"/ { on = 1 } on && /"version":/ { gsub(/[^0-9.]/, ""); print; exit }' "$pins")
[ -n "$version" ] || without "its version isn't in official-plugins.json"
key=$version-$(cat "$here"/*.patch "$here/build.sh" | shasum -a 256 | cut -c1-12)

if [ ! -x "$cache/$key/bin/savannardia-core" ]; then
  PATH="$PATH:$HOME/.bun/bin"
  command -v bun >/dev/null || without "building it needs bun (https://bun.sh)"
  work=$(mktemp -d "${TMPDIR:-/tmp}/savannah-cli.XXXXXX")
  trap 'rm -rf "$work"' EXIT
  mkdir "$work/src" "$work/built"
  curl -fsSL --max-time 120 "https://codeload.github.com/ardia-browser/plugins/tar.gz/refs/tags/cli-v$version" -o "$work/src.tgz" \
    || without "the sources of $version couldn't be fetched"
  tar xzf "$work/src.tgz" -C "$work/src" --strip-components 1
  for patch in "$here"/*.patch; do
    (cd "$work/src" && patch -p1 -s -f <"$patch" >"$work/log" 2>&1) || without "savannah/cli/${patch##*/} doesn't fit $version"
  done
  # What the skill tells agents to run is our command. Paths and addresses with Ardia's name in them stay.
  find "$work/src/plugins/cli/ts/assets/skill" -name '*.md' -exec perl -pi -e \
    's/(?<![\w.\/:@-])ardia(?=[ `]|:\*|$)/savannardia/g; s/(?<!\/)\bArdia\b(?!\/)/savannardia/g' {} +
  perl -0777 -pi -e 's/^# savannardia\n\n/$&Its help and messages call it `ardia`: run what they suggest as `savannardia`.\n\n/m' \
    "$work/src/plugins/cli/ts/assets/skill/SKILL.md"
  sh "$work/src/plugins/cli/ts/scripts/build.sh" --version "$version" --out "$work/built/bin/ardia" >"$work/log" 2>&1 \
    || { tail -5 "$work/log" >&2; without "$version didn't build (above)"; }
  [ "$("$work/built/bin/ardia" --version)" = "ardia $version" ] || without "what was built doesn't run"
  bundler
  cp "$work/src/LICENSE" "$work/built/LICENSE"
  echo "$key" >"$work/built/BUILD"
  mkdir -p "$cache"
  rm -rf "${cache:?}/$key"
  mv "$work/built" "$cache/$key"
fi
mkdir -p "$(dirname "$out")"
# What a copy that stopped halfway left goes first, or the next would end up inside it.
cp -cR "$cache/$key" "$out" 2>/dev/null || { rm -rf "${out:?}"; cp -R "$cache/$key" "$out"; }
