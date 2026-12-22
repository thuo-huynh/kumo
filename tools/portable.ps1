# Builds Kumo and zips the portable version: the program beside a file named `portable`,
# which makes it keep its data in .\data. Run from the repository root on Windows.
$ErrorActionPreference = "Stop"
npm.cmd run tauri build -- --no-bundle
if ($LASTEXITCODE -ne 0) { throw "build failed" }
$out = "src-tauri\target\release\portable\Kumo"
Remove-Item -Recurse -Force $out -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item "src-tauri\target\release\kumo.exe" "$out\Kumo.exe"
New-Item -ItemType File "$out\portable" | Out-Null
Copy-Item -Recurse "LICENSES" "$out\LICENSES"
Copy-Item "THIRD_PARTY_NOTICES.md" $out
Compress-Archive -Force -Path $out -DestinationPath "src-tauri\target\release\Kumo-portable.zip"
Write-Host "src-tauri\target\release\Kumo-portable.zip"
