# Installs the setup file for this person, starts the app, looks whether the engine answers, installs over it as an update does,
# and removes it again.
$ErrorActionPreference = 'Stop'
$env:EOMARA_DATA = Join-Path $env:TEMP 'eomara-try'
$env:EOMARA_PORT = '5339'

function Run-Bounded([string]$Label, [string]$File, [string[]]$Arguments, [int]$Seconds = 120) {
  Write-Output ">>> $Label ($($Arguments -join ' '))"
  $p = Start-Process $File -ArgumentList $Arguments -PassThru
  if (-not $p.WaitForExit($Seconds * 1000)) {
    Write-Output "Timed out after ${Seconds}s during: $Label (pid $($p.Id))"
    Get-Process | Where-Object { $_.MainWindowTitle -or $_.ProcessName -match 'eomara|setup|uninstall|nsis' } |
      Select-Object Id, ProcessName, MainWindowTitle | Format-Table -AutoSize | Out-String | Write-Output
    Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
    throw "Timed out after ${Seconds}s during: $Label"
  }
  if ($p.ExitCode -ne 0) { throw "$Label failed with exit code $($p.ExitCode)." }
}

$setup = Get-Item "$PSScriptRoot/src-tauri/target/release/bundle/nsis/*.exe" | Select-Object -First 1
Run-Bounded 'Silent install' $setup.FullName @('/S')
$dir = Join-Path $env:LOCALAPPDATA 'Eomara AI'
Get-ChildItem $dir -Recurse -Depth 1 | Select-Object -ExpandProperty FullName
$exe = Get-ChildItem $dir -Filter '*.exe' | Where-Object Name -ne 'uninstall.exe' | Select-Object -First 1
if (-not (Test-Path "$dir/engine/eomara.vsix")) { throw 'The extension is missing.' }
Write-Output '>>> Start app and wait for engine'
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
Write-Output '>>> Stop app and wait for engine to exit'
Stop-Process $app.Id -Force
Wait-Process -Id $app.Id -Timeout 15 -ErrorAction SilentlyContinue
$left = $true
foreach ($i in 1..15) { Start-Sleep 1; if (-not (Get-Process eomara -ErrorAction SilentlyContinue)) { $left = $false; break } }
if ($left) { throw 'The engine kept running.' }
# An update runs the setup with these words (update.rs): it asks nothing, and starts the app again by itself.
Run-Bounded 'Update install' $setup.FullName @('/P', '/R', '/UPDATE')
Write-Output '>>> Wait for app to restart after update'
$again = $null
foreach ($i in 1..60) { Start-Sleep 1; $again = Get-Process $exe.BaseName -ErrorAction SilentlyContinue; if ($again) { break } }
if (-not $again) { throw 'The app did not start again after an update.' }
$again | Stop-Process -Force
$stillUp = $true
foreach ($i in 1..15) {
  Start-Sleep 1
  if (-not (Get-Process $exe.BaseName -ErrorAction SilentlyContinue) -and -not (Get-Process eomara -ErrorAction SilentlyContinue)) { $stillUp = $false; break }
}
if ($stillUp) { throw 'The app or engine kept running after update.' }
Run-Bounded 'Silent uninstall' "$dir/uninstall.exe" @('/S')
$removed = $false
foreach ($i in 1..30) {
  Start-Sleep 1
  if (-not (Test-Path "$dir/engine/eomara.exe")) { $removed = $true; break }
}
if (-not $removed) { throw 'The app was not removed.' }
Write-Output 'Installed, started, answered, stopped, updated and removed.'
