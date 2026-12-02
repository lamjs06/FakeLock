# Records FAKELOCK_PROMOTEST2: full screen (raw3.mkv, no cursor) + the island re-rendered sharp (hd3.mkv, 480x400 DIP at 3x).
# Other windows are minimised during the take so the desktop after unlock is clean, then restored.
$out = $PSScriptRoot; $root = Split-Path $out
Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -match 'lock\.ps1' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
$sh = New-Object -ComObject Shell.Application; $sh.MinimizeAll(); Start-Sleep 2
$logStart = (Get-Content "$root\log.txt").Count
$ff = Start-Process ffmpeg -ArgumentList '-y -v error -f gdigrab -draw_mouse 0 -framerate 30 -t 85 -i desktop -c:v libx264 -preset ultrafast -crf 12 -pix_fmt yuv420p', "$out\raw3.mkv" -PassThru -WindowStyle Hidden
$t0 = Get-Date
$env:FAKELOCK_PROMOTEST2 = '1'; $env:FAKELOCK_PROMOHD = "$out\hd3.mkv"; $env:FAKELOCK_PROMOHDBOX = '480,120,4'
$p = Start-Process powershell -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File $root\lock.ps1" -PassThru -WindowStyle Hidden -RedirectStandardOutput "$out\promo2-out.txt" -RedirectStandardError "$out\promo2-err.txt"   # hidden: its console showed on the desktop
if (-not $p.WaitForExit(90000)) { Stop-Process -Id $p.Id -Force; 'demo stalled: stopped after 90 s' }   # safety: never hang the desktop
$ff.WaitForExit()
Remove-Item Env:FAKELOCK_PROMOTEST2, Env:FAKELOCK_PROMOHD, Env:FAKELOCK_PROMOHDBOX
$sh.UndoMinimizeALL()
"recStart $($t0.ToString('HH:mm:ss.fff'))" | Set-Content "$out\times3.txt"
Get-Content "$root\log.txt" | Select-Object -Skip $logStart | Where-Object { $_ -match 'promo2|promo: hd|error' } | Add-Content "$out\times3.txt"
Start-Process wscript "$root\launcher.vbs"
Get-Content "$out\times3.txt"
