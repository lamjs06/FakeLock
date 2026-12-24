# Draws the pictures of the welcome tour (wave-light.png, wave-dark.png, cover.png) and films the real island over them.
# Run by hand after a change to the island; the results are in the repo: powershell -STA -File installer\art.ps1
$ErrorActionPreference = 'Stop'; Add-Type -AssemblyName PresentationCore, PresentationFramework, WindowsBase
$d = "$PSScriptRoot\tour"; $tmp = "$PSScriptRoot\..\rust\target\film"; New-Item -ItemType Directory -Force $d, $tmp | Out-Null
function Draw($name, $w, $h, $k, $inner) {
  $e = [Windows.Markup.XamlReader]::Parse("<Grid xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' Width='$w' Height='$h' ClipToBounds='True'>$inner</Grid>")
  $e.Measure((New-Object Windows.Size $w, $h)); $e.Arrange((New-Object Windows.Rect 0, 0, $w, $h)); $e.UpdateLayout()
  $b = New-Object Windows.Media.Imaging.RenderTargetBitmap ($w * $k), ($h * $k), (96 * $k), (96 * $k), ([Windows.Media.PixelFormats]::Pbgra32); $b.Render($e)
  $p = New-Object Windows.Media.Imaging.PngBitmapEncoder; $p.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($b)); $s = [IO.File]::Create("$d\$name.png"); $p.Save($s); $s.Close()
}
function Grad($a, $b, $x, $y) { "<LinearGradientBrush StartPoint='0,0' EndPoint='$x,$y'><GradientStop Color='$a' Offset='0'/><GradientStop Color='$b' Offset='1'/></LinearGradientBrush>" }
function Wave($name, $a, $b, $c, $e, $o) {
  $sh = "<Path.Effect><DropShadowEffect Direction='90' ShadowDepth='8' BlurRadius='36' Opacity='$o'/></Path.Effect>"
  Draw $name 872 345 2 "<Rectangle><Rectangle.Fill>$(Grad $a $b 1 1)</Rectangle.Fill></Rectangle>
    <Path Data='M-60,166C190,62 335,240 537,157S783,42 932,94V420H-60Z'><Path.Fill>$(Grad $e $c 0.4 1)</Path.Fill>$sh</Path>
    <Path Data='M-60,268C212,178 369,314 581,240S805,178 932,199V420H-60Z'><Path.Fill>$(Grad $a $b 1 1)</Path.Fill>$sh</Path>"
}
Wave 'wave-light' '#FAFAFB' '#DCDDE1' '#C3C5CB' '#EFF0F2' 0.16
Wave 'wave-dark' '#3A3B3F' '#222326' '#141517' '#2E2F33' 0.4
Draw 'cover' 100 100 4 "<Rectangle><Rectangle.Fill>$(Grad '#E9DCCB' '#C99A7C' 0 1)</Rectangle.Fill></Rectangle><Ellipse Width='40' Height='40' Fill='#FFF6E8' Margin='0,0,0,8'/><Path Data='M0,66C20,58 38,58 56,66S86,64 100,62V100H0Z' Fill='#675549'/><Path Data='M0,80C24,72 40,72 60,80S88,80 100,78V100H0Z' Fill='#3A312C'/>"
$exe = "$PSScriptRoot\..\rust\target\release\fakelock.exe"; $env:FAKELOCK_TOUR = '1'
foreach ($n in 'light', 'dark') {
  $o = "$tmp\$n"; if (Test-Path $o) { Remove-Item $o -Recurse -Force }; $env:FAKELOCK_WALL = "$d\wave-$n.png"
  Start-Process $exe -ArgumentList '--shots', "`"$o`"", "`"$d\cover.png`"" -Wait -NoNewWindow
  & ffmpeg -loglevel error -y -framerate 60 -i "$o\i%03d.png" -vf 'scale=out_color_matrix=bt709:out_range=tv,format=yuv420p' -c:v libx264 -preset slow -crf 17 -profile:v high -colorspace bt709 -color_primaries bt709 -color_trc bt709 -movflags +faststart "$d\island-$n.mp4"
  & ffmpeg -loglevel error -y -i "$o\i110.png" -q:v 3 "$d\island-$n.jpg"
}
Get-ChildItem $d | % { "{0} {1:n0} KB" -f $_.Name, ($_.Length / 1KB) }
