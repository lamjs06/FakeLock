# Records FAKELOCK_LOCKDEMO full screen only (lockraw2.mkv, no cursor). No HD island render: it loaded the
# UI thread and made the unlock motion stutter. Other windows are minimised during the take, then restored.
$out = $PSScriptRoot; $root = Split-Path $out
Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -match 'lock\.ps1' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force; Wait-Process -Id $_.ProcessId -Timeout 10 -ErrorAction SilentlyContinue }
# WinL.dll is compiled from lock.ps1: delete it so C# changes take effect (retry: the stopped process may still hold it)
for ($i = 0; $i -lt 20 -and (Test-Path "$root\WinL.dll"); $i++) { try { Remove-Item "$root\WinL.dll" -ErrorAction Stop } catch { Start-Sleep -Milliseconds 250 } }
if (Test-Path "$root\WinL.dll") { 'WinL.dll still locked: not rebuilt'; exit 1 }
$sh = New-Object -ComObject Shell.Application; $sh.MinimizeAll(); Start-Sleep 2
# park the (hidden) cursor on empty wallpaper: resting on the dock made it magnify with a tooltip
Add-Type -AssemblyName System.Windows.Forms, System.Drawing; [Windows.Forms.Cursor]::Position = New-Object Drawing.Point 1700, 560
$logStart = (Get-Content "$root\log.txt").Count
$ff = Start-Process ffmpeg -ArgumentList '-y -v error -f lavfi -i ddagrab=framerate=30:draw_mouse=0 -t 95 -vf hwdownload,format=bgra -c:v libx264 -preset ultrafast -crf 12 -pix_fmt yuv420p', "$out\lockraw2.mkv" -PassThru -WindowStyle Hidden   # ddagrab: whole composed frames (gdigrab sampled unsynced, repeating frames)
$t0 = Get-Date
$env:FAKELOCK_LOCKDEMO = '1'; $env:FAKELOCK_DEMOUSER = 'Jamie Lee'; $env:FAKELOCK_FRAMELOG = '1'
$p = Start-Process powershell -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File $root\lock.ps1" -PassThru -WindowStyle Hidden -RedirectStandardOutput "$out\lockdemo2-out.txt" -RedirectStandardError "$out\lockdemo2-err.txt"
if (-not $p.WaitForExit(90000)) { Stop-Process -Id $p.Id -Force; 'demo stalled: stopped after 90 s' }   # safety: never hang the desktop
$ff.WaitForExit()
Remove-Item Env:FAKELOCK_LOCKDEMO, Env:FAKELOCK_DEMOUSER, Env:FAKELOCK_FRAMELOG
$sh.UndoMinimizeALL()
"recStart $($t0.ToString('HH:mm:ss.fff'))" | Set-Content "$out\locktimes2.txt"
Get-Content "$root\log.txt" | Select-Object -Skip $logStart | Where-Object { $_ -match 'lockdemo|error' } | Add-Content "$out\locktimes2.txt"
Start-Process wscript "$root\launcher.vbs"
Get-Content "$out\locktimes2.txt"
