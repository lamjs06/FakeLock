# FAKELOCK_PROMOTEST take with the HD notch render (hd4.mkv): used to check / cut the liquid Quick Share ball.
$out = $PSScriptRoot; $root = Split-Path $out
Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -match 'lock\.ps1' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force; Wait-Process -Id $_.ProcessId -Timeout 10 -ErrorAction SilentlyContinue }
for ($i = 0; $i -lt 20 -and (Test-Path "$root\WinL.dll"); $i++) { try { Remove-Item "$root\WinL.dll" -ErrorAction Stop } catch { Start-Sleep -Milliseconds 250 } }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing; [Windows.Forms.Cursor]::Position = New-Object Drawing.Point 1700, 560
$qs = Join-Path $env:TEMP 'fakelock-promo-qs.log'; Set-Content $qs ''
$logStart = (Get-Content "$root\log.txt").Count
$env:FAKELOCK_PROMOTEST = '1'; $env:FAKELOCK_PROMOHD = "$out\hd4.mkv"; $env:FAKELOCK_QSLOG = $qs
$p = Start-Process powershell -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File $root\lock.ps1" -PassThru -WindowStyle Hidden -RedirectStandardError "$out\p4-err.txt"
if (-not $p.WaitForExit(150000)) { Stop-Process -Id $p.Id -Force; 'stalled' }
Remove-Item Env:FAKELOCK_PROMOTEST, Env:FAKELOCK_PROMOHD, Env:FAKELOCK_QSLOG; Remove-Item $qs -ErrorAction SilentlyContinue
Get-Content "$root\log.txt" | Select-Object -Skip $logStart | Where-Object { $_ -match 'promo: (hd|media|quick|qs|rec)' } | Set-Content "$out\times4.txt"
Start-Process wscript "$root\launcher.vbs"
Get-Content "$out\times4.txt"
