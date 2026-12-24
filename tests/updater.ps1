# The updater must require and match GitHub's published SHA-256 digest before running an asset.
$root = Split-Path $PSScriptRoot -Parent
$source = [IO.File]::ReadAllText((Join-Path $root 'installer\Settings.cs'))
$names = 'IsValidSha256Digest', 'VerifyUpdateDigest'
$methods = @()
foreach ($name in $names) {
  $pattern = '(?:(?:public|private|internal)\s+)?static [^{;]+\b' + $name + '\s*\([^{}]*\)\s*\{(?>[^{}]+|\{(?<d>)|\}(?<-d>))*(?(d)(?!))\}'
  $match = [regex]::Match($source, $pattern)
  if (-not $match.Success) { throw "Missing updater verification method: $name" }
  $methods += $match.Value
}
Add-Type -TypeDefinition @"
using System;
using System.IO;
using System.Security.Cryptography;
using System.Text.RegularExpressions;
public static class UpdateHashT {
$($methods -join "`n")
}
"@

$failed = 0
function Assert([bool]$condition, [string]$name) {
  if ($condition) { Write-Host "ok   $name" }
  else { Write-Host "FAIL $name"; $script:failed++ }
}
$path = Join-Path ([IO.Path]::GetTempPath()) ('fakelock-update-' + [Guid]::NewGuid().ToString('N') + '.bin')
try {
  $bytes = [Text.Encoding]::UTF8.GetBytes('FakeLock updater test payload')
  [IO.File]::WriteAllBytes($path, $bytes)
  $sha = [Security.Cryptography.SHA256]::Create()
  try { $digest = 'sha256:' + [BitConverter]::ToString($sha.ComputeHash($bytes)).Replace('-', '').ToLowerInvariant() }
  finally { $sha.Dispose() }

  Assert ([UpdateHashT]::IsValidSha256Digest($digest)) 'accepts a SHA-256 digest'
  Assert ([UpdateHashT]::IsValidSha256Digest($digest.ToUpperInvariant())) 'accepts case-insensitive digest hex'
  Assert (-not [UpdateHashT]::IsValidSha256Digest($null)) 'rejects a missing digest'
  Assert (-not [UpdateHashT]::IsValidSha256Digest('sha256:xyz')) 'rejects malformed digest data'
  Assert (-not [UpdateHashT]::IsValidSha256Digest($digest + "`n")) 'rejects trailing data'
  Assert ([UpdateHashT]::VerifyUpdateDigest($path, $digest)) 'accepts matching downloaded bytes'
  Assert (-not [UpdateHashT]::VerifyUpdateDigest($path, $null)) 'fails closed when digest is missing'
  Assert (-not [UpdateHashT]::VerifyUpdateDigest($path, ('sha256:' + ('0' * 64)))) 'rejects a checksum mismatch'
} finally {
  Remove-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
}
exit $failed
