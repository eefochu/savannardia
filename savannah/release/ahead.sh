#!/usr/bin/env bash
# On GitHub's machines, before anything else: starts fetching what takes long, and leaves it running beside the rest.
#   ahead.sh PLATFORM   Rust as rust-toolchain.toml names it, unless this is a release what cargo made of main, and on
#                       Linux Ubuntu's packages
# The workflow gets this file by itself, before the checkout. Each part leaves NAME.log and, at its end, its exit code in
# NAME.done, in $RUNNER_TEMP/ahead. warm.sh waits for the second and puts it in its place.
set -euo pipefail
at="${RUNNER_TEMP:?}/ahead" name="warm-2-$1.tar.zst" repo="repos/${GITHUB_REPOSITORY:?}"
[[ $RUNNER_OS != Windows ]] || at=$(cygpath -u "$at")
tar=tar
[[ $RUNNER_OS != macOS ]] || tar=gtar
rm -rf "$at"
mkdir -p "$at/rust-toolchain"

raw() { gh api -H 'Accept: application/vnd.github.raw' "$repo/contents/$1?ref=$GITHUB_SHA"; }
version_of() { gh api "$repo/contents/$1?ref=$2" --jq .sha; }

rust() {
  cd "$at/rust-toolchain"
  raw rust-toolchain.toml >rust-toolchain.toml
  rustc --version
}

fetch() { curl -fsSL --retry 2 -H "Authorization: Bearer $GH_TOKEN" "$GITHUB_API_URL/$repo/actions/artifacts/$1/zip"; }

# The same in eight parts side by side, of SIZE bytes in all: GitHub's store is slow for each, not for all of them.
in_parts() {
  local id=$1 size=$2 part each url pids=()
  # Windows is slower at eight: two minutes, where one took half of one.
  if [[ $RUNNER_OS == Windows ]]; then fetch "$id"; return; fi
  url=$(curl -fsS --retry 2 -o /dev/null -w '%{redirect_url}' -H "Authorization: Bearer $GH_TOKEN" "$GITHUB_API_URL/$repo/actions/artifacts/$id/zip")
  [[ -n "$url" ]]
  part=$((size / 8 + 1))
  rm -f "$at"/part-*
  for each in {0..7}; do
    curl -fsS --retry 3 -r "$((each * part))-$((each * part + part - 1))" -o "$at/part-$each" "$url" & pids+=($!)
  done
  for each in {0..7}; do
    wait "${pids[$each]}" || return 1
    cat "$at/part-$each"
    rm "$at/part-$each"
  done
}

# Ubuntu's mirror took 8 minutes once. So what it gave is kept for the runs on the same image, which ask it for nothing.
apt() {
  local kept id needed=(build-essential libxcb1-dev libx11-dev libx11-xcb-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev
    libfontconfig-dev libfreetype-dev libasound2-dev libssl-dev lld mold zstd xvfb xauth dbus-x11 libgtk-3-0t64 libnss3 libgbm1 libxss1
    mesa-vulkan-drivers xfwm4 x11-utils xdotool xclip imagemagick xdg-utils desktop-file-utils fonts-noto-color-emoji)
  # Not installed here: our .deb has to ask for them.
  local later=(libsecret-1-0 pkexec libegl1)
  kept="kept-apt-${ImageVersion:?}-$(echo "${needed[*]} ${later[*]}" | sha256sum | cut -c1-12).tar"
  if [[ -z "${SIGN:-}" ]]; then
    id=$(gh api "$repo/actions/artifacts?name=$kept&per_page=100" --jq '
      [.artifacts[] | select(.expired | not) | select(.workflow_run.head_repository_id == .workflow_run.repository_id)][0].id // empty') || id=
    if [[ -n "$id" ]] && fetch "$id" | sudo tar -xf - -C / && sudo apt-get install -y --no-download "${needed[@]}"; then return; fi
  fi
  sudo apt-get -o Acquire::Retries=3 update
  sudo apt-get -o Acquire::Retries=3 install -y "${needed[@]}"
  sudo apt-get -o Acquire::Retries=3 install -y --download-only "${later[@]}"
  sudo tar -cf "$at/$kept" -C / --exclude=partial --exclude=lock var/cache/apt/archives var/lib/apt/lists
}

warm() {
  local id sha size file _
  # The newest that main made, or a seed of this branch. A fork's pull request can leave things here under any name.
  read -r id sha size < <(gh api "$repo/actions/artifacts?name=$name&per_page=100" --jq '
    [.artifacts[] | select(.expired | not) | .workflow_run as $run
      | select($run.head_repository_id == $run.repository_id)
      | select($run.head_branch == "main" or $run.head_branch == env.GITHUB_REF_NAME)]
    | sort_by(.created_at) | last // empty | "\(.id) \(.workflow_run.head_sha) \(.size_in_bytes)"' | tr -d '\r') || { echo "main has made nothing yet"; return 1; }
  # What is kept for others starts from nothing when Ardia moves, so what is no longer used doesn't pile up.
  if [[ -n "${KEEP_WARM:-}" ]]; then
    for file in Cargo.lock rust-toolchain.toml version.env; do
      [[ "$(version_of $file "$sha")" == "$(version_of $file "$GITHUB_SHA")" ]] || { echo "$file is another one now"; return 1; }
    done
  fi
  for _ in 1 2; do
    rm -rf "$at/files"
    mkdir "$at/files"
    if in_parts "$id" "$size" | zstd -dc | $tar -xf - -C "$at/files"; then
      echo "from the run of $sha"
      return
    fi
  done
  rm -rf "$at/files"
  return 1
}

beside() {
  # Not in an `if` or before `||`, where bash forgets `set -e`.
  (
    trap '' HUP
    set +e
    (set -euo pipefail; "$1")
    echo $? >"$at/$1.part"
    mv "$at/$1.part" "$at/$1.done"
  ) >"$at/$1.log" 2>&1 </dev/null &
}
beside rust
if [[ $RUNNER_OS == Linux ]]; then beside apt; fi
if [[ -z "${SIGN:-}" ]]; then beside warm; fi
