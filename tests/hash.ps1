# Cross-verifies the password hash format used by lock.ps1 and installer Settings.
#   powershell -ExecutionPolicy Bypass -File .\tests\hash.ps1
$root = Split-Path $PSScriptRoot -Parent
$parseErrors = $null
$ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $root 'lock.ps1'), [ref]$null, [ref]$parseErrors)
$functions = 'Get-LegacyHash', 'New-PasswordHash', 'Test-FixedTimeBytes', 'Test-FixedTimeText', 'Test-PasswordHash'
foreach ($name in $functions) {
  $fn = $ast.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $name }, $true)
  if (-not $fn) { throw "Missing PowerShell function: $name" }
  Invoke-Expression $fn.Extent.Text
}
if ($parseErrors.Count) { throw "lock.ps1 has PowerShell parse errors: $($parseErrors -join '; ')" }

$cs = [IO.File]::ReadAllText((Join-Path $root 'installer\Settings.cs'))
$methodNames = 'Hash', 'HashWithSalt', 'LegacyHash', 'IsLegacyHash', 'FixedTimeEquals', 'VerifyHash'
$methods = @()
foreach ($name in $methodNames) {
  $pattern = '(?:(?:public|private|internal)\s+)?static [^{;]+\b' + $name + '\s*\([^{}]*\)\s*\{(?>[^{}]+|\{(?<d>)|\}(?<-d>))*(?(d)(?!))\}'
  $matches = [regex]::Matches($cs, $pattern)
  if (-not $matches.Count) { throw "Missing C# method: $name" }
  foreach ($match in $matches) { $methods += $match.Value }
}
$type = @"
using System;
using System.Text;
using System.Security.Cryptography;
using System.Text.RegularExpressions;
public static class HashT {
private const int PasswordIterations = 150000;
$($methods -join "`n")
}
"@
Add-Type -TypeDefinition $type
$winl = [IO.File]::ReadAllText((Join-Path $root 'winl.cs'))
$kdf = [regex]::Match($winl, 'public static class PasswordKdf\s*\{(?>[^{}]+|\{(?<d>)|\}(?<-d>))*(?(d)(?!))\}')
if (-not $kdf.Success) { throw 'Missing C# PasswordKdf class' }
Add-Type -TypeDefinition "using System; using System.Threading.Tasks; $($kdf.Value)"

$failed = 0
$pwFile = Join-Path ([IO.Path]::GetTempPath()) ('fakelock-hash-' + [Guid]::NewGuid().ToString('N') + '.txt')
function Write-Log([string]$message) { }
function Assert([bool]$condition, [string]$name) {
  if ($condition) { Write-Host "ok   $name" }
  else { Write-Host "FAIL $name"; $script:failed++ }
}
try {
  $unicodePassword = -join ([char[]]@(0x70, 0xE4, 0x73, 0x73, 0x77, 0xF6, 0x72, 0x64))
  $cjkPassword = -join ([char[]]@(0x5BC6, 0x7801, 0x31, 0x32, 0x33))
  foreach ($password in 'a', 'pass word', $unicodePassword, $cjkPassword, ' trailing ') {
    $fromPowerShell = New-PasswordHash $password
    $fromCSharp = [HashT]::Hash($password)
    Assert (Test-PasswordHash $password $fromCSharp) "PowerShell verifies C# hash: $password"
    Assert ([HashT]::VerifyHash($password, $fromPowerShell)) "C# verifies PowerShell hash: $password"
    Assert (-not (Test-PasswordHash ($password + '!') $fromCSharp)) "PowerShell rejects incorrect password: $password"
    Assert (-not [HashT]::VerifyHash(($password + '!'), $fromPowerShell)) "C# rejects incorrect password: $password"
  }
  $asyncHash = [PasswordKdf]::CheckAsync($password, $fromPowerShell).GetAwaiter().GetResult()
  Assert $asyncHash.Valid 'Async verifier accepts a PBKDF2 password hash'

  $legacyPassword = 'existing legacy password'
  $legacy = Get-LegacyHash $legacyPassword
  Assert (Test-PasswordHash $legacyPassword $legacy) 'PowerShell verifies legacy SHA-256'
  Assert ([HashT]::VerifyHash($legacyPassword, $legacy)) 'C# verifies legacy SHA-256'
  $asyncLegacy = [PasswordKdf]::CheckAsync($legacyPassword, $legacy).GetAwaiter().GetResult()
  Assert ($asyncLegacy.Valid -and $asyncLegacy.UpgradeHash -and $asyncLegacy.UpgradeHash.StartsWith('pbkdf2-sha1$')) 'Async verifier accepts and upgrades legacy SHA-256'
  Assert ([HashT]::VerifyHash($legacyPassword, $asyncLegacy.UpgradeHash)) 'Settings verifies async-upgraded legacy hash'
  Assert (-not (Test-PasswordHash $legacyPassword 'pbkdf2-sha1$99999$YWFhYWFhYWFhYWFhYWFhYQ==$YWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWE=')) 'PowerShell rejects out-of-range iterations'
  Assert (-not [HashT]::VerifyHash($legacyPassword, 'pbkdf2-sha1$1000001$YWFhYWFhYWFhYWFhYWFhYQ==$YWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWE=')) 'C# rejects out-of-range iterations'
  [IO.File]::WriteAllText($pwFile, $legacy, [Text.Encoding]::ASCII)
  Assert (Test-PasswordHash $legacyPassword $legacy -UpgradeLegacy) 'PowerShell accepts and migrates legacy password'
  $migrated = [IO.File]::ReadAllText($pwFile)
  Assert ($migrated.StartsWith('pbkdf2-sha1$')) 'Legacy migration writes PBKDF2 format'
  Assert ([HashT]::VerifyHash($legacyPassword, $migrated)) 'C# verifies migrated PowerShell hash'
} finally {
  Remove-Item -LiteralPath $pwFile -Force -ErrorAction SilentlyContinue
}
exit $failed
