# Password box and lock card glass: runs lock.ps1's own code in an off-screen window (the real lock never shows) and checks that
# Liquid Glass turns the refraction shader on, that the other styles leave it off, and that it reads no empty pixels.
# Run: powershell -NoProfile -STA -ExecutionPolicy Bypass -File tests\box-glass.ps1 [-Out <folder for PNGs>] [-Wallpaper <picture>]
param([string]$Out, [string]$Wallpaper, [string]$Font = 'Display', [string]$Lock = (Join-Path (Split-Path $PSScriptRoot -Parent) 'lock.ps1'))
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, System.Xaml
$src = [IO.File]::ReadAllText($Lock)
$refs = [regex]::Match($src, 'ReadAllText\(\$winlCs\)\) -ReferencedAssemblies ([^-\r\n]+)').Groups[1].Value.Trim() -split '\s*,\s*'
Add-Type -TypeDefinition ([IO.File]::ReadAllText("$root\winl.cs")) -ReferencedAssemblies $refs
$failed = 0
function Assert([bool]$condition, [string]$name) { if ($condition) { Write-Host "ok   $name" } else { Write-Host "FAIL $name"; $script:failed++ } }
function Write-Log($m) { Write-Host "log  $m" }
function Write-LogOnce($key, $m) { Write-Log $m }
function On([string]$k) { $false }

[xml]$xaml = [regex]::Match($src, "(?s)\[xml\]\`$xaml = @'\r?\n(.*?)\r?\n'@").Groups[1].Value
[xml]$vidXaml = [regex]::Match($src, "(?s)\[xml\]\`$vidXaml = @'\r?\n(.*?)\r?\n'@").Groups[1].Value
$win = [Windows.Markup.XamlReader]::Load((New-Object System.Xml.XmlNodeReader $xaml))
$f = { param($n) $win.FindName($n) }
$W = 1280; $H = 800
$win.WindowState = 'Normal'; $win.WindowStartupLocation = 'Manual'; $win.ShowActivated = $false; $win.Topmost = $false
$win.Left = -20000; $win.Top = 0; $win.Width = $W; $win.Height = $H
if ($Wallpaper) { $bmp = New-Object Windows.Media.Imaging.BitmapImage (New-Object Uri $Wallpaper) }
else {   # diagonal stripes: a bend shows as a kink
  $dv = New-Object Windows.Media.DrawingVisual; $dc = $dv.RenderOpen(); $dc.DrawRectangle([Windows.Media.Brushes]::SteelBlue, $null, (New-Object Windows.Rect 0, 0, $W, $H))
  $pen = New-Object Windows.Media.Pen ([Windows.Media.Brushes]::Gold), 7
  for ($x = -$H; $x -lt $W; $x += 24) { $dc.DrawLine($pen, (New-Object Windows.Point $x, 0), (New-Object Windows.Point ($x + $H), $H)) }
  $dc.Close(); $bmp = New-Object Windows.Media.Imaging.RenderTargetBitmap $W, $H, 96, 96, ([Windows.Media.PixelFormats]::Pbgra32); $bmp.Render($dv)
}
(& $f Bg).Source = $bmp
$style = @{ font = 'Rounded'; weight = 'SemiBold'; color = 'Glass'; box = 'Frosted' }
# the real code: fonts / colours / box / Set-Style, then the live-video twin
$a = $src.IndexOf('$fonts = [ordered]'); $b = $src.IndexOf('# Sync-Settings:')
. ([scriptblock]::Create($src.Substring($a, $b - $a)))
$ast = [Management.Automation.Language.Parser]::ParseInput($src, [ref]$null, [ref]$null)
$nearClear = [Windows.Media.Brushes]::Transparent; $vidWin = $null; $vGlass = $null
foreach ($n in 'Ensure-VidWin', 'Set-VGlass', 'New-Brush', 'New-LkCard', 'Add-LkGlass', 'New-LkText') {
  . ([scriptblock]::Create($ast.Find({ param($x) $x -is [Management.Automation.Language.FunctionDefinitionAst] -and $x.Name -eq $n }.GetNewClosure(), $true).Extent.Text)) }
