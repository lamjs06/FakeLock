# Makes dist\upload: the only files that go on a GitHub release. It never uploads anything itself.
#   powershell -ExecutionPolicy Bypass -File .\installer\release.ps1 [-Tag v2.1.0]
# It stops if a private file is in git, or if PlayIsland.exe holds a file that is not in git.
param([string]$Tag)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent; $dist = Join-Path $repo 'dist'; $up = Join-Path $dist 'upload'
Add-Type -AssemblyName System.IO.Compression

$version = [regex]::Match([IO.File]::ReadAllText("$repo\rust\Cargo.toml"), '(?m)^version = "([^"]+)"').Groups[1].Value
if ($Tag -and $Tag -ne "v$version") { throw "The tag is $Tag, but rust\Cargo.toml says $version" }
$private = @(git -C $repo ls-files -ci --exclude-standard); if ($LASTEXITCODE) { throw 'git ls-files failed' }
if ($private) { throw "Private files are in git: $($private -join ', ')" }

& "$PSScriptRoot\build.ps1" -Version $version

# ---- what is really inside, read back from the finished file ----
$made = 'FakeLockR.exe', 'FaceHelper.exe', 'FaceCam.dll', 'icon.png', 'icon.ico', 'version.txt', 'app.zip', 'lens.ps'   # by build.ps1 itself
$tracked = @(git -C $repo ls-files); if ($LASTEXITCODE) { throw 'git ls-files failed' }
$asm = [Reflection.Assembly]::Load([IO.File]::ReadAllBytes("$dist\PlayIsland.exe"))
$inside = @(foreach ($n in $asm.GetManifestResourceNames()) {
  if ($n -in $made) { continue }
  if ($n -match '^font-(.+)') { "rust/fonts/$($Matches[1])" } elseif ($n -match '^icon-(.+)') { "rust/icons/$($Matches[1])" } elseif ($n -like '*.xaml') { "installer/$n" } else { "installer/tour/$n" }
})
$zip = New-Object IO.Compression.ZipArchive $asm.GetManifestResourceStream('app.zip')
$inside += @($zip.Entries | % FullName | ? { $_ -notin $made })
$stray = @($inside | ? { $_ -notin $tracked })
if ($stray) { throw "PlayIsland.exe holds files that are not in git: $($stray -join ', ')" }
foreach ($f in "$repo\rust\target\release\fakelock.exe", "$PSScriptRoot\obj\face\FaceHelper.exe", "$PSScriptRoot\obj\face\FaceCam.dll", "$dist\PlayIsland.exe") {
  $bytes = [IO.File]::ReadAllBytes($f)
  foreach ($e in [Text.Encoding]::GetEncoding(28591), [Text.Encoding]::Unicode) { if ($e.GetString($bytes).IndexOf($env:USERPROFILE, [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "$f holds the path of your user folder" } }
}

# ---- the upload folder is made new each time, from names and not from what lies around ----
Remove-Item $up -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $up | Out-Null
Copy-Item "$dist\PlayIsland.exe" $up
Copy-Item "$dist\PlayIsland.exe" "$up\FakeLock.exe"   # version 1.8 looks for this name when it updates
Compress-Archive -LiteralPath "$up\PlayIsland.exe" -DestinationPath "$up\PlayIsland.zip"   # the same exe, for browsers that block an exe
$sums = foreach ($f in 'PlayIsland.exe', 'FakeLock.exe', 'PlayIsland.zip') { "$((Get-FileHash "$up\$f" -Algorithm SHA256).Hash.ToLower())  $f" }
[IO.File]::WriteAllText("$up\SHA256SUMS.txt", ($sums -join "`n") + "`n")
"Release $version is in $up, with $($inside.Count) files from git inside"
$sums
