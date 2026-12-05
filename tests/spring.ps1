# Checks lock.ps1's per-frame spring (Step-Spring, Get-Rubber) without starting the lock screen:
#   powershell -ExecutionPolicy Bypass -File .\tests\spring.ps1 [path\to\lock.ps1]
# The functions are pulled out of lock.ps1 by the parser, so this tests the shipped code.
param([string]$Lock = (Join-Path (Split-Path $PSScriptRoot -Parent) 'lock.ps1'))
$ast = [Management.Automation.Language.Parser]::ParseFile($Lock, [ref]$null, [ref]$null)
foreach ($n in 'Step-Spring', 'Get-Rubber', 'Get-Stretch') {
  $fn = $ast.Find({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] -and $a.Name -eq $n }, $true)
  if (-not $fn) { Write-Host "FAIL $n not found"; exit 1 }; Invoke-Expression $fn.Extent.Text
}
$script:motion = $true; $fail = 0
function Check($ok, $what) { if ($ok) { Write-Host "ok   $what" } else { Write-Host "FAIL $what"; $script:fail++ } }
function Run($hz, $x, $v, $to, $w, $sec) { $dt = 1.0 / $hz; $max = $x; for ($i = 0; $i -lt [int]($sec * $hz); $i++) { $x, $v = Step-Spring $x $v $to $w $dt; $max = [math]::Max($max, $x) }; @($x, $v, $max) }

# same motion at any refresh rate (exact solution): 0.25 s at 60 Hz vs 144 Hz (both land on a frame at 0.25 s)
$a = Run 60 0 0 1 18 0.25; $b = Run 144 0 0 1 18 0.25
Check ([math]::Abs($a[0] - $b[0]) -lt 1e-9) "60 Hz and 144 Hz agree ($([math]::Round($a[0],4)) vs $([math]::Round($b[0],4)))"
# damping ratio 1 from rest: never passes the target, and settles
$r = Run 60 0 0 1 18 1.0
Check ($r[2] -le 1.0 + 1e-9) "no overshoot from rest (max $([math]::Round($r[2],6)))"
Check ([math]::Abs($r[0] - 1) -lt 1e-3) "settles within 1 s"
# a flick toward the target carries its speed: further along after 50 ms than from rest
$f = Run 60 0 20 1 18 0.05; $s = Run 60 0 0 1 18 0.05
Check ($f[0] -gt $s[0]) "release velocity carries ($([math]::Round($f[0],3)) > $([math]::Round($s[0],3)))"
# pushed past an edge and let go there, still moving outward: goes a little further, then comes back to the edge
$e = Run 60 1.3 3 1 18 1.0
Check ($e[2] -gt 1.3 -and [math]::Abs($e[0] - 1) -lt 1e-3) "rebounds to the edge (peak $([math]::Round($e[2],3)))"
# rubber band: follows at first, stiffens, never past its size, same both ways
Check ((Get-Rubber 0.1 1) -gt 0.05 -and (Get-Rubber 100 1) -lt 1 -and (Get-Rubber 2 1) -lt 2 * (Get-Rubber 1 1) -and (Get-Rubber -1 1) -eq -(Get-Rubber 1 1)) 'rubber band shape'
# timer ruler (200 px wide, 6.27 px a minute): a hard 6000 px/s flick from 176 into the 180 end. The raw spring
# runs well past the end; drawn through Get-Stretch it stays inside a third of the ruler, then settles on the end
$W = 200; $PX = 6.27; $lo = $W / 2 - 180 * $PX; $hi = $W / 2 - $PX; $p = $W / 2 - 176 * $PX; $v = -6000.0; $rawOver = 0; $drawOver = 0
for ($i = 0; $i -lt 60; $i++) { $p, $v = Step-Spring $p $v $lo 14 (1.0 / 60); $rawOver = [math]::Max($rawOver, $lo - $p); $drawOver = [math]::Max($drawOver, $lo - (Get-Stretch $p $lo $hi ($W / 3))) }
Check ($rawOver -gt $W / 2 -and $drawOver -gt 1 -and $drawOver -lt $W / 3 -and [math]::Abs((Get-Stretch $p $lo $hi ($W / 3)) - $lo) -lt 0.5) "hard flick bounce capped (raw $([math]::Round($rawOver)) px, drawn $([math]::Round($drawOver)) px)"
Check ((Get-Stretch 5 0 10 3) -eq 5) 'stretch: inside is unchanged'
# animations off: lands on the target at once
$script:motion = $false; $x, $v = Step-Spring 0 5 1 18 0.016
Check ($x -eq 1 -and $v -eq 0) 'no motion: jumps to target'
exit $fail
