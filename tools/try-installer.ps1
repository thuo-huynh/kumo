# Installs, updates and uninstalls a pretend Kumo with the real installer script, and takes
# pictures of its screens into installer-pictures\. For GitHub, or a Windows account without Kumo:
# it stops where Kumo has data. Needs `npm ci` and the plugin of src-tauri\installer\ui.
$ErrorActionPreference = "Stop"
$data = "$env:LOCALAPPDATA\Kumo"
$webview = "$env:LOCALAPPDATA\app.kumo.desktop"
$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Kumo"
if ((Test-Path $data) -or (Test-Path $webview) -or (Test-Path $key)) { throw "Kumo is used on this account: not here" }

$release = "src-tauri\target\release"
if (Test-Path "$release\kumo.exe") { throw "$release\kumo.exe is there already: move it away first" }
New-Item -ItemType Directory -Force $release, dist | Out-Null
# Any program that keeps running for a while when it is told to.
Copy-Item "$env:SystemRoot\System32\PING.EXE" "$release\kumo.exe"
# With something to unpack, so that the screen with the bar stays long enough to be looked at.
$filler = New-Object byte[] 30MB
(New-Object Random).NextBytes($filler)
$end = [IO.File]::Open("$release\kumo.exe", "Append")
$end.Write($filler, 0, $filler.Length); $end.Close()
npx.cmd tauri bundle --bundles nsis --config src-tauri/tauri.release.conf.json
if ($LASTEXITCODE -ne 0) { throw "the installer did not build" }
$setup = (Get-Item "$release\bundle\nsis\Kumo_*_x64-setup.exe").FullName
Remove-Item "$release\kumo.exe"
Write-Host ("Installer without Kumo in it: {0:N0} KB" -f (((Get-Item $setup).Length - $filler.Length) / 1KB))

function Check($what, $holds) { if (-not $holds) { throw "WRONG: $what" }; Write-Host "ok: $what" }
function Quietly($program, $arguments) {
  $process = Start-Process $program $arguments -PassThru
  if (-not $process.WaitForExit(60000)) { $process.Kill(); throw "$program $arguments did not end" }
  $process.ExitCode
}
function Seed {
  New-Item -ItemType Directory -Force "$data\cache\images", "$data\downloads", "$webview\EBWebView" | Out-Null
  foreach ($file in "settings.json", "kumo.db", "kumo.db-wal", "mine.txt", "downloads\own.mp3", "downloads\A - B [abc123].webm", "cache\images\1") {
    Set-Content -LiteralPath "$data\$file" "pretend"
  }
}
function Gone($path) { -not (Test-Path -LiteralPath $path) }
function RunKumo { Start-Process "$data\kumo.exe" "-n 300 127.0.0.1" -WindowStyle Hidden -PassThru }

$shortcuts = "$([Environment]::GetFolderPath('Desktop'))\Kumo.lnk", "$([Environment]::GetFolderPath('Programs'))\Kumo.lnk"
function Shortcuts { @($shortcuts | Where-Object { Test-Path $_ }).Count }

Add-Type -AssemblyName System.Drawing, System.Windows.Forms
New-Item -ItemType Directory -Force installer-pictures | Out-Null
function Picture($name, $wait = 1500) {
  Start-Sleep -Milliseconds $wait
  $screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bitmap = New-Object System.Drawing.Bitmap $screen.Width, $screen.Height
  $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
  $graphics.CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
  $bitmap.Save("$PWD\installer-pictures\$name.png")
  $graphics.Dispose(); $bitmap.Dispose()
}
Add-Type @"
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class Look {
  public struct Rect { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr window, uint which);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr window, StringBuilder name, int size);
  // What of NSIS shows in the window beside the one the plugin draws.
  public static string[] Beside(IntPtr window) {
    var found = new List<string>(); Rect whole; GetWindowRect(window, out whole);
    for (var child = GetWindow(window, 5); child != IntPtr.Zero; child = GetWindow(child, 2)) {
      var name = new StringBuilder(64); GetClassNameW(child, name, 64);
      Rect r; GetWindowRect(child, out r);
      bool inside = r.Left < whole.Right && r.Right > whole.Left && r.Top < whole.Bottom && r.Bottom > whole.Top;
      if (name.ToString() != "KumoSetup" && inside && IsWindowVisible(child)) found.Add(name.ToString());
    }
    return found.ToArray();
  }
}
"@
# Runs it to its end, looking at its window all the while. Leaves its exit code and what showed.
function Watch($program, $arguments, $picture) {
  $process = Start-Process $program $arguments -PassThru
  $null = $process.Handle # or its exit code is lost
  $looks = 0; $beside = @(); $until = (Get-Date).AddSeconds(60)
  while (-not $process.HasExited) {
    if ((Get-Date) -gt $until) { $process.Kill(); throw "$program $arguments did not end" }
    $process.Refresh()
    if ($process.MainWindowHandle -ne [IntPtr]::Zero) {
      $beside += [Look]::Beside($process.MainWindowHandle)
      if (++$looks -eq 5) { Picture $picture 0 }
    }
    Start-Sleep -Milliseconds 20
  }
  @{ code = $process.ExitCode; looks = $looks; beside = @($beside | Select-Object -Unique) }
}
function Press($keys) { [System.Windows.Forms.SendKeys]::SendWait($keys) }

