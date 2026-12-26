# Builds dist\PlayIsland.exe: the one file people download from GitHub Releases.
#   powershell -ExecutionPolicy Bypass -File .\installer\build.ps1 [-Version 2.1.0]
# Uses only what ships with Windows (.NET Framework csc + System.Drawing).
param([string]$Version)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.IO.Compression, System.IO.Compression.FileSystem
$repo = Split-Path $PSScriptRoot -Parent
# rust\Cargo.toml is the one place for the version
if (-not $Version) { $Version = [regex]::Match([IO.File]::ReadAllText("$repo\rust\Cargo.toml"), '(?m)^version = "([^"]+)"').Groups[1].Value }
$obj = Join-Path $PSScriptRoot 'obj'; $dist = Join-Path $repo 'dist'
Remove-Item $obj -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $obj, $dist | Out-Null

# ---- icon: a black island with white sound bars on white ----
function New-IconPng([int]$s) {
  $big = New-Object Drawing.Bitmap 1024, 1024; $g = [Drawing.Graphics]::FromImage($big); $g.SmoothingMode = 'AntiAlias'; $g.PixelOffsetMode = 'HighQuality'
  $c = { param($a, $h) [Drawing.Color]::FromArgb($a, [Drawing.ColorTranslator]::FromHtml($h)) }
  $fade = { param($a, $b) $q = New-Object Drawing.Drawing2D.LinearGradientBrush (New-Object Drawing.Point 0, 0), (New-Object Drawing.Point 0, 1024), $a, $b; $q.WrapMode = 'TileFlipXY'; $q }
  $pill = { param($x, $y, $w, $h, $brush) $q = New-Object Drawing.Drawing2D.GraphicsPath; $d = [Math]::Min($w, $h); $q.AddArc($x, $y, $d, $d, 180, 90); $q.AddArc($x + $w - $d, $y, $d, $d, 270, 90); $q.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90); $q.AddArc($x, $y + $h - $d, $d, $d, 90, 90); $q.CloseFigure(); $g.FillPath($brush, $q) }
  $p = New-Object Drawing.Drawing2D.GraphicsPath
  $p.AddBezier(512, 4, 150, 4, 4, 150, 4, 512); $p.AddBezier(4, 512, 4, 874, 150, 1020, 512, 1020); $p.AddBezier(512, 1020, 874, 1020, 1020, 874, 1020, 512); $p.AddBezier(1020, 512, 1020, 150, 874, 4, 512, 4); $p.CloseFigure()
  $g.FillPath((& $fade (& $c 255 '#FFFFFF') (& $c 255 '#E4E5E8')), $p); $g.SetClip($p)
  $black = New-Object Drawing.SolidBrush (& $c 255 '#0A0A0B'); $white = [Drawing.Brushes]::White
  if ($s -ge 48) {
    foreach ($k in 1..24) { & $pill (172 - 2 * $k) (412 - 2 * $k) (680 + 4 * $k) (268 + 4 * $k) (New-Object Drawing.SolidBrush (& $c 3 '#000000')) }   # soft shadow
    & $pill 172 378 680 268 $black; & $pill 404 474 36 76 $white; & $pill 464 438 36 148 $white; & $pill 524 456 36 112 $white; & $pill 584 482 36 60 $white
  } else {   # too small for detail: a bigger island, fewer and thicker bars
    & $pill 104 328 816 368 $black; & $pill 352 448 80 128 $white; & $pill 472 400 80 224 $white; & $pill 592 448 80 128 $white
  }
  $g.ResetClip(); $g.DrawPath((New-Object Drawing.Pen (& $c 46 '#000000'), 8), $p); $g.Dispose()   # a thin edge, so white shows on white
  $bmp = New-Object Drawing.Bitmap $s, $s; $g = [Drawing.Graphics]::FromImage($bmp); $g.InterpolationMode = 'HighQualityBicubic'; $g.PixelOffsetMode = 'HighQuality'; $g.DrawImage($big, 0, 0, $s, $s); $g.Dispose(); $big.Dispose()
  $ms = New-Object IO.MemoryStream; $bmp.Save($ms, [Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose(); , $ms.ToArray()
}
$sizes = 16, 24, 32, 48, 64, 256; $pngs = foreach ($s in $sizes) { , (New-IconPng $s) }
[IO.File]::WriteAllBytes("$obj\icon.png", (New-IconPng 512))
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
$files = @('lock.ps1', 'winl.cs', 'facecam.cs','launcher.vbs', 'record-toggle.vbs', 'buds.png', 'LICENSE', 'rust\fonts\LICENSES.txt', 'agents\chime.wav', 'agents\timer-alert.wav', 'agents\agent-usage.ps1', 'tick.wav',
           'models\face_detection_yunet_2023mar.onnx', 'models\face_recognition_sface_2021dec.onnx', 'models\README.md')
# ---- the Rust app and the Face ID helper ----
# Rust writes the full paths of its libraries into the exe, and with them the name of your user folder. This cuts that part off
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
Push-Location "$repo\rust"; try { cargo build --release --locked --config "target.x86_64-pc-windows-msvc.rustflags=['--remap-path-prefix=$cargo=cargo']"; if ($LASTEXITCODE) { throw 'cargo build failed' } } finally { Pop-Location }
& "$repo\rust\face\build.ps1" -Out "$obj\face"
$zipPath = "$obj\app.zip"; $zip = [IO.Compression.ZipFile]::Open($zipPath, 'Create')
try {
  foreach ($p in @("$repo\rust\target\release\fakelock.exe", 'FakeLockR.exe'), @("$obj\face\FaceHelper.exe", 'FaceHelper.exe'), @("$obj\face\FaceCam.dll", 'FaceCam.dll')) { [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $p[0], $p[1]) }
  foreach ($f in $files) { [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, (Join-Path $repo $f), ($f -replace '\\', '/')) }
  foreach ($f in 'icon.png', 'icon.ico', 'version.txt') { [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, "$obj\$f", $f) }
} finally { $zip.Dispose() }

# ---- the lens shader, with the compiler that ships with Windows ----
Add-Type -Name D3D -Namespace FL -MemberDefinition '[DllImport("d3dcompiler_47.dll")] static extern int D3DCompile(byte[] src, IntPtr n, string name, IntPtr def, IntPtr inc, string entry, string target, uint f1, uint f2, out IntPtr code, out IntPtr err);
[UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate IntPtr Ptr(IntPtr self); [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate IntPtr Size(IntPtr self);
static byte[] Bytes(IntPtr b) { IntPtr v = Marshal.ReadIntPtr(b); var p = (Ptr)Marshal.GetDelegateForFunctionPointer(Marshal.ReadIntPtr(v, 3 * IntPtr.Size), typeof(Ptr)); var s = (Size)Marshal.GetDelegateForFunctionPointer(Marshal.ReadIntPtr(v, 4 * IntPtr.Size), typeof(Size)); var o = new byte[(int)s(b)]; Marshal.Copy(p(b), o, 0, o.Length); return o; }
public static byte[] Compile(byte[] src) { IntPtr c, e; if (D3DCompile(src, (IntPtr)src.Length, "lens", IntPtr.Zero, IntPtr.Zero, "main", "ps_2_0", 1 << 15, 0, out c, out e) != 0) throw new Exception(System.Text.Encoding.ASCII.GetString(Bytes(e))); return Bytes(c); }'
[IO.File]::WriteAllBytes("$obj\lens.ps", [FL.D3D]::Compile([IO.File]::ReadAllBytes("$PSScriptRoot\lens.hlsl")))

# ---- compile ----
$fw = [Runtime.InteropServices.RuntimeEnvironment]::GetRuntimeDirectory()
# every embedded file by its name, so a stray file in these folders is never shipped
$pics = 'cover.png', 'home-en.png', 'home-zh.png', 'island-dark.jpg', 'island-dark.mp4', 'island-light.jpg', 'island-light.mp4', 'reply-en.png', 'reply-zh.png', 'tools-en.png', 'tools-zh.png', 'wave-dark.png', 'wave-light.png'
$fonts = @(foreach ($n in 'serif', 'slab') { foreach ($w in 3..8) { "$n-${w}00.ttf" } })
$tour = @($pics | % { "/resource:$PSScriptRoot\tour\$_,$_" }) + @($fonts | % { "/resource:$repo\rust\fonts\$_,font-$_" }) + @(Get-ChildItem "$repo\rust\icons\*.png" | % { "/resource:$($_.FullName),icon-$($_.Name)" })
$v = ($Version -replace '[+-].*$')
Set-Content "$obj\Version.cs" "[assembly: System.Reflection.AssemblyVersion(`"$v`")]" -Encoding ASCII
$out = & "$fw\csc.exe" /nologo /target:winexe /optimize "/out:$dist\PlayIsland.exe" "/win32icon:$obj\icon.ico" `
  "/resource:$zipPath,app.zip" "/resource:$obj\version.txt,version.txt" `
  "/resource:$PSScriptRoot\Settings.xaml,Settings.xaml" "/resource:$PSScriptRoot\Tour.xaml,Tour.xaml" $tour "/resource:$obj\icon.png,icon.png" "/resource:$obj\lens.ps,lens.ps" "/win32manifest:$PSScriptRoot\app.manifest" "/lib:$fw\WPF" `
  /r:System.Windows.Forms.dll /r:System.Management.dll /r:System.IO.Compression.dll /r:System.Web.Extensions.dll `
  /r:PresentationFramework.dll /r:PresentationCore.dll /r:WindowsBase.dll /r:System.Xaml.dll /r:System.Xml.dll `
  "$PSScriptRoot\FakeLock.cs" "$PSScriptRoot\Settings.cs" "$PSScriptRoot\Liquid.cs" "$PSScriptRoot\Tour.cs" "$PSScriptRoot\Lang.cs" "$PSScriptRoot\Hello.cs" "$PSScriptRoot\Home.cs" "$PSScriptRoot\Walls.cs" "$PSScriptRoot\Preview.cs" "$PSScriptRoot\Clock.cs" "$PSScriptRoot\Edit.cs" "$PSScriptRoot\News.cs" "$obj\Version.cs"
if ($LASTEXITCODE) { throw "csc failed:`n$out" }
$exe = Get-Item "$dist\PlayIsland.exe"
Copy-Item $exe.FullName (Join-Path $repo 'FakeLock.exe') -Force   # dev copy next to lock.ps1 (gitignored)
"Built $($exe.FullName) ($([math]::Round($exe.Length / 1MB, 1)) MB), version $Version+$stamp"
