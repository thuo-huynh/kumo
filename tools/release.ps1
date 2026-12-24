# Signs what tools\build.ps1 built and publishes it as a GitHub release, which installed
# copies of Kumo then offer as an update. Asks for the password of the signing key.
# Needs the key in ~\.tauri\kumo.key, a signed-in `gh`, and docs\releases\<version>.md.
$ErrorActionPreference = "Stop"
$version = (Get-Content src-tauri\tauri.conf.json -Raw | ConvertFrom-Json).version
$out = "src-tauri\target\release\publish"
$setup = "Kumo_${version}_x64-setup.exe"
$zip = "Kumo_${version}_x64-portable.zip"
$notes = "docs\releases\$version.md"
foreach ($file in "$out\$setup", "$out\$zip", "$out\commit.txt") {
  if (-not (Test-Path $file)) { throw "$file is missing: run tools\build.ps1 first" }
}
if (-not (Test-Path $notes)) { throw "$notes is missing" }
$commit = (Get-Content "$out\commit.txt" -Raw).Trim()

$secret = Read-Host "Password of the signing key" -AsSecureString
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = [Net.NetworkCredential]::new("", $secret).Password
try {
  npx.cmd tauri signer sign -f "$env:USERPROFILE\.tauri\kumo.key" --app-version $version "$out\$setup"
  if ($LASTEXITCODE -ne 0) { throw "Signing failed, nothing was published. Is the password right?" }
} finally {
  $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = $null
}

$latest = @{
  version   = $version
  pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  platforms = @{
    "windows-x86_64" = @{
      signature = (Get-Content "$out\$setup.sig" -Raw).Trim()
      url       = "https://github.com/thuo-huynh/kumo/releases/download/v$version/$setup"
    }
  }
} | ConvertTo-Json -Depth 4
# Without a byte order mark, which the updater cannot read.
[IO.File]::WriteAllText("$PWD\$out\latest.json", $latest)
gh release create "v$version" "$out\$setup" "$out\$zip" "$out\latest.json" --target $commit --title "Kumo $version" --notes-file $notes
if ($LASTEXITCODE -ne 0) { throw "release failed" }