foreach ($c in $win.Content.Children) { if ($c.Name -notin 'Shade', 'BgHost', 'Bottom') { $c.Visibility = 'Collapsed' } }   # the notch has no size yet and would cover the box
(& $f Bottom).Margin = '0,0,0,300'
$win.Show()
function Wait-Layout { $win.UpdateLayout(); $win.Dispatcher.Invoke([Action]{ }, [Windows.Threading.DispatcherPriority]::ApplicationIdle) }
# the box with a margin round it, at 4x, straight from the window
function Get-Shot([string]$name, $el = $null) {
  if ($el) { $box = $el }; Wait-Layout; $s = 4; $m = 20; $pt = $box.TransformToVisual($win.Content).Transform((New-Object Windows.Point 0, 0))
  $rtb = New-Object Windows.Media.Imaging.RenderTargetBitmap ($W * $s), ($H * $s), (96 * $s), (96 * $s), ([Windows.Media.PixelFormats]::Pbgra32); $rtb.Render($win.Content)
  $cw = [int](($box.ActualWidth + 2 * $m) * $s); $ch = [int](($box.ActualHeight + 2 * $m) * $s)
  $crop = New-Object Windows.Media.Imaging.CroppedBitmap $rtb, (New-Object Windows.Int32Rect ([int](($pt.X - $m) * $s)), ([int](($pt.Y - $m) * $s)), $cw, $ch)
  if ($Out) { $enc = New-Object Windows.Media.Imaging.PngBitmapEncoder; $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($crop)); $fs = [IO.File]::Create((Join-Path $Out "$name.png")); $enc.Save($fs); $fs.Close() }
  $px = New-Object byte[] ($cw * $ch * 4); $crop.CopyPixels($px, $cw * 4, 0); , $px
}
function Set-Box([string]$b) { $script:style.box = $b; Set-Style }

$frost = Get-Shot 'frosted'; $lens = & $f BoxLens; $blur = & $f BoxBlur
if ($lens) {
  Assert ($null -eq $lens.Effect -and $blur.Effect.Radius -eq 22) 'Frosted: plain blur, no shader'
  Set-Box 'Liquid Glass'; $glass = Get-Shot 'liquid-glass'
  Assert ($lens.Effect -is [FakeLockFx.GlassFx]) 'Liquid Glass: shader on'
  $geo = $lens.Effect.Geo
  Assert ($geo.X -eq $lens.ActualWidth -and $geo.Y -eq $lens.ActualHeight -and $geo.X -eq $box.ActualWidth + 2 * $geo.Z) "shader geometry matches the layer: $geo"
  Assert ($lens.Effect.Opt.Y * (1 + $lens.Effect.Opt.W) + $blur.Effect.Radius -le $geo.Z) 'the bend and blur stay inside the copied patch'
  $diff = 0; for ($i = 0; $i -lt $glass.Length; $i += 4) { if ([math]::Abs($glass[$i] - $frost[$i]) -gt 8) { $diff++ } }
  Assert ($diff -gt 1000) "Liquid Glass looks different from Frosted ($diff px)"
  Ensure-VidWin; Set-VGlass
  Assert ($vidWin.FindName('VLens').Effect -is [FakeLockFx.GlassFx]) 'live video box: shader on'
  Set-Box 'Dark'; [void](Get-Shot 'dark'); Assert ($blur.Visibility -eq 'Collapsed' -and $null -eq $lens.Effect) 'Dark: no glass'
  Set-Box 'Frosted'; $again = Get-Shot 'frosted-again'
  Assert ($null -eq $vidWin.FindName('VLens').Effect) 'live video box follows the style back'
  Assert ([Convert]::ToBase64String($again) -eq [Convert]::ToBase64String($frost)) 'back to Frosted: same pixels as before'
}
# a lock card, with the text sizes and colours the real ones use
$lkS = 1; $actTextFont = New-Object Windows.Media.FontFamily 'SF Pro Text, Segoe UI'
$c = New-LkCard 120; $sp = New-Object Windows.Controls.StackPanel; $c.Child = $sp
foreach ($x in @('Claude Code', 13, '#D9FFFFFF'), @('4:12', 30, '#FF9F0A'), @('working for', 12, '#D9FFFFFF'), @('Editing lock.ps1', 14, '#E6FFFFFF')) { [void]$sp.Children.Add((New-LkText $x[0] $x[1] $x[2])) }
$g = Add-LkGlass $c; $g.VerticalAlignment = 'Top'; $g.Margin = '0,120,0,0'; [void]$win.Content.Children.Add($g)
[void](Get-Shot 'card' $g); $hold = $g.Children[0]
if ($lens) { Assert ($hold.Effect -is [FakeLockFx.GlassFx] -and $hold.Effect.Geo.X -eq $hold.ActualWidth -and $hold.Effect.Opt.Y * 1.25 + 4 -le $hold.Effect.Geo.Z) 'lock card: shader on and lined up' }
# the glass clock: every digit, bevelled
(& $f Top).Visibility = 'Visible'; (& $f Top).Margin = '0,60,0,0'; $g.Visibility = 'Collapsed'; $tt = & $f TimeText; $tt.FontSize = 135; $style.font = $Font; $style.weight = 'Bold'; $style.color = 'Liquid Glass'
foreach ($x in '12:21', '03:45', '16:37', '08:59') {
  $tt.Text = $x; Set-Style; Wait-Layout; [void](Get-Shot "clock-$($x -replace ':')" (& $f ClockBox))
  if ($lens) { Assert ((& $f ClockRim).Source -and -not (& $f ClockGlass).Clip.Bounds.IsEmpty -and (& $f ClockRim).Width -eq (& $f ClockBox).ActualWidth) "clock $x drawn" } }
$win.Close(); if ($vidWin) { $vidWin.Close() }
exit $failed
