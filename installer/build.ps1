# Builds dist\FakeLock.exe: the one file people download from GitHub Releases.
#   powershell -ExecutionPolicy Bypass -File .\installer\build.ps1 [-Version 1.0.0]
# Uses only what ships with Windows (.NET Framework csc + System.Drawing).
param([string]$Version = '1.0.0')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.IO.Compression, System.IO.Compression.FileSystem
$repo = Split-Path $PSScriptRoot -Parent
$obj = Join-Path $PSScriptRoot 'obj'; $dist = Join-Path $repo 'dist'
Remove-Item $obj -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $obj, $dist | Out-Null

# ---- icon: black rounded square, Dynamic-Island pill, white padlock ----
function New-IconPng([int]$s) {
  $bmp = New-Object Drawing.Bitmap $s, $s; $g = [Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = 'AntiAlias'; $g.TextRenderingHint = 'AntiAliasGridFit'
  $r = $s * 0.22; $p = New-Object Drawing.Drawing2D.GraphicsPath
  $p.AddArc(0, 0, 2 * $r, 2 * $r, 180, 90); $p.AddArc($s - 2 * $r - 1, 0, 2 * $r, 2 * $r, 270, 90)
  $p.AddArc($s - 2 * $r - 1, $s - 2 * $r - 1, 2 * $r, 2 * $r, 0, 90); $p.AddArc(0, $s - 2 * $r - 1, 2 * $r, 2 * $r, 90, 90); $p.CloseFigure()
  $bg = New-Object Drawing.Drawing2D.LinearGradientBrush (New-Object Drawing.Point 0, 0), (New-Object Drawing.Point 0, $s), ([Drawing.Color]::FromArgb(255, 58, 58, 66)), ([Drawing.Color]::FromArgb(255, 10, 10, 14))
  $g.FillPath($bg, $p)
  if ($s -ge 32) {   # island pill
    $pw = $s * 0.36; $ph = $s * 0.1; $px = ($s - $pw) / 2; $py = $s * 0.12; $pp = New-Object Drawing.Drawing2D.GraphicsPath
    $pp.AddArc($px, $py, $ph, $ph, 90, 180); $pp.AddArc($px + $pw - $ph, $py, $ph, $ph, 270, 180); $pp.CloseFigure(); $g.FillPath([Drawing.Brushes]::Black, $pp)
  }
  $font = New-Object Drawing.Font 'Segoe MDL2 Assets', ($s * 0.42), ([Drawing.GraphicsUnit]::Pixel)
  $sf = New-Object Drawing.StringFormat; $sf.Alignment = 'Center'; $sf.LineAlignment = 'Center'
  $g.DrawString([string][char]0xE72E, $font, [Drawing.Brushes]::White, (New-Object Drawing.RectangleF 0, ($s * 0.08), $s, $s), $sf)
  $g.Dispose(); $ms = New-Object IO.MemoryStream; $bmp.Save($ms, [Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose(); , $ms.ToArray()
}
$sizes = 16, 32, 48, 256; $pngs = foreach ($s in $sizes) { , (New-IconPng $s) }
[IO.File]::WriteAllBytes("$obj\icon.png", $pngs[-1])
$ico = New-Object IO.MemoryStream; $w = New-Object IO.BinaryWriter $ico   # ICO with PNG entries (Vista+)
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count); $off = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
  $d = [byte]($sizes[$i] % 256); $w.Write($d); $w.Write($d); $w.Write([byte]0); $w.Write([byte]0)
  $w.Write([uint16]1); $w.Write([uint16]32); $w.Write([uint32]$pngs[$i].Length); $w.Write([uint32]$off); $off += $pngs[$i].Length
}
foreach ($b in $pngs) { $w.Write($b) }; $w.Flush(); [IO.File]::WriteAllBytes("$obj\icon.ico", $ico.ToArray())

# ---- app.zip: only the files the app needs (never user data) ----
$stamp = Get-Date -Format 'yyyyMMddHHmm'
Set-Content "$obj\version.txt" "$Version+$stamp" -NoNewline -Encoding ASCII
$files = @('lock.ps1', 'winl.cs', 'facecam.cs','launcher.vbs', 'record-toggle.vbs', 'buds.png', 'LICENSE', 'agents\chime.wav', 'agents\timer-alert.wav', 'agents\claude-statusline.sh', 'tick.wav',
           'models\face_detection_yunet_2023mar.onnx', 'models\face_recognition_sface_2021dec.onnx', 'models\README.md') +
         @(Get-ChildItem "$repo\buds3d" -File | ForEach-Object { "buds3d\$($_.Name)" })
$zipPath = "$obj\app.zip"; $zip = [IO.Compression.ZipFile]::Open($zipPath, 'Create')
try {
  foreach ($f in $files) { [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, (Join-Path $repo $f), ($f -replace '\\', '/')) }
  foreach ($f in 'icon.png', 'icon.ico', 'version.txt') { [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, "$obj\$f", $f) }
} finally { $zip.Dispose() }

# ---- compile ----
$fw = [Runtime.InteropServices.RuntimeEnvironment]::GetRuntimeDirectory()
$out = & "$fw\csc.exe" /nologo /target:winexe /optimize "/out:$dist\FakeLock.exe" "/win32icon:$obj\icon.ico" `
  "/resource:$zipPath,app.zip" "/resource:$obj\version.txt,version.txt" `
  "/resource:$PSScriptRoot\Settings.xaml,Settings.xaml" "/resource:$obj\icon.png,icon.png" "/win32manifest:$PSScriptRoot\app.manifest" "/lib:$fw\WPF" `
  /r:System.Windows.Forms.dll /r:System.Management.dll /r:System.IO.Compression.dll /r:System.Web.Extensions.dll `
  /r:PresentationFramework.dll /r:PresentationCore.dll /r:WindowsBase.dll /r:System.Xaml.dll /r:System.Xml.dll `
  "$PSScriptRoot\FakeLock.cs" "$PSScriptRoot\Settings.cs"
if ($LASTEXITCODE) { throw "csc failed:`n$out" }
$exe = Get-Item "$dist\FakeLock.exe"
Copy-Item $exe.FullName (Join-Path $repo 'FakeLock.exe') -Force   # dev copy next to lock.ps1 (gitignored)
"Built $($exe.FullName) ($([math]::Round($exe.Length / 1MB, 1)) MB), version $Version+$stamp"
