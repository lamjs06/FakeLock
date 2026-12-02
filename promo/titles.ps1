# Title cards for the promo: white text on black, 1920x1080, Segoe UI (light + bold word, Apple-reveal style)
Add-Type -AssemblyName System.Drawing
function New-Card([string]$file, [string]$a, [string]$b, [float]$size, [string]$sub = '') {
  $bmp = New-Object Drawing.Bitmap 1920, 1080; $g = [Drawing.Graphics]::FromImage($bmp)
  $g.TextRenderingHint = 'AntiAliasGridFit'; $g.Clear([Drawing.Color]::Black)
  $fa = New-Object Drawing.Font 'Segoe UI Light', $size, ([Drawing.FontStyle]::Regular), ([Drawing.GraphicsUnit]::Pixel)
  $fb = New-Object Drawing.Font 'Segoe UI Semibold', $size, ([Drawing.FontStyle]::Regular), ([Drawing.GraphicsUnit]::Pixel)
  $fmt = [Drawing.StringFormat]::GenericTypographic.Clone(); $fmt.FormatFlags = $fmt.FormatFlags -bor [Drawing.StringFormatFlags]::MeasureTrailingSpaces
  $wa = $g.MeasureString($a, $fa, 2000, $fmt).Width; $wb = $g.MeasureString($b, $fb, 2000, $fmt).Width
  $x = (1920 - $wa - $wb) / 2; $y = 540 - $size * 0.66 - $(if ($sub) { 30 } else { 0 })
  $g.DrawString($a, $fa, [Drawing.Brushes]::White, $x, $y, $fmt); $g.DrawString($b, $fb, [Drawing.Brushes]::White, $x + $wa, $y, $fmt)
  if ($sub) {
    $fs = New-Object Drawing.Font 'Segoe UI', 34, ([Drawing.FontStyle]::Regular), ([Drawing.GraphicsUnit]::Pixel)
    $ws = $g.MeasureString($sub, $fs, 2000, $fmt).Width
    $g.DrawString($sub, $fs, (New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(150, 150, 155))), (1920 - $ws) / 2, $y + $size * 1.35, $fmt)
  }
  $bmp.Save($file, [Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $bmp.Dispose()
}
$d = $PSScriptRoot
New-Card "$d\t-intro.png" 'Fake' 'Lock' 150 'The Dynamic Island, on Windows.'
New-Card "$d\t-power.png" 'Power ' 'modes' 90
New-Card "$d\t-status.png" 'Always ' 'in the loop' 90
New-Card "$d\t-media.png" 'Music & ' 'sharing' 90
New-Card "$d\t-privacy.png" 'Privacy, ' 'visible' 90
New-Card "$d\t-outro.png" 'Fake' 'Lock' 150
