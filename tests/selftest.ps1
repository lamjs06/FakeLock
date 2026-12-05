# Runs lock.ps1's built-in self-tests one at a time and reports each one's result from log.txt.
#   powershell -ExecutionPolicy Bypass -File .\tests\selftest.ps1                 # AUDIT (PASS/FAIL per state)
#   powershell -ExecutionPolicy Bypass -File .\tests\selftest.ps1 TEST ACTTEST    # any FAKELOCK_<name> switches
# Each test shows the lock screen. The running FakeLock holds the one-copy mutex, so stop it first
# (not while recording); start it again with:  schtasks /run /tn FakeLock
# a full AUDIT walk takes about 8 minutes; most other tests finish in under 1
param([string[]]$Tests = @('AUDIT'), [int]$TimeoutSec = 600)
$root = Split-Path $PSScriptRoot -Parent
$lock = Join-Path $root 'lock.ps1'; $log = Join-Path $root 'log.txt'

$running = Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like '*lock.ps1*' -and $_.ProcessId -ne $PID }
if ($running) { Write-Host "FakeLock is running (PID $($running.ProcessId -join ', ')). Stop it first; the tests can't start while it holds the mutex."; exit 2 }

$failed = 0
foreach ($t in $Tests) {
  $name = 'FAKELOCK_' + ($t.ToUpper() -replace '^FAKELOCK_')
  $before = if (Test-Path $log) { @(Get-Content $log).Count } else { 0 }
  $psi = New-Object Diagnostics.ProcessStartInfo 'powershell.exe', "-NoProfile -STA -ExecutionPolicy Bypass -File `"$lock`""
  $psi.UseShellExecute = $false; $psi.EnvironmentVariables[$name] = '1'
  # a private Quick Share log the Quick Share steps write to (Write-Qs). Created empty before start: WinL's probe
  # begins at the file's end, so a file made by the first write would skip that first line.
  $qsLog = Join-Path $env:TEMP "fakelock-qs-$name.log"; Set-Content $qsLog '' -NoNewline
  $psi.EnvironmentVariables['FAKELOCK_QSLOG'] = $qsLog
  $p = [Diagnostics.Process]::Start($psi)
  $done = $p.WaitForExit($TimeoutSec * 1000)
  if (-not $done) { try { $p.Kill() } catch { Write-Host "       could not stop the timed-out run: $_" } }
  $all = if (Test-Path $log) { @(Get-Content $log) } else { @() }
  $new = if ($all.Count -ge $before) { @($all | Select-Object -Skip $before) } else { $all }   # lock.ps1 rotated the log at start
  $bad = @($new | Where-Object { $_ -match 'FAIL|error|exception|unavailable' })
  $ok = $done -and $p.ExitCode -eq 0 -and $bad.Count -eq 0
  if (-not $ok) { $failed++ }
  $why = if (-not $done) { "timed out after $TimeoutSec s" } elseif ($p.ExitCode) { "exit code $($p.ExitCode)" } elseif ($bad) { "$($bad.Count) problem line(s)" } else { "$($new.Count) log line(s)" }
  Write-Host ("{0,-4} {1,-24} {2}" -f $(if ($ok) { 'ok' } else { 'FAIL' }), $name, $why)
  $bad | Select-Object -First 5 | ForEach-Object { Write-Host "       $_" }
}
exit $failed
