# Checks that lock.ps1 (unlock) and FakeLock.exe Settings (installer/Settings.cs) hash a password the same way.
# If they drift apart, one of them rejects the right password. Prints ok / FAIL; exit code = failures.
#   powershell -ExecutionPolicy Bypass -File .\tests\hash.ps1
$root = Split-Path $PSScriptRoot -Parent
$ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $root 'lock.ps1'), [ref]$null, [ref]$null)
$fn = $ast.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Get-Hash' }, $true)
Invoke-Expression $fn.Extent.Text
$cs = [IO.File]::ReadAllText((Join-Path $root 'installer\Settings.cs'))
$m = [regex]::Match($cs, 'public static string Hash\(string s\)\s*\{(?>[^{}]+|\{(?<d>)|\}(?<-d>))*\}')
Add-Type -TypeDefinition "using System; using System.Text; using System.Security.Cryptography; public static class HashT { $($m.Value) }"
$failed = 0
foreach ($pw in 'a', 'pass word', 'pässwörd', '密码123', ' trailing ') {
  $ok = (Get-Hash $pw) -eq [HashT]::Hash($pw)
  if (-not $ok) { $failed++ }
  Write-Host ("{0,-4} {1}" -f $(if ($ok) { 'ok' } else { 'FAIL' }), $pw)
}
exit $failed
