# Signs what tools\build.ps1 built and publishes it as a GitHub release, which installed
# copies of Kumo then offer as an update. Needs a signed-in `gh` and docs\releases\<version>.md.
# The key is ~\.tauri\kumo.key, whose password it asks for; on GitHub (release.yml) both come
# from the environment.
$ErrorActionPreference = "Stop"
$config = Get-Content src-tauri\tauri.conf.json -Raw | ConvertFrom-Json
$version = $config.version
$out = "src-tauri\target\release\publish"
$setup = "Kumo_${version}_x64-setup.exe"
$zip = "Kumo_${version}_x64-portable.zip"
$notes = "docs\releases\$version.md"
foreach ($file in "$out\$setup", "$out\$zip", "$out\commit.txt") {
  if (-not (Test-Path $file)) { throw "$file is missing: run tools\build.ps1 first" }
}
if (-not (Test-Path $notes)) { throw "$notes is missing" }
$commit = (Get-Content "$out\commit.txt" -Raw).Trim()

$sign = "tauri", "signer", "sign", "--app-version", $version
if ($env:GITHUB_ACTIONS) {
  if (-not $env:TAURI_SIGNING_PRIVATE_KEY -or -not $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD) {
    throw "The signing key or its password is not in the release environment, see docs\RELEASE.md"
  }
  # The signer refuses a key with a line break at its end.
  $env:TAURI_SIGNING_PRIVATE_KEY = $env:TAURI_SIGNING_PRIVATE_KEY.Trim()
} else {
  $sign += "-f", "$env:USERPROFILE\.tauri\kumo.key"
  $secret = Read-Host "Password of the signing key" -AsSecureString
  $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = [Net.NetworkCredential]::new("", $secret).Password
}
try {
  npx.cmd @sign "$out\$setup"
  if ($LASTEXITCODE -ne 0) { throw "Signing failed, nothing was published. Is the password right?" }
} finally {
  $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = $null
}

# Installed copies refuse an update signed with any other key than the one they were built with.
function Get-KeyId($encoded) {
  $text = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($encoded.Trim()))
  [BitConverter]::ToString([Convert]::FromBase64String($text.Split("`n")[1].Trim()), 2, 8)
}
$signature = (Get-Content "$out\$setup.sig" -Raw).Trim()
if ((Get-KeyId $signature) -ne (Get-KeyId $config.plugins.updater.pubkey)) {
  throw "Signed with a different key than the one in tauri.conf.json, nothing was published"
}

$latest = @{
  version   = $version
  pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  platforms = @{
    "windows-x86_64" = @{
      signature = $signature
      url       = "https://github.com/thuo-huynh/kumo/releases/download/v$version/$setup"
    }
  }
} | ConvertTo-Json -Depth 4
# Without a byte order mark, which the updater cannot read.
[IO.File]::WriteAllText("$PWD\$out\latest.json", $latest)
gh release create "v$version" "$out\$setup" "$out\$zip" "$out\latest.json" --target $commit --title "Kumo $version" --notes-file $notes
if ($LASTEXITCODE -ne 0) { throw "release failed" }
