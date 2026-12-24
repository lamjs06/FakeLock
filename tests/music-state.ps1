$root = Split-Path $PSScriptRoot -Parent
$parseErrors = $null
$ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $root 'lock.ps1'), [ref]$null, [ref]$parseErrors)
if ($parseErrors.Count) { throw "lock.ps1 has PowerShell parse errors: $($parseErrors -join '; ')" }
$function = $ast.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Set-MusicActivityHidden' }, $true)
if (-not $function) { throw 'Missing Set-MusicActivityHidden' }
Invoke-Expression $function.Extent.Text

$source = [IO.File]::ReadAllText((Join-Path $root 'lock.ps1'))
if ($source -notmatch '\$script:muMode\s*=\s*0;\s*\$script:muActOff\s*=\s*\$false') {
  throw 'muActOff must be initialized beside muMode'
}
$callSites = @{
  'Unlock' = '\$false'
  'Show-Lock' = '\$true'
  'Set-MusicMode' = '\$true'
  'Complete-MusicClose' = '\$false'
}
foreach ($name in $callSites.Keys) {
  $caller = $ast.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $name }, $true)
  if (-not $caller -or $caller.Extent.Text -notmatch ('Set-MusicActivityHidden\s+' + $callSites[$name])) {
    throw "$name must update music activity visibility through Set-MusicActivityHidden"
  }
}

$failed = 0
function Assert([bool]$condition, [string]$name) {
  if ($condition) { Write-Host "ok   $name" }
  else { Write-Host "FAIL $name"; $script:failed++ }
}
$script:muActOff = $false
$actWin = [pscustomobject]@{ Opacity = 1.0 }
Set-MusicActivityHidden $true
Assert ($script:muActOff -and $actWin.Opacity -eq 0) 'hides activity while music view is open'
Set-MusicActivityHidden $false
Assert (-not $script:muActOff -and $actWin.Opacity -eq 1) 'restores activity after music view closes'
Set-MusicActivityHidden $false
Assert (-not $script:muActOff -and $actWin.Opacity -eq 1) 'restoration is idempotent'
exit $failed
