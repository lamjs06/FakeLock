# Promo D takes. lock.ps1 is never edited: a throwaway copy (promo4-lock.ps1, repo root so $PSScriptRoot finds
# winl.cs / style.json / log.txt) gets a hook that dot-sources promo\demo4.ps1; deleted at the end.
# Takes: hd10i.mkv (island notch HD), hd10n.mkv (notch shape HD: ears), lock10.mkv (lock cards, full screen),
# face10.mkv (FAKELOCK_LOCKDEMO Face ID story, full screen). Log lines per take in times10.txt.
$out = $PSScriptRoot; $root = Split-Path $out; $cp = "$root\promo4-lock.ps1"
$src = Get-Content "$root\lock.ps1" -Raw
$src = $src.Replace('$env:FAKELOCK_PROMOTEST3 -or', '$env:FAKELOCK_PROMOTEST3 -or $env:FAKELOCK_PROMOTEST4 -or')   # demo agents dir in TEMP
$i = $src.LastIndexOf('[Windows.Threading.Dispatcher]::Run()'); if ($i -lt 0) { 'no Dispatcher::Run'; exit 1 }
$src = $src.Insert($i, "if (`$env:FAKELOCK_PROMOTEST4) { . (Join-Path `$PSScriptRoot 'promo\demo4.ps1') }`r`n")
[IO.File]::WriteAllText($cp, $src, (New-Object Text.UTF8Encoding $true))
$errs = $null; [void][Management.Automation.Language.Parser]::ParseFile($cp, [ref]$null, [ref]$errs)
if ($errs.Count) { "copy does not parse: $($errs[0])"; Remove-Item $cp; exit 1 }
function Stop-FakeLock { Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -match 'lock\.ps1' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force; Wait-Process -Id $_.ProcessId -Timeout 10 -ErrorAction SilentlyContinue } }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
"" | Set-Content "$out\times10.txt"
function Run-Take($name, [hashtable]$envs, [int]$secs, [switch]$Screen) {
  Stop-FakeLock; [Windows.Forms.Cursor]::Position = New-Object Drawing.Point 1700, 560
  $logStart = (Get-Content "$root\log.txt").Count; $ff = $null
  if ($Screen) { $ff = Start-Process ffmpeg -ArgumentList "-y -v error -f lavfi -i ddagrab=framerate=30:draw_mouse=0 -t $secs -vf hwdownload,format=bgra -c:v libx264 -preset ultrafast -crf 12 -pix_fmt yuv420p", "$out\$name.mkv" -PassThru -WindowStyle Hidden }
  $t0 = Get-Date
  foreach ($k in $envs.Keys) { Set-Item "Env:$k" $envs[$k] }
  $p = Start-Process powershell -ArgumentList "-NoProfile -STA -ExecutionPolicy Bypass -File `"$cp`"" -PassThru -WindowStyle Hidden -RedirectStandardError "$out\$name-err.txt"
  foreach ($k in $envs.Keys) { Remove-Item "Env:$k" }
  if ($ff) { $ff.WaitForExit() }   # the screen recording ends first; only then may a stalled demo be stopped
  if (-not $p.WaitForExit(300000)) { Stop-Process -Id $p.Id -Force; "$name stalled" }
  "== $name recStart $($t0.ToString('HH:mm:ss.fff'))" | Add-Content "$out\times10.txt"
  Get-Content "$root\log.txt" | Select-Object -Skip $logStart | Where-Object { $_ -match 'promo4|lockdemo|promo: hd|error' } | Add-Content "$out\times10.txt"
}
$sh = New-Object -ComObject Shell.Application
try {
  if ($args -contains 'tick') { Run-Take 'hd12i' @{ FAKELOCK_SHAPE = 'island'; FAKELOCK_PROMOTEST4 = 'tick'; FAKELOCK_PROMOHD = "$out\hd12i.mkv"; FAKELOCK_PROMOHDBOX = '480,190,4' } 0; return }
  if ($args -contains 'face') {   # Face ID story, only the island re-rendered sharp (scan, fail, match, setup card)
    Run-Take 'face12' @{ FAKELOCK_SHAPE = 'island'; FAKELOCK_LOCKDEMO = '1'; FAKELOCK_DEMOUSER = 'Jamie Lee'; FAKELOCK_PROMOHD = "$out\face12.mkv"; FAKELOCK_PROMOHDBOX = '480,270,3' } 0
    return
  }
  if ($args -contains 'tail') {
    Run-Take 'hd11i' @{ FAKELOCK_SHAPE = 'island'; FAKELOCK_PROMOTEST4 = 'tail'; FAKELOCK_PROMOHD = "$out\hd11i.mkv"; FAKELOCK_PROMOHDBOX = '480,190,4' } 0
    Run-Take 'hd11n' @{ FAKELOCK_SHAPE = 'notch'; FAKELOCK_PROMOTEST4 = 'tail'; FAKELOCK_PROMOHD = "$out\hd11n.mkv"; FAKELOCK_PROMOHDBOX = '480,190,4' } 0
    # Settings app (built from HEAD into the scratchpad) re-theming live: Windows app mode dark -> light -> back
    Stop-FakeLock; $exe = "$root\FakeLock-promo.exe"; Copy-Item $env:P4_SETTINGS_EXE $exe   # next to lock.ps1 = dev mode, no install
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'; $orig = (Get-ItemProperty $key).AppsUseLightTheme
    Add-Type -Namespace P4 -Name Msg -MemberDefinition '[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageTimeout(IntPtr h, uint m, UIntPtr w, string l, uint f, uint t, out UIntPtr r);'
    $bc = { $r = [UIntPtr]::Zero; [void][P4.Msg]::SendMessageTimeout([IntPtr]0xffff, 0x1A, [UIntPtr]::Zero, 'ImmersiveColorSet', 2, 3000, [ref]$r) }
    $sp = Start-Process $exe -PassThru; Start-Sleep 4
    $ff = Start-Process ffmpeg -ArgumentList "-y -v error -f lavfi -i ddagrab=framerate=30:draw_mouse=0 -t 20 -vf hwdownload,format=bgra -c:v libx264 -preset ultrafast -crf 12 -pix_fmt yuv420p", "$out\set11.mkv" -PassThru -WindowStyle Hidden
    try { Start-Sleep 5; Set-ItemProperty $key AppsUseLightTheme 1; & $bc; Start-Sleep 7; Set-ItemProperty $key AppsUseLightTheme 0; & $bc; $ff.WaitForExit() }
    finally { Set-ItemProperty $key AppsUseLightTheme $orig; & $bc; Stop-Process -Id $sp.Id -Force -ErrorAction SilentlyContinue; Start-Sleep 1; Remove-Item $exe -ErrorAction SilentlyContinue }
    "theme restored to AppsUseLightTheme=$((Get-ItemProperty $key).AppsUseLightTheme)" | Add-Content "$out\times10.txt"
    return
  }
  Run-Take 'hd10i' @{ FAKELOCK_SHAPE = 'island'; FAKELOCK_PROMOTEST4 = 'notch'; FAKELOCK_PROMOHD = "$out\hd10i.mkv"; FAKELOCK_PROMOHDBOX = '480,190,4' } 0
  Run-Take 'hd10n' @{ FAKELOCK_SHAPE = 'notch'; FAKELOCK_PROMOTEST4 = 'notch'; FAKELOCK_PROMOHD = "$out\hd10n.mkv"; FAKELOCK_PROMOHDBOX = '480,190,4' } 0
  $sh.MinimizeAll(); Start-Sleep 2
  Run-Take 'lock10' @{ FAKELOCK_SHAPE = 'island'; FAKELOCK_PROMOTEST4 = 'lock'; FAKELOCK_DEMOUSER = 'Jamie Lee' } 45 -Screen
  Run-Take 'face10' @{ FAKELOCK_SHAPE = 'island'; FAKELOCK_LOCKDEMO = '1'; FAKELOCK_DEMOUSER = 'Jamie Lee' } 95 -Screen
} finally {
  $sh.UndoMinimizeALL(); Stop-FakeLock; Remove-Item $cp -ErrorAction SilentlyContinue
  Start-Process wscript "$root\launcher.vbs"
}
Get-Content "$out\times10.txt"
