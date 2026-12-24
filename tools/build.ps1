# Builds the installer and the portable zip into src-tauri\target\release\publish, unsigned.
# Run from the repository root on Windows; then tools\release.ps1 signs and publishes them.
$ErrorActionPreference = "Stop"
$release = "src-tauri\target\release"
$out = "$release\publish"
$version = (Get-Content src-tauri\tauri.conf.json -Raw | ConvertFrom-Json).version
if (git status --porcelain) { throw "Commit or put away your changes first: the release is tagged at the commit it was built from" }

if (-not (Get-Command cmake -ErrorAction SilentlyContinue)) {
  # The one that comes with the Visual Studio Build Tools is not on the PATH.
  $cmake = Get-ChildItem "$env:ProgramFiles\Microsoft Visual Studio", "${env:ProgramFiles(x86)}\Microsoft Visual Studio" -Directory -ErrorAction SilentlyContinue |
    Get-ChildItem -Directory |
    ForEach-Object { "$($_.FullName)\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin" } |
    Where-Object { Test-Path "$_\cmake.exe" } | Select-Object -First 1
  if (-not $cmake) { throw "cmake is missing, see docs\RELEASE.md" }
  $env:PATH = "$cmake;$env:PATH"
}

npm.cmd ci
if ($LASTEXITCODE -ne 0) { throw "npm ci failed" }

# The window of the installer: a plugin of NSIS, which is a 32-bit program (ADR-0032).
rustup target add i686-pc-windows-msvc
if ($LASTEXITCODE -ne 0) { throw "the 32-bit Rust target is missing, see docs\RELEASE.md" }
# From its own folder, for the settings in its .cargo.
Push-Location src-tauri\installer\ui
try {
  cargo build --release --locked --target i686-pc-windows-msvc
  if ($LASTEXITCODE -ne 0) { throw "the installer's window did not build" }
} finally { Pop-Location }

npm.cmd run tauri build -- --config src-tauri/tauri.release.conf.json
if ($LASTEXITCODE -ne 0) { throw "build failed" }

Remove-Item -Recurse -Force $out -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item "$release\bundle\nsis\Kumo_${version}_x64-setup.exe" $out

# The portable version is the program beside a file named `portable`, which makes it keep
# its data in .\data.
$portable = "$release\portable\Kumo"
Remove-Item -Recurse -Force $portable -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $portable | Out-Null
Copy-Item "$release\kumo.exe" "$portable\Kumo.exe"
New-Item -ItemType File "$portable\portable" | Out-Null
Copy-Item "LICENSE" "$portable\LICENSE.txt"
Copy-Item -Recurse "LICENSES" "$portable\LICENSES"
Copy-Item "assets\fonts\OFL.txt" "$portable\LICENSES\Fonts-OFL-1.1.txt"
Copy-Item "THIRD_PARTY_NOTICES.md" $portable
Compress-Archive -Force -Path $portable -DestinationPath "$out\Kumo_${version}_x64-portable.zip"

git rev-parse HEAD | Set-Content "$out\commit.txt"
Get-ChildItem $out
