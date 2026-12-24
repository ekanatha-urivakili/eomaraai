# Installs the setup file for this person, starts the app, looks whether the engine answers, and removes it again.
$ErrorActionPreference = 'Stop'
$env:EMINENT_DATA = Join-Path $env:TEMP 'eminent-try'
$env:EMINENT_PORT = '5339'
$setup = Get-Item "$PSScriptRoot/src-tauri/target/release/bundle/nsis/*.exe" | Select-Object -First 1
Start-Process $setup.FullName -ArgumentList '/S' -Wait
$dir = Join-Path $env:LOCALAPPDATA 'EminentAI'
Get-ChildItem $dir -Recurse -Depth 1 | Select-Object -ExpandProperty FullName
$exe = Get-ChildItem $dir -Filter '*.exe' | Where-Object Name -ne 'uninstall.exe' | Select-Object -First 1
if (-not (Test-Path "$dir/engine/eminent.vsix")) { throw 'The extension is missing.' }
$app = Start-Process $exe.FullName -PassThru
$ok = $false
foreach ($i in 1..60) {
  Start-Sleep 1
  try { if ((Invoke-WebRequest "http://localhost:5339/readyz" -TimeoutSec 2).StatusCode -eq 200) { $ok = $true; break } } catch {}
}
if (-not $ok) { Get-Content "$env:EMINENT_DATA/engine.log" -ErrorAction SilentlyContinue; throw 'The engine did not answer.' }
$page = Invoke-WebRequest 'http://localhost:5339/app/'
if ($page.Content -notmatch 'EminentAI') { throw 'The web app is missing.' }
# When the app ends, also by force, the engine ends with it.
Stop-Process $app.Id -Force
$left = $true
foreach ($i in 1..15) { Start-Sleep 1; if (-not (Get-Process eminent -ErrorAction SilentlyContinue)) { $left = $false; break } }
if ($left) { throw 'The engine kept running.' }
Start-Process "$dir/uninstall.exe" -ArgumentList '/S' -Wait
Start-Sleep 5
if (Test-Path "$dir/engine/eminent.exe") { throw 'The app was not removed.' }
Write-Output 'Installed, started, answered, stopped and removed.'
