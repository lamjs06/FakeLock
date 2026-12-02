#Requires -RunAsAdministrator
# Run in an ADMIN PowerShell. Applies the settings for real (outside the Claude app) and prints a status report.
$dir = $PSScriptRoot   # the FakeLock folder (this script lives in it)

# 1. stop Windows' own Win+L lock so the fake one can take Win+L
reg add "HKCU\Software\Microsoft\Windows\CurrentVersion\Policies\System" /v DisableLockWorkstation /t REG_DWORD /d 1 /f | Out-Null
# 2. allow password-based auto sign-in (unlocks the netplwiz tickbox)
reg add "HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\PasswordLess\Device" /v DevicePasswordLessBuildVersion /t REG_DWORD /d 0 /f | Out-Null
# 3. start the lock screen at sign-in with no black console window
schtasks /create /f /tn FakeLock /sc onlogon /ru "$env:USERDOMAIN\$env:USERNAME" /it /tr "wscript.exe $dir\launcher.vbs" | Out-Null

$wl = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'
[pscustomobject]@{
  AutoAdminLogon         = $wl.AutoAdminLogon
  DefaultUserName        = $wl.DefaultUserName
  DefaultDomainName      = $wl.DefaultDomainName
  WinLockDisabled        = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Policies\System').DisableLockWorkstation
  NoLockScreen           = (Get-ItemProperty 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\Personalization' -ErrorAction SilentlyContinue).NoLockScreen
  WinFaceStillRegistered = Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Authentication\Credential Providers\{C188DC15-E41E-4CCF-9DA9-8238E1D0BBDF}'
  Task                   = (schtasks /query /tn FakeLock /fo list | Select-String 'Status').ToString().Trim()
  Users                  = (Get-LocalUser | Where-Object Enabled | ForEach-Object Name) -join ', '
} | Format-List
if (Test-Path "$dir\log.txt") { 'Lock log:'; Get-Content "$dir\log.txt" -Tail 5 }
'Done. Screenshot this window and send it to Claude.'
