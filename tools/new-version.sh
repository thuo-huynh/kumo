#!/usr/bin/env bash
# Says whether the version in tauri.conf.json still has to be released: `new=true` when it is
# higher than every released one, `new=false` when it is the last one. Used by release.yml.
set -euo pipefail
version=$(jq -er .version src-tauri/tauri.conf.json)
if ! [[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "::error::$version is not a version like 1.2.3"
  exit 1
fi
tags=$(git ls-remote --tags --refs origin)
last=$(sed -nE 's#.*refs/tags/v([0-9]+\.[0-9]+\.[0-9]+)$#\1#p' <<<"$tags" | sort -V | tail -n 1)
echo "Version $version, last released ${last:-none}"

if [[ $version == "$last" ]]; then
  new=false
elif [[ $(printf '%s\n' "$version" "$last" | sort -V | tail -n 1) == "$version" ]]; then
  new=true
  if [[ ! -s docs/releases/$version.md ]]; then
    echo "::error::docs/releases/$version.md is missing: write the release notes first"
    exit 1
  fi
else
  echo "::error::$version is lower than $last, which is already released"
  exit 1
fi
echo "new=$new" >>"${GITHUB_OUTPUT:-/dev/stdout}"
