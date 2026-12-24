# Compiles winl.cs on its own, then has another process push a lock-like window 38 px down (a menu bar's height):
# PinTop must keep it at the screen's top edge. (The px differ with display scaling, so only the direction is checked.)
# Needs a desktop. Run: powershell -NoProfile -STA -File tests\lock-window.ps1
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, System.Xaml
$refs = [regex]::Match([IO.File]::ReadAllText("$root\lock.ps1"), 'ReadAllText\(\$winlCs\)\) -ReferencedAssemblies ([^-\r\n]+)').Groups[1].Value.Trim() -split '\s*,\s*'
Add-Type -TypeDefinition ([IO.File]::ReadAllText("$root\winl.cs")) -ReferencedAssemblies $refs
Add-Type -Namespace T -Name Native -MemberDefinition '[StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Right, B; } [DllImport("user32.dll")] public static extern bool GetWindowRect(System.IntPtr h, out R r);'

$failed = 0
function Assert([bool]$condition, [string]$name) { if ($condition) { Write-Host "ok   $name" } else { Write-Host "FAIL $name"; $script:failed++ } }
function Push-FromOutside([IntPtr]$h) {
  $code = "Add-Type -Namespace P -Name N -MemberDefinition '[DllImport(""user32.dll"")] public static extern bool SetWindowPos(System.IntPtr h, System.IntPtr a, int x, int y, int cx, int cy, uint f);'; [void][P.N]::SetWindowPos([IntPtr]$h, [IntPtr]::Zero, 1, 38, 0, 0, 0x15)"
  $p = Start-Process powershell.exe -WindowStyle Hidden -PassThru -ArgumentList '-NoProfile', '-EncodedCommand', ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($code)))
  while (-not $p.HasExited) { [Windows.Threading.Dispatcher]::CurrentDispatcher.Invoke([Action]{ }, [Windows.Threading.DispatcherPriority]::ApplicationIdle); Start-Sleep -Milliseconds 20 }
}
function Get-Top([IntPtr]$h) { $r = New-Object T.Native+R; [void][T.Native]::GetWindowRect($h, [ref]$r); $r.T }

foreach ($pin in $false, $true) {
  $w = New-Object Windows.Window -Property @{ WindowStyle = 'None'; ResizeMode = 'NoResize'; AllowsTransparency = $true; Background = [Windows.Media.Brushes]::Transparent; ShowInTaskbar = $false; ShowActivated = $false; Left = 0; Top = 0; Width = 400; Height = 300 }
  $w.Show(); $h = (New-Object Windows.Interop.WindowInteropHelper $w).Handle
  if ($pin) { [PinTop]::Attach($h) }
  Push-FromOutside $h
  if ($pin) { Assert ((Get-Top $h) -eq 0) 'PinTop keeps the window at the top edge'; Assert ([PinTop]::Blocked -match '^1,[1-9]') "blocked push is reported: $([PinTop]::Blocked)" }
  else { Assert ((Get-Top $h) -gt 0) 'without PinTop the push does move it (the test is real)' }
  $w.Close()
}
Write-Host "info FullScreen=$([WinWindow]::FullScreen()) front=$([WinWindow]::FgProcess())"
exit $failed
