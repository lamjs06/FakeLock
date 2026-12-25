# Installs the Rust app beside the PowerShell one and points the sign-in task at it.
#   install.ps1            install (or update) and start
#   install.ps1 -Rollback  go back to the PowerShell app
# Run it in a normal terminal: an app with a private AppData copy (Claude) would install into that copy.
param([switch]$Rollback)
$ErrorActionPreference = 'Stop'; $d = "$env:LOCALAPPDATA\FakeLock"; $exe = "$d\FakeLockR.exe"
if (Get-CimInstance Win32_Process -Filter "Name='ffmpeg.exe'" | ? CommandLine -match 'ddagrab') { throw 'A screen recording is running. Stop it first.' }
# closing the app takes the lock screen down: never do it while the screen is locked
Add-Type -Namespace FakeLock -Name Win -MemberDefinition '[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string c,string t);[DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);'
if ([FakeLock.Win]::IsWindowVisible([FakeLock.Win]::FindWindow('FakeLockWindow', 'FakeLock'))) { 'The screen is locked. Unlock it first, then run this again.'; exit 1 }
Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | ? { $_.CommandLine -match 'lock\.ps1' } | % { Stop-Process -Id $_.ProcessId -Force }
Get-Process FakeLockR, FaceHelper -EA 0 | Stop-Process -Force; Start-Sleep -Milliseconds 600
# FakeLockR.exe stays on a rollback: the Claude and Copilot hooks call it, and a missing program would fail on every step
$run = if ($Rollback) { Copy-Item "$d\FakeLock.exe.old" "$d\FakeLock.exe" -Force; 'FakeLock.exe' } else {
  Copy-Item "$PSScriptRoot\target\release\fakelock.exe" $exe -Force; Copy-Item "$PSScriptRoot\target\face\FaceHelper.exe" $d -Force
  foreach ($f in 'buds.png', 'tick.wav') { Copy-Item "$PSScriptRoot\..\$f" $d -Force }
  if (-not (Test-Path "$d\FakeLock.exe.old")) { Copy-Item "$d\FakeLock.exe" "$d\FakeLock.exe.old" }
if (-not (Test-Path "$d\owner.txt")) { Set-Content "$d\owner.txt" 'PlayIsland is made on this PC: Welcome tour in Settings, General, asks which page to show.' }
  if (Test-Path "$PSScriptRoot\..\dist\PlayIsland.exe") { try { Copy-Item "$PSScriptRoot\..\dist\PlayIsland.exe" "$d\FakeLock.exe" -Force; Copy-Item "$PSScriptRoot\..\installer\obj\version.txt" $d -Force } catch { Write-Host 'Settings is open: its update was skipped' } }
  'FakeLockR.exe' }
$t = Get-ScheduledTask FakeLock; $t.Actions[0].Execute = "$d\$run"; $t.Actions[0].Arguments = '--logon'; $t.Actions[0].WorkingDirectory = $d; Set-ScheduledTask -InputObject $t | Out-Null
if ($Rollback) { Start-Process wscript.exe "`"$d\launcher.vbs`"" } else { Start-Process $exe }
"FakeLock now runs $run"
