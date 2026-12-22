# Builds a signed installer and publishes it as a GitHub release, which installed copies
# of Kumo then offer as an update. Raise "version" in src-tauri\tauri.conf.json first.
# Needs: $env:TAURI_SIGNING_PRIVATE_KEY (path to the key), its password in
# $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD, and a signed-in `gh`.
$ErrorActionPreference = "Stop"
if (-not $env:TAURI_SIGNING_PRIVATE_KEY) { throw "Set TAURI_SIGNING_PRIVATE_KEY first" }
$version = (Get-Content src-tauri\tauri.conf.json -Raw | ConvertFrom-Json).version
npm.cmd run tauri build -- --config src-tauri/tauri.release.conf.json
if ($LASTEXITCODE -ne 0) { throw "build failed" }
$dir = "src-tauri\target\release\bundle\nsis"
$setup = "Kumo_${version}_x64-setup.exe"
$latest = @{
  version   = $version
  pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  platforms = @{
    "windows-x86_64" = @{
      signature = (Get-Content "$dir\$setup.sig" -Raw).Trim()
      url       = "https://github.com/thuo-huynh/kumo/releases/download/v$version/$setup"
    }
  }
} | ConvertTo-Json -Depth 4
# Without a byte order mark, which the updater cannot read.
[IO.File]::WriteAllText("$PWD\$dir\latest.json", $latest)
gh release create "v$version" "$dir\$setup" "$dir\latest.json" --title "Kumo $version" --generate-notes
if ($LASTEXITCODE -ne 0) { throw "release failed" }
