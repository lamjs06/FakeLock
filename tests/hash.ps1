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
$methodNames = 'Hash', 'Derive', 'HashWithSalt', 'LegacyHash', 'IsLegacyHash', 'HashParts', 'IsCurrentHash', 'FixedTimeEquals', 'VerifyHash'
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
$([regex]::Match($cs, 'const string PasswordKind = [^;]+;').Value)
$([regex]::Match($cs, 'const int PasswordIterations = \d+;').Value)
$([regex]::Match($cs, '\[[\w.]+DllImport\("bcrypt\.dll"\)\] static extern [^;]+;').Value)
$($methods -join "`n")
public static bool Current(string s) { return IsCurrentHash(s); }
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
  Assert ($asyncHash.Valid -and -not $asyncHash.UpgradeHash) 'Async verifier accepts a PBKDF2 password hash and leaves it as it is'

  # made with .NET Rfc2898DeriveBytes("test-pass", bytes 0..15, 100000): the format up to 2.0
  $sha1 = 'pbkdf2-sha1$100000$AAECAwQFBgcICQoLDA0ODw==$q6mPLAkJqksUOq5CJQ3EzoQlEr+lc6X+tDcfDTo+K9g='
  # made with .NET Rfc2898DeriveBytes("test-pass", 16 zero bytes, 600000, SHA256): the same text is in auth.rs
  $sha256 = 'pbkdf2-sha256$600000$AAAAAAAAAAAAAAAAAAAAAA==$lvqfY20ij0sUm+da4uXRXkUS01P7R7mjFAeIai+e+5E='
  foreach ($known in $sha1, $sha256) {
    $kind = $known.Split('$')[0]
    Assert ((Test-PasswordHash 'test-pass' $known) -and -not (Test-PasswordHash 'test-pasS' $known)) "PowerShell checks a known $kind hash"
    Assert ([HashT]::VerifyHash('test-pass', $known) -and -not [HashT]::VerifyHash('test-pasS', $known)) "C# checks a known $kind hash"
  }
  $asyncSha1 = [PasswordKdf]::CheckAsync('test-pass', $sha1).GetAwaiter().GetResult()
  Assert ($asyncSha1.Valid -and [HashT]::VerifyHash('test-pass', $asyncSha1.UpgradeHash) -and $asyncSha1.UpgradeHash.StartsWith('pbkdf2-sha256$')) 'Async verifier upgrades PBKDF2-SHA1'
  [IO.File]::WriteAllText($pwFile, $sha1, [Text.Encoding]::ASCII)
  Assert (Test-PasswordHash 'test-pass' $sha1 -UpgradeLegacy) 'PowerShell accepts and migrates PBKDF2-SHA1'
  Assert ([HashT]::VerifyHash('test-pass', [IO.File]::ReadAllText($pwFile)) -and [IO.File]::ReadAllText($pwFile).StartsWith('pbkdf2-sha256$')) 'C# verifies the migrated PBKDF2-SHA1 hash'

  # the right kind with too few rounds, and small letters in a bare SHA-256
  $few = [HashT]::HashWithSalt('few', (New-Object byte[] 16), 100000); $small = (Get-LegacyHash 'abc').ToLowerInvariant()
  foreach ($pair in @('few', $few), @('abc', $small)) {
    Assert ((Test-PasswordHash $pair[0] $pair[1]) -and [HashT]::VerifyHash($pair[0], $pair[1])) "Both accept $($pair[1].Substring(0, 20))"
    $up = [PasswordKdf]::CheckAsync($pair[0], $pair[1]).GetAwaiter().GetResult(); Assert ($up.Valid -and $up.UpgradeHash.StartsWith('pbkdf2-sha256$600000$')) 'Async verifier upgrades it'
    [IO.File]::WriteAllText($pwFile, $pair[1], [Text.Encoding]::ASCII); $null = Test-PasswordHash $pair[0] $pair[1] -UpgradeLegacy; Assert ([IO.File]::ReadAllText($pwFile).StartsWith('pbkdf2-sha256$600000$')) 'PowerShell upgrades it'
  }
  Assert ([HashT]::Current($sha256) -and -not [HashT]::Current($few) -and -not [HashT]::Current($sha1) -and -not [HashT]::Current('')) 'C# knows which hashes to renew'

  $legacyPassword = 'existing legacy password'
  $legacy = Get-LegacyHash $legacyPassword
  Assert (Test-PasswordHash $legacyPassword $legacy) 'PowerShell verifies legacy SHA-256'
  Assert ([HashT]::VerifyHash($legacyPassword, $legacy)) 'C# verifies legacy SHA-256'
  $asyncLegacy = [PasswordKdf]::CheckAsync($legacyPassword, $legacy).GetAwaiter().GetResult()
  Assert ($asyncLegacy.Valid -and $asyncLegacy.UpgradeHash -and $asyncLegacy.UpgradeHash.StartsWith('pbkdf2-sha256$')) 'Async verifier accepts and upgrades legacy SHA-256'
  Assert ([HashT]::VerifyHash($legacyPassword, $asyncLegacy.UpgradeHash)) 'Settings verifies async-upgraded legacy hash'
  Assert (-not (Test-PasswordHash $legacyPassword 'pbkdf2-sha1$99999$YWFhYWFhYWFhYWFhYWFhYQ==$YWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWE=')) 'PowerShell rejects out-of-range iterations'
  Assert (-not [HashT]::VerifyHash($legacyPassword, 'pbkdf2-sha1$1000001$YWFhYWFhYWFhYWFhYWFhYQ==$YWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWFhYWE=')) 'C# rejects out-of-range iterations'
  [IO.File]::WriteAllText($pwFile, $legacy, [Text.Encoding]::ASCII)
  Assert (Test-PasswordHash $legacyPassword $legacy -UpgradeLegacy) 'PowerShell accepts and migrates legacy password'
  $migrated = [IO.File]::ReadAllText($pwFile)
  Assert ($migrated.StartsWith('pbkdf2-sha256$')) 'Legacy migration writes the new format'
  Assert ([HashT]::VerifyHash($legacyPassword, $migrated)) 'C# verifies migrated PowerShell hash'
} finally {
  Remove-Item -LiteralPath $pwFile -Force -ErrorAction SilentlyContinue
}
exit $failed