# Without a window.
Check "installs with /S" ((Quietly $setup "/S") -eq 0)
Check "Kumo is there" (Test-Path "$data\kumo.exe")
Check "with both shortcuts" ((Shortcuts) -eq 2)
Check "Windows lists it" ((Get-ItemProperty $key).DisplayName -eq "Kumo")
Seed
$kumo = RunKumo
Start-Sleep 1
$update = Watch $setup "/P /UPDATE" "0-update" # as Kumo itself starts it
Check "updates with /P /UPDATE" ($update.code -eq 0)
Check "its window was looked at ($($update.looks) times)" ($update.looks -ge 5)
Check "with nothing of NSIS in it: $($update.beside)" ($update.beside.Count -eq 0)
Check "and closed the running Kumo for it" $kumo.HasExited
Copy-Item "$data\uninstall.exe" "$env:TEMP\kumo-uninstall.exe"
Quietly "$env:TEMP\kumo-uninstall.exe" "/S /UPDATE /DELETEAPPDATA _?=$data" | Out-Null
Check "/UPDATE never deletes data" ((Test-Path "$data\kumo.db") -and (Gone "$data\kumo.exe"))
Check "installs again" ((Quietly $setup "/S") -eq 0)
Copy-Item "$data\uninstall.exe" "$env:TEMP\kumo-uninstall.exe"
Quietly "$env:TEMP\kumo-uninstall.exe" "/S _?=$data" | Out-Null
Check "uninstalling keeps the data" ((Test-Path "$data\kumo.db") -and (Gone "$data\kumo.exe") -and (Gone $key))
Check "and takes the shortcuts away" ((Shortcuts) -eq 0)

# As someone at the screen.
Start-Process $setup
Start-Sleep 3
Picture "1-start"
Press "{ENTER}"
Start-Sleep 8
Picture "2-done"
Press "{TAB}"; Press "{ESC}"
Start-Sleep 1
Check "installed from its window" (Test-Path "$data\kumo.exe")
$kumo = RunKumo
Start-Process $setup
Start-Sleep 3
Picture "3-same-version"
Press "{ENTER}"
Picture "4-kumo-is-open"
Check "asks before it closes Kumo" (-not $kumo.HasExited)
Press "{ENTER}"
Start-Sleep 8
Check "closes Kumo then" $kumo.HasExited
Picture "5-done-again"
Press "{ESC}"
Start-Process "$data\uninstall.exe"
Start-Sleep 4
Picture "6-uninstall"
Press "+{TAB}"; Press " "
Picture "7-delete-data"
Press "{TAB}"; Press "{ENTER}"
Start-Sleep 5
Picture "8-uninstalled"
Press "{ENTER}"
Check "the data is deleted" ((Gone "$data\kumo.db") -and (Gone "$data\settings.json") -and (Gone "$data\cache") -and (Gone "$data\downloads\A - B [abc123].webm") -and (Gone $webview))
Check "files of other people are not" ((Test-Path "$data\mine.txt") -and (Test-Path "$data\downloads\own.mp3"))
Check "no shortcut is left" ((Shortcuts) -eq 0)
