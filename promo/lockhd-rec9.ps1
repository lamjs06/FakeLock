# FAKELOCK_LOCKDEMO with only the island re-rendered (lockhd9.mkv): a short box (480x130 DIP at 3x) so the capture
# stays light and the Face ID card animates at full rate (a 480x400 box made the app stutter: repeated frames).
# No screen recording and no minimising: the island is composited onto the wallpaper afterwards.
$out = $PSScriptRoot; $root = Split-Path $out
Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -match 'lock\.ps1' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force; Wait-Process -Id $_.ProcessId -Timeout 10 -ErrorAction SilentlyContinue }
$logStart = (Get-Content "$root\log.txt").Count
$env:FAKELOCK_SHAPE = 'island'; $env:FAKELOCK_DEMOUSER = 'Jamie Lee'; $env:FAKELOCK_LOCKDEMO = '1'; $env:FAKELOCK_PROMOHD = "$out\lockhd9.mkv"; $env:FAKELOCK_PROMOHDBOX = '480,130,3'
$p = Start-Process powershell -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File $root\lock.ps1" -PassThru -WindowStyle Hidden -RedirectStandardError "$out\lockhd9-err.txt"
if (-not $p.WaitForExit(120000)) { Stop-Process -Id $p.Id -Force; 'stalled' }
Remove-Item Env:FAKELOCK_SHAPE, Env:FAKELOCK_LOCKDEMO, Env:FAKELOCK_DEMOUSER, Env:FAKELOCK_PROMOHD, Env:FAKELOCK_PROMOHDBOX
Get-Content "$root\log.txt" | Select-Object -Skip $logStart | Where-Object { $_ -match 'lockdemo: (scan|fail|scan2|match)$|promo: hd' } | Set-Content "$out\lockhd9-times.txt"
Start-Process wscript "$root\launcher.vbs"
Get-Content "$out\lockhd9-times.txt"
