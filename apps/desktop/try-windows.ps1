# Installs the setup file for this person, starts the app, looks whether the engine answers, installs over it as an update does,
# and removes it again.
$ErrorActionPreference = 'Stop'
$env:EOMARA_DATA = Join-Path $env:TEMP 'eomara-try'
$env:EOMARA_PORT = '5339'
$setup = Get-Item "$PSScriptRoot/src-tauri/target/release/bundle/nsis/*.exe" | Select-Object -First 1
Start-Process $setup.FullName -ArgumentList '/S' -Wait
$dir = Join-Path $env:LOCALAPPDATA 'Eomara AI'
Get-ChildItem $dir -Recurse -Depth 1 | Select-Object -ExpandProperty FullName
$exe = Get-ChildItem $dir -Filter '*.exe' | Where-Object Name -ne 'uninstall.exe' | Select-Object -First 1
if (-not (Test-Path "$dir/engine/eomara.vsix")) { throw 'The extension is missing.' }
$app = Start-Process $exe.FullName -PassThru
# Not localhost: Windows tries ::1 first and needs about two seconds to give up there, as long as the limit below.
$at = 'http://127.0.0.1:5339'
$ok = $false
$why = ''
foreach ($i in 1..60) {
  Start-Sleep 1
  try { if ((Invoke-WebRequest "$at/readyz" -TimeoutSec 5).StatusCode -eq 200) { $ok = $true; break } } catch { $why = $_.Exception.Message }
}
if (-not $ok) { Get-Content "$env:EOMARA_DATA/engine.log" -ErrorAction SilentlyContinue; throw "The engine did not answer: $why" }
$page = Invoke-WebRequest "$at/app/"
if ($page.Content -notmatch 'Eomara AI') { throw 'The web app is missing.' }
# When the app ends, also by force, the engine ends with it.
Stop-Process $app.Id -Force
$left = $true
foreach ($i in 1..15) { Start-Sleep 1; if (-not (Get-Process eomara -ErrorAction SilentlyContinue)) { $left = $false; break } }
if ($left) { throw 'The engine kept running.' }
# An update runs the setup with these words (update.rs): it asks nothing, and starts the app again by itself.
Start-Process $setup.FullName -ArgumentList '/P', '/R', '/UPDATE' -Wait
$again = $null
foreach ($i in 1..60) { Start-Sleep 1; $again = Get-Process $exe.BaseName -ErrorAction SilentlyContinue; if ($again) { break } }
if (-not $again) { throw 'The app did not start again after an update.' }
$again | Stop-Process -Force
foreach ($i in 1..15) { Start-Sleep 1; if (-not (Get-Process eomara -ErrorAction SilentlyContinue)) { break } }
Start-Process "$dir/uninstall.exe" -ArgumentList '/S' -Wait
Start-Sleep 5
if (Test-Path "$dir/engine/eomara.exe") { throw 'The app was not removed.' }
Write-Output 'Installed, started, answered, stopped, updated and removed.'
