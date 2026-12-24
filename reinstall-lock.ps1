# copy the repo lock.ps1 + winl.cs into the installed FakeLock and restart it (winl.cs newer than WinL.dll = rebuilt on start)
$d = "$env:LOCALAPPDATA\FakeLock"
Copy-Item "$PSScriptRoot\winl.cs" "$d\winl.cs" -Force
Copy-Item "$PSScriptRoot\lock.ps1" "$d\lock.ps1" -Force
Copy-Item "$PSScriptRoot\agents\agent-usage.ps1" "$d\agents\agent-usage.ps1" -Force
Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object CommandLine -match 'FakeLock\\lock\.ps1' | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
Start-Process wscript.exe "`"$d\launcher.vbs`""
Start-Sleep 8
Get-Content "$d\log.txt" -Tail 3
