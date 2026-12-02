# One-off setup (run in an ADMIN PowerShell): sign this Windows account in automatically at boot.
# WARNING: this stores a blank password in Winlogon and removes the real Windows sign-in protection.
# Usage: .\autologon.ps1 -UserName 'Your Windows account name'
param([Parameter(Mandatory)][string]$UserName)
$k='HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'
Set-ItemProperty $k AutoAdminLogon '1'
Set-ItemProperty $k DefaultUserName $UserName
Set-ItemProperty $k DefaultDomainName $env:COMPUTERNAME
Set-ItemProperty $k DefaultPassword ''
