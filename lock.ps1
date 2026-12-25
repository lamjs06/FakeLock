# DEPRECATED: this is PlayIsland 1.8 (then called FakeLock). The app is in rust\ now. This file gets no new features and stays only as
# the way back if the new app does not start. It still reads the same password.txt, so a change of that format has to be made here too.
#
# Mac-style lock screen. Shows at start, then stays in background and reappears on Win+L.
# Set password:  powershell -ExecutionPolicy Bypass -File lock.ps1 -SetPassword
# Not real security: the password hash sits in a plain file and Ctrl+Alt+Del still works.
param([switch]$SetPassword)
$pwFile = Join-Path $PSScriptRoot 'password.txt'
$script:settingsNonces = @{}
function Get-LegacyHash([string]$s) {
  [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash([Text.Encoding]::UTF8.GetBytes($s))) -replace '-'
}
function New-PasswordHash([string]$password, [byte[]]$salt = $null) {
  $iterations = 600000
  if ($null -eq $salt) {
    $salt = New-Object byte[] 16
    $random = [Security.Cryptography.RandomNumberGenerator]::Create()
    try { $random.GetBytes($salt) } finally { $random.Dispose() }
  }
  if ($salt.Length -ne 16) { throw 'Password salt must be 16 bytes.' }
  $derive = [Security.Cryptography.Rfc2898DeriveBytes]::new($password, $salt, $iterations, [Security.Cryptography.HashAlgorithmName]::SHA256)
  try {
    $hash = $derive.GetBytes(32)
    return ('pbkdf2-sha256$' + $iterations + '$' + [Convert]::ToBase64String($salt) + '$' + [Convert]::ToBase64String($hash))
  } finally { $derive.Dispose() }
}
function Test-FixedTimeBytes([byte[]]$left, [byte[]]$right) {
  if ($null -eq $left -or $null -eq $right -or $left.Length -ne $right.Length) { return $false }
  $diff = 0
  for ($i = 0; $i -lt $left.Length; $i++) { $diff = $diff -bor ($left[$i] -bxor $right[$i]) }
  return $diff -eq 0
}
function Test-PasswordHash([string]$password, [string]$stored, [switch]$UpgradeLegacy) {
  if ($UpgradeLegacy) {
    $valid = Test-PasswordHash $password $stored
    if ($valid -and -not ($stored -cmatch '^pbkdf2-sha256\$(\d+)\$' -and [int]$Matches[1] -ge 600000)) {
      try {
        [IO.File]::WriteAllText($pwFile, (New-PasswordHash $password), [Text.Encoding]::ASCII)
        Write-Log 'password: upgraded an old hash to PBKDF2-SHA256'
      } catch { Write-Log "password hash migration failed: $_" }
    }
    return $valid
  }
  if ($stored -match '^[A-Fa-f0-9]{64}$') { return (Test-FixedTimeText (Get-LegacyHash $password) $stored.ToUpperInvariant()) }
  $parts = $stored -split '\$', 4
  if ($parts.Count -ne 4 -or $parts[0] -cnotin 'pbkdf2-sha256', 'pbkdf2-sha1' -or
      $parts[1] -notmatch '^\d+$' -or $parts[2] -notmatch '^[A-Za-z0-9+/]+={0,2}$' -or
      $parts[3] -notmatch '^[A-Za-z0-9+/]+={0,2}$') { return $false }
  $iterations = 0
  if (-not [int]::TryParse($parts[1], [Globalization.NumberStyles]::None, [Globalization.CultureInfo]::InvariantCulture, [ref]$iterations) -or
      $iterations -lt 100000 -or $iterations -gt 1000000) { return $false }
  try { $salt = [Convert]::FromBase64String($parts[2]); $expected = [Convert]::FromBase64String($parts[3]) }
  catch [FormatException] { return $false }
  if ($salt.Length -ne 16 -or $expected.Length -ne 32) { return $false }
  $algorithm = if ($parts[0] -ceq 'pbkdf2-sha1') { [Security.Cryptography.HashAlgorithmName]::SHA1 } else { [Security.Cryptography.HashAlgorithmName]::SHA256 }
  $derive = [Security.Cryptography.Rfc2898DeriveBytes]::new($password, $salt, $iterations, $algorithm)
  try { return (Test-FixedTimeBytes $derive.GetBytes($expected.Length) $expected) }
  finally { $derive.Dispose() }
}
function Get-RequestMac([string]$key, [string]$action, [string]$ticks, [string]$nonce) {
  $hmac = [Security.Cryptography.HMACSHA256]::new([Text.Encoding]::ASCII.GetBytes($key))
  try {
    $payload = "v1`n$action`n$ticks`n$nonce"
    [BitConverter]::ToString($hmac.ComputeHash([Text.Encoding]::UTF8.GetBytes($payload))).Replace('-', '')
  } finally { $hmac.Dispose() }
}
function Test-FixedTimeText([string]$left, [string]$right) {
  if ($left.Length -ne $right.Length) { return $false }
  $diff = 0
  for ($i = 0; $i -lt $left.Length; $i++) {
    $diff = $diff -bor (([int][char]$left[$i]) -bxor ([int][char]$right[$i]))
  }
  return $diff -eq 0
}
function Get-AuthorizedSettingsAction([string]$request, [bool]$passwordConfigured, [string]$passwordHash) {
  $allowed = '^(faceSetup|faceTest|faceReset|lock|timerSet|timer \d+)$'
  $parts = $request -split '\|', 5
  if (-not $passwordConfigured) {
    if ($parts.Count -eq 1 -and $request -match $allowed) { return $request }
    return $null
  }
  if ($parts.Count -ne 5 -or $parts[0] -cne 'v1' -or $parts[1] -notmatch $allowed -or
      $parts[2] -notmatch '^\d+$' -or $parts[3] -notmatch '^[0-9a-f]{32}$' -or
      $parts[4] -notmatch '^[A-F0-9]{64}$' -or -not $passwordHash) { return $null }
  $ticks = 0L
  if (-not [long]::TryParse($parts[2], [Globalization.NumberStyles]::None, [Globalization.CultureInfo]::InvariantCulture, [ref]$ticks)) { return $null }
  $nowTicks = [DateTime]::UtcNow.Ticks; $age = $nowTicks - $ticks; $maxAge = [TimeSpan]::FromMinutes(5).Ticks
  if ($age -lt 0 -or $age -gt $maxAge) { return $null }
  foreach ($seen in @($script:settingsNonces.Keys)) {
    if (($nowTicks - [long]$script:settingsNonces[$seen]) -gt $maxAge) { [void]$script:settingsNonces.Remove($seen) }
  }
  $nonce = $parts[3]
  if ($script:settingsNonces.ContainsKey($nonce)) { return $null }
  $expected = Get-RequestMac $passwordHash $parts[1] $parts[2] $nonce
  if (-not (Test-FixedTimeText $parts[4] $expected)) { return $null }
  $script:settingsNonces[$nonce] = $nowTicks
  return $parts[1]
}
function Write-PasswordAudit([string]$action) {
  $line = "$(Get-Date -Format 'MM-dd HH:mm:ss') password: $action"
  try { Add-Content -LiteralPath (Join-Path $PSScriptRoot 'log.txt') -Value $line -ErrorAction Stop }
  catch { [Diagnostics.Trace]::WriteLine("FakeLock $line (log.txt write failed: $_)") }
}
if ($SetPassword) {
  $sec = Read-Host 'New password (leave empty to remove the password)' -AsSecureString
  $p = [Runtime.InteropServices.Marshal]::PtrToStringBSTR([Runtime.InteropServices.Marshal]::SecureStringToBSTR($sec))
  $hadPassword = Test-Path -LiteralPath $pwFile
  if ($p) {
    [IO.File]::WriteAllText($pwFile, (New-PasswordHash $p), [Text.Encoding]::ASCII)
    Write-PasswordAudit $(if ($hadPassword) { 'password changed' } else { 'password set' })
    'Password set.'
  } elseif ($hadPassword) {
    $confirm = Read-Host 'Type REMOVE to confirm password removal'
    if ($confirm -cne 'REMOVE') { 'Password removal cancelled.'; return }
    Remove-Item -LiteralPath $pwFile -Force -ErrorAction Stop
    Write-PasswordAudit 'password removed'
    'Password removed.'
  } else { 'No password was set.' }
  return
}

$script:activity = @{}
$script:media = @{}

# load at low priority so WacOS starts first (High under the FAKELOCK_* self-tests); Normal once loaded
$script:bootNotes = @()   # problems hit before Write-Log exists; logged once it does
# FAKELOCK_AGENTS is a setting (where the agents' hooks write), not a self-test: left set for good, it made every start lock at once
$script:testMode = [bool](Get-ChildItem env:FAKELOCK_* -ErrorAction SilentlyContinue | Where-Object Name -ne 'FAKELOCK_AGENTS')
try { (Get-Process -Id $PID).PriorityClass = $(if ($script:testMode) { 'High' } else { 'BelowNormal' }) } catch { $script:bootNotes += "priority: $_" }
# startup timing (ms since the script began), written with the "lock on screen" log line
$script:sw = [Diagnostics.Stopwatch]::StartNew(); $script:phases = @()
function Mark($n) { $script:phases += "$n $($script:sw.ElapsedMilliseconds)" }
Mark 'script'
# one copy only (startup + manual run would otherwise stack)
$mutex = New-Object Threading.Mutex($false, 'Local\FakeLockScreen')
# wait a few seconds for a closing copy to let go, instead of quitting straight away
try { if (-not $mutex.WaitOne(6000)) { return } } catch [Threading.AbandonedMutexException] { $script:bootNotes += 'previous copy quit without releasing the mutex; taking over' }

Add-Type -AssemblyName PresentationFramework
Mark 'wpf'
# Low-level keyboard hook: Windows keeps Win+L reserved even with its own lock disabled,
# so RegisterHotKey fails. The hook sees Win+L, swallows it, and raises a flag a timer checks.
# The hook (and the springs, brightness, focus helpers) is C# in winl.cs. Compiled once and reused, so startup
# is faster; rebuilt only when winl.cs is newer, so editing this script no longer recompiles it.
$winlCs = Join-Path $PSScriptRoot 'winl.cs'; $dll = Join-Path $PSScriptRoot 'WinL.dll'
if ((Test-Path $dll) -and (Test-Path $winlCs) -and (Get-Item $dll).LastWriteTimeUtc -lt (Get-Item $winlCs).LastWriteTimeUtc) {
  # still loaded by the copy that's restarting: build a versioned one beside it instead of running stale code
  try { Remove-Item $dll -Force -ErrorAction Stop } catch { $dll = Join-Path $PSScriptRoot "WinL-$((Get-Item $winlCs).LastWriteTimeUtc.Ticks).dll" } }
if (-not (Test-Path $dll)) { Add-Type -TypeDefinition ([IO.File]::ReadAllText($winlCs)) -ReferencedAssemblies PresentationCore, PresentationFramework, WindowsBase, System.Xaml, System.Management, UIAutomationClient, UIAutomationTypes -OutputAssembly $dll }
Add-Type -Path $dll
Mark 'hook'
$log =Join-Path $PSScriptRoot 'log.txt'
if ((Test-Path $log) -and (Get-Item $log).Length -gt 1MB) { Move-Item $log (Join-Path $PSScriptRoot 'log.old.txt') -Force -ErrorAction SilentlyContinue }   # keep the log small; one old copy
$script:logWriter = try {
  $fs = New-Object IO.FileStream $log, ([IO.FileMode]::Append), ([IO.FileAccess]::Write), ([IO.FileShare]::ReadWrite)
  $w = New-Object IO.StreamWriter $fs, ([Text.Encoding]::UTF8); $w.AutoFlush = $true; $w   # not $sw: that is the startup stopwatch
} catch { $null }
function Write-Log($m) {
  $line = "$(Get-Date -Format 'MM-dd HH:mm:ss') $m"
  if ($script:logWriter) { try { $script:logWriter.WriteLine($line); return } catch { } }
  Add-Content $log $line
}
# timers poll every few hundred ms: a call that keeps failing is logged the first time only, per key
$script:loggedOnce = @{}
function Write-LogOnce([string]$key, $m) { if (-not $script:loggedOnce.ContainsKey($key)) { $script:loggedOnce[$key] = $true; Write-Log $m } }
foreach ($n in $script:bootNotes) { Write-Log $n }

# Face ID (facecam.cs): built with the framework's csc because it needs WinRT (Windows ML runs its face models),
# which Add-Type can't reference. Rebuilt whenever facecam.cs is newer than FaceCam.dll.
$faceOk = $false
try {
  $fcSrc = Join-Path $PSScriptRoot 'facecam.cs'; $fcDll = Join-Path $PSScriptRoot 'FaceCam.dll'
  if ((Test-Path $fcSrc) -and (-not (Test-Path $fcDll) -or (Get-Item $fcDll).LastWriteTimeUtc -lt (Get-Item $fcSrc).LastWriteTimeUtc)) {
    $fw = [Runtime.InteropServices.RuntimeEnvironment]::GetRuntimeDirectory(); $wm = "$env:windir\System32\WinMetadata"
    $csOut = & "$fw\csc.exe" /nologo /target:library "/out:$fcDll" "/r:$fw\System.Runtime.dll" "/r:$fw\System.Runtime.WindowsRuntime.dll" `
      "/r:$wm\Windows.Foundation.winmd" "/r:$wm\Windows.Graphics.winmd" "/r:$wm\Windows.Media.winmd" "/r:$wm\Windows.Storage.winmd" "/r:$wm\Windows.Security.winmd" "/r:$wm\Windows.AI.winmd" $fcSrc
    if ($LASTEXITCODE) { throw "csc: $csOut" }
  }
  if (Test-Path $fcDll) {
    Add-Type -Path $fcDll
    [FaceCam]::DataFile = Join-Path $PSScriptRoot 'face.dat'
    # fresh PATH from the registry: ffmpeg may have been installed (Settings > Get started) after Explorer started
    $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')
    $ffExe = (Get-Command ffmpeg -ErrorAction SilentlyContinue).Source
    if ($ffExe) { [FaceCam]::Ffmpeg = $ffExe; $faceOk = $true }
  }
} catch { Write-Log "Face ID unavailable: $_" }
Mark 'faceid'

# Put wallpaper.jpg / avatar.jpg next to this script to use your own pictures.
$avatar = Join-Path $PSScriptRoot 'avatar.jpg'
$video = Join-Path $PSScriptRoot 'wallpaper.mp4'
# Resolve the still to show on each lock: wallpaper.jpg > wallpaper.mp4's first frame > desktop wallpaper.
# This may run ffmpeg and write wallpaper-frame.jpg when the video has changed.
function Resolve-WallpaperStill {
  $own = Join-Path $PSScriptRoot 'wallpaper.jpg'
  if (Test-Path $own) { return $own }
  if (Test-Path $video) {
    # the still under the live wallpaper is the video's first frame, so the video starts with no visible jump
    $frame = Join-Path $PSScriptRoot 'wallpaper-frame.jpg'
    if (-not (Test-Path $frame) -or (Get-Item $frame).LastWriteTimeUtc -lt (Get-Item $video).LastWriteTimeUtc) {
      $ff = (Get-Command ffmpeg -ErrorAction SilentlyContinue).Source
      if ($ff) { Start-Process $ff "-loglevel error -y -i `"$video`" -frames:v 1 -q:v 3 `"$frame`"" -WindowStyle Hidden -Wait }
    }
    if (Test-Path $frame) { return $frame }
  }
  "$env:APPDATA\Microsoft\Windows\Themes\TranscodedWallpaper"
}
$img = Resolve-WallpaperStill
# name lookup is slow (~1 s), so cache it in name.txt (edit that file to change the shown name)
$nameFile = Join-Path $PSScriptRoot 'name.txt'
if (Test-Path $nameFile) { $name = (Get-Content $nameFile -Raw).Trim() } else {
  $name = (Get-CimInstance Win32_UserAccount -Filter "Name='$env:USERNAME'" -ErrorAction SilentlyContinue).FullName
  if (-not $name) { $name = $env:USERNAME }
  Set-Content $nameFile $name
}
# FAKELOCK_DEMOUSER="First Last": a stand-in name with an initials avatar (no photo), for recordings
if ($env:FAKELOCK_DEMOUSER) { $name = $env:FAKELOCK_DEMOUSER; $avatar = Join-Path $env:TEMP 'fakelock-no-avatar.jpg' }

[xml]$xaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        WindowStyle="None" WindowState="Maximized" ResizeMode="NoResize" Topmost="True"
        ShowInTaskbar="False" AllowsTransparency="True" Background="Transparent">
  <!-- transparent window: on unlock the scene fades at once and only the notch keeps animating;
       fully transparent pixels let clicks through to the desktop -->
  <Grid>
    <Rectangle Name="Shade" Fill="Black"/>
    <!-- desktop as it was when you locked: on the swipe unlock it zooms in behind the sliding lock (iPhone home screen) -->
    <Image Name="Desk" Stretch="Fill" Visibility="Collapsed" RenderTransformOrigin="0.5,0.5">
      <Image.RenderTransform><ScaleTransform x:Name="DeskScale" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"/></Image.RenderTransform>
    </Image>
    <!-- the same shot pre-blurred (tiny, stretched): the unlock resolves the blur by fading this out, no per-frame blur -->
    <Image Name="DeskBlur" Stretch="Fill" Visibility="Collapsed" RenderTransformOrigin="0.5,0.5" RenderOptions.BitmapScalingMode="HighQuality"/>
    <!-- one shared zoom for both wallpapers (Mac-style ease-in when locking) -->
    <Grid Name="BgHost" RenderTransformOrigin="0.5,0.5">
      <Grid.RenderTransform><ScaleTransform x:Name="BgScale" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"/></Grid.RenderTransform>
      <Image Name="Bg" Stretch="UniformToFill"/>
    </Grid>
    <!-- full-screen music views (Set-MusicMode): the cover full-bleed and sharp (album), cross-fading to a pre-blurred copy (lyrics);
         the big player and the synced lyrics are built in code. The cover opens / closes it, its lyrics button switches views -->
    <!-- MusicBack fades on its own: the cover in MusicBody must stay solid while it flies out of / back into the lock card -->
    <Grid Name="Music" Visibility="Collapsed">
      <Grid Name="MusicBack" Opacity="0">
        <Image Name="MusicBg" Stretch="UniformToFill" RenderOptions.BitmapScalingMode="HighQuality"/>
        <Image Name="MusicBlur" Stretch="UniformToFill" RenderOptions.BitmapScalingMode="HighQuality" Opacity="0"/>
        <Rectangle Fill="#59000000"/>
      </Grid>
      <Grid Name="MusicBody"/>
    </Grid>
    <StackPanel Name="Top" VerticalAlignment="Top" HorizontalAlignment="Center">
      <StackPanel.RenderTransform><TranslateTransform x:Name="TopMove" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"/></StackPanel.RenderTransform>
      <TextBlock Name="DateText" Foreground="#D9FFFFFF" FontWeight="SemiBold"
                 FontFamily="SF Pro Display, Segoe UI Variable Display" HorizontalAlignment="Center">
        <TextBlock.Effect><DropShadowEffect BlurRadius="12" ShadowDepth="0" Opacity="0.25"/></TextBlock.Effect>
      </TextBlock>
      <!-- glass look: translucent white fading top to bottom + soft shadow.
           Liquid Glass colour: ClockGlass shows the wallpaper behind the digits, blurred and brightened,
           clipped to the digit shapes (Update-ClockGlass); TimeText itself then draws nothing -->
      <Grid Name="ClockBox" HorizontalAlignment="Center">
      <Grid Name="ClockGlass" Visibility="Collapsed" IsHitTestVisible="False" Opacity="{Binding Opacity, ElementName=TimeText}">
        <Canvas><Rectangle Name="ClockBlur"><Rectangle.Effect><BlurEffect Radius="11" KernelType="Gaussian"/></Rectangle.Effect></Rectangle></Canvas>
        <Rectangle Name="ClockTint"><Rectangle.Fill><LinearGradientBrush StartPoint="0,0.15" EndPoint="0,0.9"><GradientStop Color="#8CF4F8FF" Offset="0"/><GradientStop Color="#4DE6F0FF" Offset="0.55"/><GradientStop Color="#80F4F8FF" Offset="1"/></LinearGradientBrush></Rectangle.Fill></Rectangle>
      </Grid>
      <TextBlock Name="TimeText" FontWeight="SemiBold"
                 FontFamily="SF Pro Rounded, SF Pro Display, Segoe UI Variable Display" HorizontalAlignment="Center">
        <TextBlock.Foreground>
          <LinearGradientBrush StartPoint="0,0" EndPoint="0,1">
            <GradientStop Color="#E6FFFFFF" Offset="0"/>
            <GradientStop Color="#99FFFFFF" Offset="1"/>
          </LinearGradientBrush>
        </TextBlock.Foreground>
      </TextBlock>
      <!-- Liquid Glass: light on the bevelled edge of each digit (winl.cs ClockBevel). In a Canvas so it can't widen the clock -->
      <Canvas><Image Name="ClockRim" Visibility="Collapsed" IsHitTestVisible="False" Stretch="Fill" RenderOptions.BitmapScalingMode="HighQuality" Opacity="{Binding Opacity, ElementName=TimeText}"/></Canvas>
      </Grid>
    </StackPanel>
    <StackPanel Name="Bottom" VerticalAlignment="Bottom" HorizontalAlignment="Center">
      <!-- live activities on the lock screen (like iPhone notifications): above the photo, name and password box.
           The notch shows none while locked; they move to it only when you unlock -->
      <StackPanel Name="Cards" HorizontalAlignment="Center">
        <StackPanel.RenderTransform><TranslateTransform x:Name="CardsMove" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"/></StackPanel.RenderTransform>
      </StackPanel>
      <Grid Name="AvatarBox" HorizontalAlignment="Center">
        <Ellipse Name="Avatar" Fill="#99FFFFFF"/>
        <TextBlock Name="Initial" Foreground="#333" FontWeight="SemiBold"
                   HorizontalAlignment="Center" VerticalAlignment="Center"/>
      </Grid>
      <!-- soft shadow keeps small text legible on bright wallpapers (same as OpenText) -->
      <TextBlock Name="NameText" Foreground="White" FontSize="13" FontWeight="SemiBold"
                 FontFamily="SF Pro Text, Segoe UI" HorizontalAlignment="Center" Margin="0,6,0,8">
        <TextBlock.Effect><DropShadowEffect BlurRadius="8" ShadowDepth="0" Opacity="0.35"/></TextBlock.Effect>
      </TextBlock>
      <!-- frosted glass: a blurred copy of the wallpaper right behind the box, a light tint and a
           bright top edge (the same "copy what's behind and blur it" idea WacOS uses for its glass) -->
      <Border Name="Box" Width="176" Height="30" CornerRadius="15" BorderThickness="1" ClipToBounds="True">
        <Border.RenderTransform><TranslateTransform x:Name="Shake" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"/></Border.RenderTransform>
        <Grid Name="BoxGrid">
          <!-- in a Canvas so the oversized blur layer can't push the box off-centre -->
          <Canvas>
            <Grid Name="BoxLens" ClipToBounds="True">
              <Rectangle Name="BoxBlur">
                <Rectangle.Effect><BlurEffect Radius="22" KernelType="Gaussian"/></Rectangle.Effect>
              </Rectangle>
            </Grid>
          </Canvas>
          <Rectangle Name="BoxTint"/>
          <TextBlock Name="Hint" Text="Enter Password" Foreground="#B3FFFFFF" FontSize="12"
                     FontFamily="SF Pro Text, Segoe UI" VerticalAlignment="Center" Margin="12,0,0,0" IsHitTestVisible="False"/>
          <PasswordBox Name="Pwd" AutomationProperties.Name="Password" Background="Transparent" BorderThickness="0" Foreground="White"
                       CaretBrush="White" FontSize="12" VerticalContentAlignment="Center" Padding="8,0"/>
        </Grid>
      </Border>
      <TextBlock Name="FaceHint" Foreground="#B3FFFFFF" FontSize="12" FontFamily="SF Pro Text, Segoe UI"
                 HorizontalAlignment="Center" Margin="0,10,0,0" Cursor="Hand" Visibility="Hidden">
        <TextBlock.Effect><DropShadowEffect BlurRadius="8" ShadowDepth="0" Opacity="0.35"/></TextBlock.Effect>
      </TextBlock>
    </StackPanel>
    <!-- the music cover while it flies between the lock card and the full-screen view: above the cards, which hid it (Set-MusicMode) -->
    <Canvas IsHitTestVisible="False"><Border Name="MusicFly" Visibility="Collapsed" RenderTransformOrigin="0.5,0.5"/></Canvas>
    <!-- after a Face ID match: iPhone-style "swipe up" hint with the home bar under it -->
    <StackPanel Name="OpenHint" VerticalAlignment="Bottom" HorizontalAlignment="Center" Margin="0,0,0,10"
                Visibility="Collapsed" IsHitTestVisible="False">
      <TextBlock Name="OpenText" Text="Press space to open" Foreground="White" FontSize="13" FontWeight="Medium"
                 FontFamily="SF Pro Text, Segoe UI" HorizontalAlignment="Center" Margin="0,0,0,9" Opacity="0">
        <TextBlock.Effect><DropShadowEffect BlurRadius="8" ShadowDepth="0" Opacity="0.35"/></TextBlock.Effect>
      </TextBlock>
      <Border Width="140" Height="5" CornerRadius="2.5" Background="White" HorizontalAlignment="Center"/>
    </StackPanel>
    <!-- space pressed before Face ID matched: the screen goes clean and this Face ID scans under the notch (iPhone swipe-up) -->
    <Viewbox Name="BigFace" VerticalAlignment="Top" HorizontalAlignment="Center" Opacity="0" IsHitTestVisible="False" RenderTransformOrigin="0.5,0.5">
      <Viewbox.RenderTransform><ScaleTransform x:Name="BigFaceScale" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"/></Viewbox.RenderTransform>
      <Grid Width="24" Height="24">
        <Grid.RenderTransform><TranslateTransform x:Name="BigFaceShake" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"/></Grid.RenderTransform>
        <Path Stroke="White" StrokeThickness="1.4" StrokeStartLineCap="Round" StrokeEndLineCap="Round" StrokeLineJoin="Round"
              Data="M2,7 V4.5 A2.5,2.5 0 0 1 4.5,2 H7 M17,2 H19.5 A2.5,2.5 0 0 1 22,4.5 V7 M22,17 V19.5 A2.5,2.5 0 0 1 19.5,22 H17 M7,22 H4.5 A2.5,2.5 0 0 1 2,19.5 V17"/>
        <Canvas>
          <Canvas.RenderTransform><TranslateTransform x:Name="BigFeatX" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"/></Canvas.RenderTransform>
          <Path Stroke="White" StrokeThickness="1.4" StrokeStartLineCap="Round" StrokeEndLineCap="Round" StrokeLineJoin="Round"
                Data="M8,8.5 V10.5 M16,8.5 V10.5 M12.5,8.5 V13.5 H11.5"/>
          <Path Name="BigSmile" Stroke="White" StrokeThickness="1.4" StrokeStartLineCap="Round" Data="M8.5,16.2 Q12,19 15.5,16.2"/>
          <Path Name="BigFrown" Stroke="White" StrokeThickness="1.4" StrokeStartLineCap="Round" Opacity="0" Data="M8.5,18 Q12,15.2 15.5,18"/>
        </Canvas>
      </Grid>
    </Viewbox>
    <!-- Notch (hugs the top edge like a MacBook notch): filled lock on the left; on unlock it widens,
         a green Face ID pops in and the lock shackle lifts open -->
    <!-- customise panel (right-click the lock screen) -->
    <Border Name="Custom" Visibility="Collapsed" VerticalAlignment="Center" HorizontalAlignment="Center"
            CornerRadius="22" Background="#D91C1C1E" BorderBrush="#33FFFFFF" BorderThickness="1" Padding="24,18,24,10">
      <StackPanel Name="CustomRows" Width="360"/>
    </Border>
    <!-- liquid neck between the notch and the ball, redrawn every frame; behind the ball so it never covers it -->
    <Canvas IsHitTestVisible="False"><Path Name="Goo" Fill="Black"/></Canvas>
    <!-- recording "second ball" (iPhone two-island look): pops out of the notch's right end while recording.
         BallSlot keeps it at the notch's edge as the notch grows; at the end it stretches into the recording notch -->
    <Grid Name="BallRoot" VerticalAlignment="Top" HorizontalAlignment="Center" Visibility="Collapsed" IsHitTestVisible="False" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
      <Grid.RenderTransform><TransformGroup><TranslateTransform x:Name="BallSlot"/><TranslateTransform x:Name="BallPair"/></TransformGroup></Grid.RenderTransform>
      <Grid Name="BridgeBox" VerticalAlignment="Top" Visibility="Collapsed">
        <Rectangle Name="Bridge" Fill="Black" HorizontalAlignment="Center" VerticalAlignment="Center" Height="0" RadiusX="6" RadiusY="6">
          <Rectangle.RenderTransform><TranslateTransform x:Name="BridgeMove"/></Rectangle.RenderTransform>
        </Rectangle>
      </Grid>
      <Border Name="Ball" Background="Black" HorizontalAlignment="Center" VerticalAlignment="Top" RenderTransformOrigin="0.5,0.5">
        <Border.RenderTransform><TransformGroup><ScaleTransform x:Name="BallScale"/><TranslateTransform x:Name="BallMove"/></TransformGroup></Border.RenderTransform>
        <Ellipse Name="BallDot" Fill="#FF3B30" HorizontalAlignment="Center" VerticalAlignment="Center" Opacity="0">
          <Ellipse.RenderTransform><TranslateTransform x:Name="BallDotMove"/></Ellipse.RenderTransform>
        </Ellipse>
      </Border>
    </Grid>
    <Border Name="Island" VerticalAlignment="Top" HorizontalAlignment="Center" Background="Black" Cursor="Hand"
            xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
      <Border.RenderTransform><TransformGroup><TranslateTransform x:Name="IslShake"/><TranslateTransform x:Name="IslPair"/></TransformGroup></Border.RenderTransform>
      <Grid Name="IslandGrid">
        <!-- Face ID card (iPhone style): the notch grows into a square card with these in the middle -->
        <!-- Face ID setup: the notch grows into a card with your camera in a circle and a ring of ticks
             (one quarter per direction: up, right, down, left) that turn green as you move your head -->
        <Grid Name="Enroll" Opacity="0" Visibility="Collapsed">
          <StackPanel VerticalAlignment="Center" HorizontalAlignment="Center" RenderTransformOrigin="0.5,0.5">
            <StackPanel.RenderTransform><ScaleTransform x:Name="EnrollScale"/></StackPanel.RenderTransform>
            <Grid Name="EnrollRing" HorizontalAlignment="Center">
              <Canvas Name="Ticks"/>
              <Ellipse Name="Preview" HorizontalAlignment="Center" VerticalAlignment="Center" Fill="#202022"/>
              <!-- done: blue scanning rings spin over the blurred last frame, then become a green circle + tick -->
              <Viewbox Name="EnrollSpin" Opacity="0" RenderTransformOrigin="0.5,0.5">
                <Viewbox.RenderTransform><ScaleTransform x:Name="EnrollSpinScale"/></Viewbox.RenderTransform>
                <Canvas Width="24" Height="24" RenderTransformOrigin="0.5,0.5">
                  <Canvas.RenderTransform><RotateTransform x:Name="ERot"/></Canvas.RenderTransform>
                  <Canvas.Effect><DropShadowEffect Color="#40C8FF" BlurRadius="9" ShadowDepth="0" Opacity="1"/></Canvas.Effect>
                  <Ellipse Width="18" Height="18" Canvas.Left="3" Canvas.Top="3" Stroke="#64D2FF" StrokeThickness="1.3" RenderTransformOrigin="0.5,0.5">
                    <Ellipse.RenderTransform><TransformGroup><ScaleTransform x:Name="E1"/><RotateTransform Angle="0"/></TransformGroup></Ellipse.RenderTransform>
                  </Ellipse>
                  <Ellipse Name="ERing2" Width="18" Height="18" Canvas.Left="3" Canvas.Top="3" Stroke="#9BE7FF" StrokeThickness="1.1" Opacity="0.85" RenderTransformOrigin="0.5,0.5">
                    <Ellipse.RenderTransform><TransformGroup><ScaleTransform x:Name="E2"/><RotateTransform Angle="60"/></TransformGroup></Ellipse.RenderTransform>
                  </Ellipse>
                  <Ellipse Name="ERing3" Width="18" Height="18" Canvas.Left="3" Canvas.Top="3" Stroke="#0A84FF" StrokeThickness="1.1" Opacity="0.8" RenderTransformOrigin="0.5,0.5">
                    <Ellipse.RenderTransform><TransformGroup><ScaleTransform x:Name="E3"/><RotateTransform Angle="120"/></TransformGroup></Ellipse.RenderTransform>
                  </Ellipse>
                </Canvas>
              </Viewbox>
              <Viewbox Name="EnrollDone" Opacity="0">
                <Canvas Width="24" Height="24">
                  <Ellipse Name="EnrollCircle" Width="18" Height="18" Canvas.Left="3" Canvas.Top="3" Stroke="#34C759" StrokeThickness="1.4"
                           StrokeDashArray="41 41" StrokeDashOffset="41">
                    <Ellipse.RenderTransform><RotateTransform Angle="-90" CenterX="9" CenterY="9"/></Ellipse.RenderTransform>
                  </Ellipse>
                  <Path Name="EnrollCheck" Data="M7.5,12.5 L10.8,15.8 L16.8,9" Stroke="#34C759" StrokeThickness="1.6"
                        StrokeStartLineCap="Round" StrokeEndLineCap="Round" StrokeLineJoin="Round" StrokeDashArray="10 10" StrokeDashOffset="10" Opacity="0"/>
                </Canvas>
              </Viewbox>
            </Grid>
            <TextBlock Name="EnrollText" Foreground="White" FontFamily="SF Pro Text, Segoe UI" FontWeight="SemiBold"
                       TextAlignment="Center" TextWrapping="Wrap" HorizontalAlignment="Center"/>
          </StackPanel>
        </Grid>
        <!-- Face ID (iOS 26 style): the notch widens, grey Face ID on the left, blue scanning ball on the right -->
        <Grid Name="Card" Opacity="0">
          <Grid.Resources><SolidColorBrush x:Key="FB" x:Name="FaceBrush" Color="#8E8E93"/></Grid.Resources>
          <Viewbox Name="CardR" HorizontalAlignment="Right" VerticalAlignment="Center">
            <Grid Width="24" Height="24">
              <Grid Name="CardFace" RenderTransformOrigin="0.5,0.5">
              <Grid.RenderTransform><ScaleTransform x:Name="CardFaceScale"/></Grid.RenderTransform>
              <Path Name="FaceFrame" Stroke="{StaticResource FB}" StrokeThickness="1.7" StrokeStartLineCap="Round" StrokeEndLineCap="Round" StrokeLineJoin="Round" RenderTransformOrigin="0.5,0.5"
                    Data="M2,7 V4.5 A2.5,2.5 0 0 1 4.5,2 H7 M17,2 H19.5 A2.5,2.5 0 0 1 22,4.5 V7 M22,17 V19.5 A2.5,2.5 0 0 1 19.5,22 H17 M7,22 H4.5 A2.5,2.5 0 0 1 2,19.5 V17">
                <Path.RenderTransform><TransformGroup><ScaleTransform x:Name="FrameScale"/><RotateTransform x:Name="FrameRot"/></TransformGroup></Path.RenderTransform>
              </Path>
              <Canvas Name="FaceFeat">
                <Canvas.RenderTransform><TranslateTransform x:Name="FeatX"/></Canvas.RenderTransform>
                <Path Stroke="{StaticResource FB}" StrokeThickness="1.7" StrokeStartLineCap="Round" StrokeEndLineCap="Round" StrokeLineJoin="Round"
                      Data="M8,8.5 V10.5 M16,8.5 V10.5 M12.5,8.5 V13.5 H11.5"/>
                <Path Name="FaceSmile" Stroke="{StaticResource FB}" StrokeThickness="1.7" StrokeStartLineCap="Round" Data="M8.5,16.2 Q12,19 15.5,16.2"/>
                <Path Name="FaceFrown" Stroke="{StaticResource FB}" StrokeThickness="1.7" StrokeStartLineCap="Round" Opacity="0" Data="M8.5,18 Q12,15.2 15.5,18"/>
              </Canvas>
            </Grid>
              <Grid Name="CardSpinBox">
                <Canvas Name="CardSpin" RenderTransformOrigin="0.5,0.5">
                  <Canvas.RenderTransform><TransformGroup><ScaleTransform x:Name="CardSpinScale"/><RotateTransform x:Name="CardSpinRot"/></TransformGroup></Canvas.RenderTransform>
                  <Canvas.Effect><DropShadowEffect Color="#40C8FF" BlurRadius="9" ShadowDepth="0" Opacity="1"/></Canvas.Effect>
                  <Ellipse Width="18" Height="18" Canvas.Left="3" Canvas.Top="3" Stroke="#64D2FF" StrokeThickness="1.6" RenderTransformOrigin="0.5,0.5">
                    <Ellipse.RenderTransform><TransformGroup><ScaleTransform x:Name="C1"/><RotateTransform Angle="0"/></TransformGroup></Ellipse.RenderTransform>
                  </Ellipse>
                  <Ellipse Name="Ring2" Width="18" Height="18" Canvas.Left="3" Canvas.Top="3" Stroke="#9BE7FF" StrokeThickness="1.3" Opacity="0.85" RenderTransformOrigin="0.5,0.5">
                    <Ellipse.RenderTransform><TransformGroup><ScaleTransform x:Name="C2"/><RotateTransform Angle="60"/></TransformGroup></Ellipse.RenderTransform>
                  </Ellipse>
                  <Ellipse Name="Ring3" Width="18" Height="18" Canvas.Left="3" Canvas.Top="3" Stroke="#0A84FF" StrokeThickness="1.3" Opacity="0.8" RenderTransformOrigin="0.5,0.5">
                    <Ellipse.RenderTransform><TransformGroup><ScaleTransform x:Name="C3"/><RotateTransform Angle="120"/></TransformGroup></Ellipse.RenderTransform>
                  </Ellipse>
                </Canvas>
              </Grid>
              <Canvas Name="CardDone" Opacity="0" RenderTransformOrigin="0.5,0.5">
                <Canvas.RenderTransform><ScaleTransform x:Name="CardDoneScale"/></Canvas.RenderTransform>
                <Ellipse Name="CardCircle" Width="18" Height="18" Canvas.Left="3" Canvas.Top="3" Stroke="#34C759" StrokeThickness="1.7"
                         StrokeDashArray="34 34" StrokeDashOffset="34">
                  <Ellipse.RenderTransform><RotateTransform Angle="-90" CenterX="9" CenterY="9"/></Ellipse.RenderTransform>
                </Ellipse>
                <Path Name="CardCheck" Data="M7.5,12.5 L10.8,15.8 L16.8,9" Stroke="#34C759" StrokeThickness="1.8"
                      StrokeStartLineCap="Round" StrokeEndLineCap="Round" StrokeLineJoin="Round" StrokeDashArray="9 9" StrokeDashOffset="9"/>
              </Canvas>
            </Grid>
          </Viewbox>
        </Grid>
        <Viewbox Name="IslandLock" HorizontalAlignment="Left" VerticalAlignment="Center" RenderTransformOrigin="0.5,0.5">
          <Viewbox.RenderTransform><ScaleTransform x:Name="LockScale"/></Viewbox.RenderTransform>
          <Canvas Width="24" Height="24">
            <!-- iOS-style open: shackle lifts and swings on its left leg, so the right leg pops free -->
            <Path Data="M7.5,11 V7.5 A4.5,4.5 0 0 1 16.5,7.5 V11" Stroke="#F2FFFFFF" StrokeThickness="2.4"
                  StrokeStartLineCap="Round" StrokeEndLineCap="Round">
              <Path.RenderTransform><TransformGroup>
                <RotateTransform x:Name="ShackleRot" CenterX="7.5" CenterY="11"/>
                <TranslateTransform x:Name="Shackle"/>
              </TransformGroup></Path.RenderTransform>
            </Path>
            <Rectangle Canvas.Left="4.5" Canvas.Top="10.5" Width="15" Height="12" RadiusX="2.8" RadiusY="2.8" Fill="#F2FFFFFF"/>
          </Canvas>
        </Viewbox>
        <!-- "scanning" rings: three rings squashing on different beats look like one tumbling 3D gyroscope -->
        <Viewbox Name="IslandSpin" HorizontalAlignment="Right" VerticalAlignment="Center" Opacity="0" RenderTransformOrigin="0.5,0.5">
          <Viewbox.RenderTransform><ScaleTransform x:Name="GyroScale"/></Viewbox.RenderTransform>
          <Canvas Width="24" Height="24">
            <Canvas.RenderTransform><RotateTransform x:Name="SpinRot" CenterX="12" CenterY="12"/></Canvas.RenderTransform>
            <Canvas.Effect><DropShadowEffect Color="#34C759" BlurRadius="8" ShadowDepth="0" Opacity="1"/></Canvas.Effect>
            <Ellipse Width="18" Height="18" Canvas.Left="3" Canvas.Top="3" Stroke="#34C759" StrokeThickness="1.6" RenderTransformOrigin="0.5,0.5">
              <Ellipse.RenderTransform><TransformGroup><ScaleTransform x:Name="G1"/><RotateTransform Angle="0"/></TransformGroup></Ellipse.RenderTransform>
            </Ellipse>
            <Ellipse Width="18" Height="18" Canvas.Left="3" Canvas.Top="3" Stroke="#6BE38A" StrokeThickness="1.4" Opacity="0.85" RenderTransformOrigin="0.5,0.5">
              <Ellipse.RenderTransform><TransformGroup><ScaleTransform x:Name="G2"/><RotateTransform Angle="60"/></TransformGroup></Ellipse.RenderTransform>
            </Ellipse>
            <Ellipse Width="18" Height="18" Canvas.Left="3" Canvas.Top="3" Stroke="#22A447" StrokeThickness="1.4" Opacity="0.75" RenderTransformOrigin="0.5,0.5">
              <Ellipse.RenderTransform><TransformGroup><ScaleTransform x:Name="G3"/><RotateTransform Angle="120"/></TransformGroup></Ellipse.RenderTransform>
            </Ellipse>
          </Canvas>
        </Viewbox>
        <!-- done: circle draws itself, then the tick -->
        <Viewbox Name="IslandDone" HorizontalAlignment="Right" VerticalAlignment="Center" Opacity="0">
          <Canvas Width="24" Height="24">
            <Ellipse Name="DoneCircle" Width="18" Height="18" Canvas.Left="3" Canvas.Top="3" Stroke="#34C759" StrokeThickness="1.8"
                     StrokeDashArray="32 32" StrokeDashOffset="32">
              <Ellipse.RenderTransform><RotateTransform x:Name="DoneSpin" Angle="-90" CenterX="9" CenterY="9"/></Ellipse.RenderTransform>
            </Ellipse>
            <Path Name="DoneCheck" Data="M7.5,12.5 L10.8,15.8 L16.8,9" Stroke="#34C759" StrokeThickness="2"
                  StrokeStartLineCap="Round" StrokeEndLineCap="Round" StrokeLineJoin="Round" StrokeDashArray="8 8" StrokeDashOffset="8"/>
          </Canvas>
        </Viewbox>
        <Viewbox Name="IslandOk" HorizontalAlignment="Right" VerticalAlignment="Center" Opacity="0" RenderTransformOrigin="0.5,0.5">
          <Viewbox.RenderTransform><ScaleTransform x:Name="OkScale" ScaleX="0.4" ScaleY="0.4"/></Viewbox.RenderTransform>
          <Canvas Width="24" Height="24">
            <Path Stroke="#34C759" StrokeThickness="1.7" StrokeStartLineCap="Round" StrokeEndLineCap="Round" StrokeLineJoin="Round"
                  Data="M2,7 V4.5 A2.5,2.5 0 0 1 4.5,2 H7 M17,2 H19.5 A2.5,2.5 0 0 1 22,4.5 V7 M22,17 V19.5 A2.5,2.5 0 0 1 19.5,22 H17 M7,22 H4.5 A2.5,2.5 0 0 1 2,19.5 V17 M8,8.5 V10.5 M16,8.5 V10.5 M12.5,8.5 V13.5 H11.5 M8.5,16.2 Q12,19 15.5,16.2"/>
          </Canvas>
        </Viewbox>
      </Grid>
    </Border>
  </Grid>
</Window>
'@
$win = [Windows.Markup.XamlReader]::Load((New-Object System.Xml.XmlNodeReader $xaml))
Mark 'xaml'
function New-XamlLookup($root) {
  $cache = [Collections.Generic.Dictionary[string, object]]::new([StringComparer]::Ordinal)
  $lookup = {
    param($name)
    if (-not $cache.ContainsKey($name)) {
      $element = $root.FindName($name)
      if ($null -eq $element) { throw "Required XAML element '$name' was not found." }
      $cache[$name] = $element
    }
    $cache[$name]
  }
  $lookup.GetNewClosure()
}
$f = New-XamlLookup $win

# sizes follow the screen height (ratios measured from the macOS reference)
$H = [Windows.SystemParameters]::PrimaryScreenHeight
(& $f Top).Margin = "0,$([int]($H * 0.085)),0,0"
(& $f DateText).FontSize = $H * 0.026
(& $f TimeText).FontSize = $H * 0.125
(& $f TimeText).Margin = "0,$([int](-$H * 0.02)),0,0"
(& $f Bottom).Margin = "0,0,0,$([int]($H * 0.09))"
$d = $H * 0.05
(& $f AvatarBox).Width = $d; (& $f AvatarBox).Height = $d
(& $f Initial).FontSize = $d * 0.45
# notch size measured from your WacOS notch at 1920x1080: 215 x 38 px, opens to ~400 px wide
$W = [Windows.SystemParameters]::PrimaryScreenWidth
$islH = $H * 0.035; $islH2 = $H * 0.044; $islW = $W * 0.112; $islW2 = $W * 0.155
# other screens / scaling: match the WacOS menu bar height instead, keeping the same proportions
$mbr = [WinWindow]::MenuBarRatio()
if ($mbr -gt 0.01 -and $mbr -lt 0.1) { $islH = $H * $mbr; $islH2 = $islH * 1.257; $islW = $islH * 5.69; $islW2 = $islH * 7.87 }
# Dynamic Island shape (style.json "shape": "island", FakeLock.exe Settings): the pill floats a small gap below the
# top edge and the same gap above the menu bar's bottom edge, so it sits inside the bar (no screen space lost).
# Every pill then rounds all four corners. FAKELOCK_SHAPE overrides it for tests.
$shape = $env:FAKELOCK_SHAPE
$islCfg = $null; try { $islCfg = Get-Content (Join-Path $PSScriptRoot 'style.json') -Raw -ErrorAction Stop | ConvertFrom-Json } catch { if (Test-Path (Join-Path $PSScriptRoot 'style.json')) { Write-Log "style.json shape unreadable: $_" } }
if (-not $shape -and $islCfg) { $shape = $islCfg.shape }
$isIsland = $shape -eq 'island'
# island: the same gap above and below, so the pill floats inside the menu bar and never touches the window under it
$islGap = if ($isIsland) { [math]::Round($islH * 0.11) } else { 0 }
$islH -= 2 * $islGap
# Settings > Dynamic Island: height (% of default) and up/down nudge (px), since menu bars differ per PC
if ($isIsland -and $islCfg) {
  if ($islCfg.islandHeight) { $hs = [math]::Max(0.6, [math]::Min(1.4, [double]$islCfg.islandHeight / 100)); $islGap = [math]::Round($islGap - $islH * ($hs - 1) / 2); $islH *= $hs }
  if ($islCfg.islandOffset) { $islGap += [math]::Max(-15, [math]::Min(15, [double]$islCfg.islandOffset)) }
  $islGap = [math]::Max(0, $islGap)
}
# activity sizes keep the notch's base width ($islWA); the island rests short like the iPhone's (~3.6:1, no camera inside)
$islWA = $islW; if ($isIsland) { $islWA = [math]::Round($islH * 3.6) * 1.5; $islW = [math]::Round($islH * 3.6) }   # island: rests ~3.6:1 (2.4 looked too small); activities keep their iPhone-proportion sizes
# resting width as width:height (style.json "notchRatio", 1-6); default 1.8 matches a real Mac's small, almost round pill
$nr = 1.8; if ($islCfg -and $islCfg.notchRatio) { $nr = [math]::Max(1, [math]::Min(6, [double]$islCfg.notchRatio)) }
if ($isIsland) { $islW = [math]::Round($islH * $nr) }   # island only; notch keeps its MacBook width
$lockW = if ($isIsland) { [math]::Round($islH * 4.4) } else { $islW }   # lock screen only: rests wider, like the iPhone's island
# compact pills with nothing in the middle (progress ring, now playing without lyrics) hug their two ends
$cmpW = [math]::Max($islW * 1.1, $islH * 4.4)
# corners of a pill $h tall: the notch rounds only its bottom; the island rounds all four, fully round when compact
function Get-PillR([double]$h, [double]$notchR) { if ($isIsland) { [math]::Min($h / 2, $islH * 1.05) } else { $notchR } }
function New-PillCR([double]$r) { if ($isIsland) { New-Object Windows.CornerRadius $r } else { New-Object Windows.CornerRadius 0, 0, $r, $r } }
# Set-Squircle $border [-Clip]: Apple continuous corners (60% smoothing) from the border's own CornerRadius, kept in
# step with every later size / radius / colour change (winl.cs SqBorder). -Clip also trims the content to the shape.
$sqOk = [bool]('SqBorder' -as [type])   # an old WinL.dll still in use (not rebuilt yet): plain round corners, no crash
if (-not $sqOk) { Write-Log 'WinL.dll predates SqBorder: round corners until it rebuilds' }
function Set-Squircle($b, [switch]$Clip) { if ($sqOk) { [SqBorder]::Attach($b, 0.6, [bool]$Clip) } }
# Add-NotchEars $pill: macOS notch ears, small concave fillets at both top corners so a notch shape flows
# into the screen's top edge. They follow the pill's size, slide, opacity and visibility. Notch mode only.
$earR = [math]::Round($islH * 0.14, 1)
function Add-NotchEars($pill) {
  if ($isIsland) { return }
  $ears = foreach ($geo in "M0,0 L$earR,0 A$earR,$earR 0 0 0 0,$earR Z", "M$earR,0 L0,0 A$earR,$earR 0 0 1 $earR,$earR Z") {   # right ear, left ear
    $e = New-Object Windows.Shapes.Path; $e.Data = [Windows.Media.Geometry]::Parse($geo); $e.Fill = [Windows.Media.Brushes]::Black
    $e.Width = $earR; $e.Height = $earR; $e.HorizontalAlignment = 'Center'; $e.VerticalAlignment = 'Top'; $e.IsHitTestVisible = $false
    $e.RenderTransform = $pill.RenderTransform   # rides along with the pill's slide / shake
    [void]$e.SetBinding([Windows.UIElement]::OpacityProperty, (New-Object Windows.Data.Binding 'Opacity' -Property @{ Source = $pill }))
    $kids = $pill.Parent.Children; $kids.Insert($kids.IndexOf($pill), $e); $e   # just under the pill (above any wallpaper)
  }
  $place = { param($s) $o = $s.ActualWidth + $earR; $l = $s.Tag
    $l[0].Margin = New-Object Windows.Thickness ($o + $s.Margin.Left - $s.Margin.Right), $s.Margin.Top, 0, 0
    $l[1].Margin = New-Object Windows.Thickness 0, $s.Margin.Top, ($o - $s.Margin.Left + $s.Margin.Right), 0
    $v = if ($s.IsVisible -and $s.ActualWidth -gt 0) { 'Visible' } else { 'Hidden' }; foreach ($e in $l) { $e.Visibility = $v } }.GetNewClosure()
  $pill.Tag = $ears; $pill.Add_SizeChanged({ & $place $this }.GetNewClosure()); $pill.Add_IsVisibleChanged({ & $place $this }.GetNewClosure())
}
$isl = & $f Island
$isl.Width = $lockW; $isl.Height = $islH
$isl.CornerRadius = New-PillCR (Get-PillR $islH ($islH * 0.35)); $isl.Margin = New-Object Windows.Thickness 0, $islGap, 0, 0   # notch: square top, rounded bottom
Add-NotchEars $isl
(& $f IslandGrid).Margin = "$([int]($islH * 0.5)),0"
# second ball: a little smaller than the notch is tall, a small gap off its right end
$ballD = $islH * 0.92; $ballGap = $islH * 0.42; $ballTop = $islH * 0.04
$ballIn = $islW / 2 - $ballD / 2 - 2; $ballOut = $islW / 2 + $ballGap + $ballD / 2   # centre offsets from the notch centre
(& $f BallRoot).Margin = New-Object Windows.Thickness 0, ($ballTop + $islGap), 0, 0
(& $f BridgeBox).Height = $ballD
(& $f Ball).Width = $ballD; (& $f Ball).Height = $ballD; (& $f Ball).CornerRadius = New-Object Windows.CornerRadius ($ballD / 2)
(& $f BallDot).Width = $islH * 0.3; (& $f BallDot).Height = $islH * 0.3
(& $f Bridge).Width = $ballGap + $ballD * 0.3; (& $f BridgeMove).X = $islW / 2 + $ballGap / 2
# the ball rides the notch's right edge, so it slides out with the Face ID card instead of hiding under it
$isl.Add_SizeChanged({ if (-not $script:slotLock) { (& $f BallSlot).X = ($isl.ActualWidth - $islW) / 2 } })
# stretching into the recording notch: corners go from a round ball to the notch shape (square top, round bottom)
(& $f Ball).Add_SizeChanged({
  $b = & $f Ball; $t = [math]::Min([double]1, [math]::Max([double]0, ($b.ActualWidth - $ballD) / ($recW - $ballD)))
  $tr = $ballD / 2 * (1 - $t); $br = $tr + $islH * 0.35 * $t
  if ($isIsland) { $tr = $ballD / 2; $br = $ballD / 2 }   # island: the recording pill is round too
  $b.CornerRadius = New-Object Windows.CornerRadius $tr, $tr, $br, $br
})
(& $f IslandLock).Width = $islH * 0.55; (& $f IslandLock).Height = $islH * 0.55
# mirror the right icon: same distance from the notch edge to the icon's centre (lock is smaller, so +0.1)
(& $f IslandLock).Margin = "$([int](-$islH * 0.12)),0,0,0"
# right-hand icons sit further out so the WacOS notch underneath doesn't cover them while shrinking
foreach ($n in 'IslandOk', 'IslandSpin', 'IslandDone') { (& $f $n).Width = $islH * 0.75; (& $f $n).Height = $islH * 0.75; (& $f $n).Margin = "0,0,$([int](-$islH * 0.22)),0" }   # near the edge: the mic/camera dot needs the room
# Face ID card: roughly square like the iPhone's, a little narrower than the closed notch is wide
$cardH = $islH * 1.6; $cardW = $cardH * 3.4 * 0.95   # a little narrower than the volume HUD (Show-Activity)
foreach ($n in @('CardR')) { (& $f $n).Width = $cardH * 0.58; (& $f $n).Height = $cardH * 0.58 }
(& $f Card).Margin = "$([int]($cardH * 0.05)),0"
# corners grow with the height, so the pill rounds smoothly into the card while it opens and back
$isl.Add_SizeChanged({ $rr = Get-PillR $isl.ActualHeight ([math]::Min($isl.ActualHeight * 0.35, $islH * 0.45 + $isl.ActualHeight * 0.1)); $isl.CornerRadius = New-PillCR $rr })
Set-Squircle $isl -Clip
Set-Squircle (& $f Custom)

# Load-Bitmap <path>: returns a frozen BitmapImage decoded at screen width. Keeps RAM low and skips
# WPF's per-path image cache, so a changed desktop wallpaper (same path) is really reloaded.
function Load-Bitmap($path) {
  $b = New-Object Windows.Media.Imaging.BitmapImage
  # decode at screen width, not full resolution (a 5K wallpaper is ~60 MB decoded)
  # IgnoreImageCache: WPF caches by path, and the desktop wallpaper always has the same path,
  # so without it a changed wallpaper kept showing the old picture
  $b.BeginInit(); $b.CacheOption = 'OnLoad'; $b.CreateOptions = 'IgnoreImageCache'; $b.DecodePixelWidth = [int][Windows.SystemParameters]::PrimaryScreenWidth
  $b.UriSource = New-Object Uri $path; $b.EndInit(); $b.Freeze(); $b
}
# crop around the center like the Windows desktop ("Fill") does: WPF's UniformToFill keeps the top-left and
# cut a square picture's bottom off, so size the picture to cover the screen and center it with negative margins
function Set-BgSource($src) {
  $bg = & $f Bg; $bg.Source = $src; if (-not $src) { return }
  $k = [math]::Max($W / $src.PixelWidth, $H / $src.PixelHeight); $cw = $src.PixelWidth * $k; $ch = $src.PixelHeight * $k
  $bg.Stretch = 'Fill'; $bg.Width = $cw; $bg.Height = $ch
  $bg.Margin = New-Object Windows.Thickness (-($cw - $W) / 2), (-($ch - $H) / 2), (-($cw - $W) / 2), (-($ch - $H) / 2)
}
# Defer loading the full-screen wallpaper until Show-Lock unless we are locking at logon or running a self-test.
$script:bgInitialImg = $img
# Apply-Avatar: fills the round avatar with avatar.jpg, or falls back to a translucent circle
# showing the initials of the display name.
function Apply-Avatar {
  if (Test-Path $avatar) {
    try {
      $brush = New-Object Windows.Media.ImageBrush (Load-Bitmap $avatar); $brush.Stretch = 'UniformToFill'
      (& $f Avatar).Fill = $brush; (& $f Initial).Text = ''; return
    } catch { Write-Log "avatar load failed: $_" }
  }
  (& $f Avatar).Fill = New-Object Windows.Media.SolidColorBrush ([Windows.Media.Color]::FromArgb(0x99, 255, 255, 255))
  # monogram: first letters of the first and last word ("Jamie Lee" -> JL), one letter for a single name
  $parts = @($name -split '\s+' | Where-Object { $_ })
  (& $f Initial).Text = (($parts[0].Substring(0,1)) + $(if ($parts.Count -gt 1) { $parts[-1].Substring(0,1) } else { '' })).ToUpper()
}
Apply-Avatar
(& $f NameText).Text = $name

$script:lastClockKey = ''
function Update-ClockText([switch]$Force) {
  $now = Get-Date
  $key = "$($now.Year)-$($now.DayOfYear)-$($now.Hour)-$($now.Minute)"
  if (-not $Force -and $key -eq $script:lastClockKey) { return }
  $script:lastClockKey = $key
  (& $f DateText).Text = $now.ToString('dddd, d MMMM'); (& $f TimeText).Text = $now.ToString('HH:mm')
}
Update-ClockText -Force
# timer ticks only start once the script has finished loading, so the functions defined further down exist by then
$tick = {
  if ($win.IsVisible) { Update-ClockText }
  if ($style.color -eq 'Liquid Glass' -and $win.IsVisible) { Update-ClockGlass }   # also catches the video wallpaper starting / stopping
  Sync-Settings
}
$timer = New-Object Windows.Threading.DispatcherTimer
$timer.Interval = [TimeSpan]::FromSeconds(1); $timer.Add_Tick($tick); $timer.Start()

# ---------- Customisable style (FakeLock.exe Settings), saved in style.json ----------
$styleFile = Join-Path $PSScriptRoot 'style.json'
# feature switches (FakeLock.exe Settings writes them; missing = on)
$style = @{ font = 'Rounded'; weight = 'SemiBold'; color = 'Glass'; box = 'Frosted' }
function On([string]$k) { $style[$k] -ne $false }
# Read-StyleFile: style.json's keys over $style (keys it doesn't have keep their current value); throws if unreadable
function Read-StyleFile { if (Test-Path $styleFile) { (Get-Content $styleFile -Raw | ConvertFrom-Json).PSObject.Properties | ForEach-Object { $style[$_.Name] = $_.Value } } }
try { Read-StyleFile } catch { Write-Log "style.json unreadable, using defaults: $_" }
if ($faceOk -and $style.camera) { [FaceCam]::Device = $style.camera }   # webcam picked in FakeLock.exe Settings
$fonts = [ordered]@{ Rounded = 'SF Pro Rounded, Segoe UI Variable Display'; Display = 'SF Pro Display, Segoe UI Variable Display'
                     Serif = 'New York, Georgia'; Mono = 'SF Mono, Cascadia Mono, Consolas' }
$weights = 'Light', 'Regular', 'SemiBold', 'Bold'
$colors = [ordered]@{ Glass = ''; 'Liquid Glass' = ''; White = '#FFFFFF'; Pink = '#FF7AB8'; Orange = '#FFA24D'; Yellow = '#FFD95A'
                      Green = '#63E68C'; Blue = '#64BCFF'; Purple = '#BC94FF' }
$boxes = 'Frosted', 'Liquid Glass', 'Clear', 'Dark'
function New-Color([string]$hex, [byte]$a) { $c = [Windows.Media.ColorConverter]::ConvertFromString($hex); $c.A = $a; $c }
function New-Grad($top, $bottom) {
  $g = New-Object Windows.Media.LinearGradientBrush; $g.StartPoint = '0,0'; $g.EndPoint = '0,1'
  $g.GradientStops.Add((New-Object Windows.Media.GradientStop $top, 0))
  $g.GradientStops.Add((New-Object Windows.Media.GradientStop $bottom, 1)); $g
}
$box = & $f Box; $bgHost = & $f BgHost
# the blurred layer shows exactly the part of the wallpaper that sits behind the box
$glassBrush = New-Object Windows.Media.VisualBrush $bgHost
$glassBrush.ViewboxUnits = 'Absolute'; $glassBrush.Stretch = 'Fill'
(& $f BoxBlur).Fill = $glassBrush
# Set-BoxLens: aims a blurred copy at what's behind the box, for the lock window and its live-video twin. Liquid Glass
# blurs less and bends the copy near the edge (winl.cs GlassFx, as on the lock cards); no shader (old GPU) = plain frost.
function Set-BoxLens($lens, $blur, $brush, $pt) {
  $w = $box.ActualWidth; $h = $box.ActualHeight; $fx = $null; $p = 12
  if ($style.box -eq 'Liquid Glass') {
    try {
      $fx = New-Object FakeLockFx.GlassFx; $p = 24   # the bend reads from outside the box, so the copy reaches further
      $fx.Opt = New-Object Windows.Media.Media3D.Point4D 13, 14, 0.7, 0.25   # the card defaults are wider than this small pill
      $fx.Dim = 0.5   # darkens the middle, so the white text reads on a bright wallpaper
      $fx.SetGeo($w + 2 * $p, $h + 2 * $p, $p, $h / 2)
    } catch { $fx = $null; $p = 12; Write-LogOnce 'boxfx' "password box: glass shader off: $_" }
  }
  $brush.Viewbox = New-Object Windows.Rect ($pt.X - $p), ($pt.Y - $p), ($w + 2 * $p), ($h + 2 * $p)
  [Windows.Controls.Canvas]::SetLeft($lens, -$p - 1); [Windows.Controls.Canvas]::SetTop($lens, -$p - 1)   # 1 = the box border
  $lens.Width = $w + 2 * $p; $lens.Height = $h + 2 * $p
  $blur.Effect.Radius = $(if ($fx) { 4 } else { 22 }); $lens.Effect = $fx
}
# Re-aim the blurred copy only when the box really moved or resized. Updating it on every layout pass
# made WPF lay out again, an endless loop that kept the UI thread busy and made Win+L feel dead.
$box.Add_LayoutUpdated({
  if ($box.ActualWidth -eq 0) { return }
  $pt = $box.TransformToVisual($bgHost).Transform((New-Object Windows.Point 0, 0))
  $key = '{0:N0},{1:N0},{2:N0},{3:N0},{4}' -f $pt.X, $pt.Y, $box.ActualWidth, $box.ActualHeight, $style.box
  if ($key -eq $script:glassKey) { return }
  $script:glassKey = $key
  Set-BoxLens (& $f BoxLens) (& $f BoxBlur) $glassBrush $pt
  $rr = $box.ActualHeight / 2 - 1
  (& $f BoxGrid).Clip = New-Object Windows.Media.RectangleGeometry (New-Object Windows.Rect 0, 0, ($box.ActualWidth - 2), ($box.ActualHeight - 2)), $rr, $rr
})
# Set-Style: applies the current $style (from style.json / the Customise panel: font, weight,
# colour, password-box look) to the clock, date and password box.
function Set-Style {
  $tt = & $f TimeText; $dt = & $f DateText
  $fam = New-Object Windows.Media.FontFamily $fonts[$style.font]
  $tt.FontFamily = $fam; $dt.FontFamily = $fam
  $tt.FontWeight = (New-Object Windows.FontWeightConverter).ConvertFromString($style.weight)
  if ($style.color -eq 'Liquid Glass') {
    $dt.Foreground = New-Object Windows.Media.SolidColorBrush (New-Color '#FFFFFF' 0xD9)   # clock: Update-ClockGlass
  } elseif ($style.color -eq 'Glass' -or -not $colors[$style.color]) {
    $tt.Foreground = (New-Object Windows.Media.SolidColorBrush (New-Color '#FFFFFF' 0xB3))   # flat, no gradient, a little see-through
    $dt.Foreground = New-Object Windows.Media.SolidColorBrush (New-Color '#FFFFFF' 0xD9)
  } else {
    $hex = $colors[$style.color]
    $tt.Foreground = New-Grad (New-Color $hex 0xF2) (New-Color $hex 0xB8)
    $dt.Foreground = New-Object Windows.Media.SolidColorBrush (New-Color $hex 0xE0)
  }
  $blur = & $f BoxBlur; $tint = & $f BoxTint
  switch ($style.box) {
    'Clear' { $blur.Visibility = 'Collapsed'; $tint.Fill = New-Object Windows.Media.SolidColorBrush (New-Color '#FFFFFF' 0x1A)
              $box.BorderBrush = New-Grad (New-Color '#FFFFFF' 0x99) (New-Color '#FFFFFF' 0x22); $box.BorderThickness = 1 }
    'Dark'  { $blur.Visibility = 'Collapsed'; $tint.Fill = New-Object Windows.Media.SolidColorBrush (New-Color '#000000' 0x80)
              $box.BorderThickness = 0 }
    'Liquid Glass' { $blur.Visibility = 'Visible'; $tint.Fill = New-Grad (New-Color '#FFFFFF' 0x1F) (New-Color '#FFFFFF' 0x0D)
              $box.BorderBrush = New-Grad (New-Color '#FFFFFF' 0x66) (New-Color '#FFFFFF' 0x14); $box.BorderThickness = 1 }
    default { $blur.Visibility = 'Visible'; $tint.Fill = New-Object Windows.Media.SolidColorBrush (New-Color '#FFFFFF' 0x30)
              $box.BorderBrush = New-Grad (New-Color '#FFFFFF' 0x8C) (New-Color '#FFFFFF' 0x1A); $box.BorderThickness = 1 }
  }
  $box.InvalidateArrange()   # a style change alone may not lay out: make LayoutUpdated re-aim the glass
  if ($vGlass) { Set-VGlass }   # live-video glass follows the box style
  $script:clockKey = ''; Update-ClockGlass
}
# Liquid Glass clock: the blurred wallpaper copy is aimed at the clock and clipped to the digit outlines, under a
# light tint, with the lit bevel on top. Re-done only when the time, size or position changes (same
# guard as the password box). With the live video wallpaper BgHost is hidden, so it falls back to the Glass gradient.
$clockBrush = New-Object Windows.Media.VisualBrush $bgHost
$clockBrush.ViewboxUnits = 'Absolute'; $clockBrush.Stretch = 'Fill'
(& $f ClockBlur).Fill = $clockBrush
# Get-ClockShape: the outline of the time where TimeText ($tt) draws it ($x,$y), with the colon level with the middle of the digits
function Get-ClockShape($tt, [double]$x, [double]$y) {
  $tf = New-Object Windows.Media.Typeface $tt.FontFamily, $tt.FontStyle, $tt.FontWeight, $tt.FontStretch
  $all = New-Object Windows.Media.GeometryGroup; $all.FillRule = 'Nonzero'; $mid = $null
  foreach ($ch in $tt.Text.ToCharArray()) {
    $ft = New-Object Windows.Media.FormattedText ([string]$ch), ([Globalization.CultureInfo]::InvariantCulture), 'LeftToRight', $tf, $tt.FontSize, ([Windows.Media.Brushes]::White), 1.0
    $g = $ft.BuildGeometry((New-Object Windows.Point $x, $y)).GetOutlinedPathGeometry(0.05, 'Absolute'); $b = $g.Bounds; $x += $ft.WidthIncludingTrailingWhitespace
    if ($b.IsEmpty) { continue }
    if ($ch -ne ':') { $mid = $b.Y + $b.Height / 2 } elseif ($null -ne $mid) { $g.Transform = New-Object Windows.Media.TranslateTransform 0, ($mid - $b.Y - $b.Height / 2) }
    $all.Children.Add($g)
  }
  $all
}
function Update-ClockGlass {
  $tt = & $f TimeText; $cg = & $f ClockGlass
  $on = $style.color -eq 'Liquid Glass' -and -not $script:vidLive
  if (-not $on) {
    if ($cg.Visibility -ne 'Collapsed') { $cg.Visibility = 'Collapsed'; $cg.Clip = $null; (& $f ClockRim).Visibility = 'Collapsed' }
    if ($style.color -eq 'Liquid Glass') { $tt.Foreground = (New-Object Windows.Media.SolidColorBrush (New-Color '#FFFFFF' 0xB3)) }
    $script:clockKey = ''; return
  }
  if ($cg.ActualWidth -eq 0 -and $cg.Visibility -eq 'Visible') { return }
  $box = & $f ClockBox
  if ($box.ActualWidth -eq 0) { return }
  try { $pt = $box.TransformToVisual($bgHost).Transform((New-Object Windows.Point 0, 0)) } catch { return }
  $o = $tt.TranslatePoint((New-Object Windows.Point 0, 0), $box)
  $key = '{0:N0},{1:N0},{2:N0},{3:N0},{4},{5},{6},{7:N1}' -f $pt.X, $pt.Y, $box.ActualWidth, $box.ActualHeight, $tt.Text, $style.font, $style.weight, $tt.FontSize
  if ($key -eq $script:clockKey) { return }
  $script:clockKey = $key
  $pad = 30; $w = $box.ActualWidth; $h = $box.ActualHeight
  $clockBrush.Viewbox = New-Object Windows.Rect ($pt.X - $pad), ($pt.Y - $pad), ($w + 2 * $pad), ($h + 2 * $pad)
  $bl = & $f ClockBlur
  [Windows.Controls.Canvas]::SetLeft($bl, -$pad); [Windows.Controls.Canvas]::SetTop($bl, -$pad); $bl.Width = $w + 2 * $pad; $bl.Height = $h + 2 * $pad
  $rim = & $f ClockRim; $sk = "$($tt.Text),$($style.font),$($style.weight),$($tt.FontSize),$w,$h,$($o.X),$($o.Y)"
  if ($sk -ne $script:clockShapeKey) {   # a clock that only moved keeps its digits
    $script:clockShapeKey = $sk; $script:clockGeo = Get-ClockShape $tt $o.X $o.Y; $rim.Width = $w; $rim.Height = $h
    $rim.Source = [FakeLockFx.ClockBevel]::Render($script:clockGeo, $w, $h, 2, $tt.FontSize * 0.05) }
  $cg.Clip = $script:clockGeo; $rim.Visibility = 'Visible'
  $tt.Foreground = [Windows.Media.Brushes]::Transparent
  $cg.Visibility = 'Visible'
}
(& $f ClockBox).Add_LayoutUpdated({ if ($style.color -eq 'Liquid Glass') { Update-ClockGlass } })
Set-Style
# Sync-Settings: picks up changes saved by FakeLock.exe Settings (style.json, name.txt, avatar) and its
# one-shot requests in request.txt (faceSetup / faceTest / faceReset / lock), authenticated when a password is configured.
$reqFile = Join-Path $PSScriptRoot 'request.txt'
$script:settingsDirty = $true
$script:reqDirty = $true
try {
  $script:rootWatcher = New-Object IO.FileSystemWatcher $PSScriptRoot
  $script:rootWatcher.IncludeSubdirectories = $false
  $script:rootWatcher.NotifyFilter = [IO.NotifyFilters]'FileName, LastWrite'
  $onRootChange = {
    $n = $Event.SourceEventArgs.Name
    if ($n -eq 'rec.toggle') { $script:recTogglePending = $true }
    elseif ($n -eq 'settings.req') { $script:reqDirty = $true }
    elseif ($n -in 'style.json', 'name.txt', 'avatar.jpg') { $script:settingsDirty = $true }
  }
  $null = Register-ObjectEvent $script:rootWatcher Created -Action $onRootChange
  $null = Register-ObjectEvent $script:rootWatcher Changed -Action $onRootChange
  $null = Register-ObjectEvent $script:rootWatcher Renamed -Action $onRootChange
  $script:rootWatcher.EnableRaisingEvents = $true
} catch { $script:rootWatcher = $null }
function Sync-Settings {
  if ($script:settingsDirty -or -not $script:rootWatcher) {
    $script:settingsDirty = $false
    $stamp = (@($styleFile, $nameFile, $avatar) | ForEach-Object { if (Test-Path $_) { (Get-Item $_).LastWriteTimeUtc.Ticks } }) -join ','
    if ($script:setStamp -and $stamp -ne $script:setStamp) {
      try {
        Read-StyleFile
        Set-Style; Apply-Avatar
        if ($faceOk -and $style.camera) { [FaceCam]::Device = $style.camera }
        if (Test-Path $nameFile) { $script:name = (Get-Content $nameFile -Raw).Trim(); (& $f NameText).Text = $script:name }
        Write-Log 'settings reloaded'
      } catch { Write-Log "settings reload failed: $_" }
    }
    $script:setStamp = $stamp
  }
  if (-not $script:reqDirty -and $script:rootWatcher) { return }
  $script:reqDirty = $false
  if (-not (Test-Path $reqFile)) { return }
  try {
    $requestText = (Get-Content $reqFile -Raw -ErrorAction Stop).Trim()
    $passwordConfigured = Test-Path -LiteralPath $pwFile
    $passwordHash = if ($passwordConfigured) { (Get-Content $pwFile -Raw -ErrorAction Stop).Trim() } else { '' }
  } catch {
    Remove-Item $reqFile -ErrorAction SilentlyContinue
    Write-Log "settings request could not be read: $_"
    return
  }
  Remove-Item $reqFile -ErrorAction SilentlyContinue
  $req = Get-AuthorizedSettingsAction $requestText $passwordConfigured $passwordHash
  if ($null -eq $req) { Write-Log 'settings request rejected'; return }
  Write-Log "settings request: $req"
  switch ($req) {
    'faceReset' { if ($faceOk) { try { [FaceCam]::Reset(); Write-Log 'Face ID reset' } catch { Write-Log "Face ID reset failed: $_" } } }
    'faceSetup' { if ($faceOk) { if (-not $win.IsVisible) { Show-Lock }; Start-FaceEnrollment } }
    'faceTest'  { if ($faceOk) { if (-not $win.IsVisible) { Show-Lock }; Start-Face } }
    'lock'      { if (-not $win.IsVisible) { Show-Lock } }
    { $_ -match '^timer \d+$' } { Start-NotchTimer ([int]($req -split ' ')[1]) }   # "timer <seconds>": start the notch timer
    'timerSet'  { if ($script:activity.Kind -eq 'timer-set') { Close-Activity } else { Show-TimerSet } }   # open / close the timer ruler
    default     { Write-Log "unknown settings request: $req" }
  }
}

# ---------- Live wallpaper (wallpaper.mp4) in its own plain window under the lock ----------
# Playing video inside the transparent (layered) lock window made it redraw and copy the whole screen
# on the CPU every frame (~half a core, ~265 MB). A normal window is composited by the GPU, so the
# video plays there, and the lock window turns see-through over it and only redraws when it changes.
# The still (first frame) covers the swap, and the current frame is frozen back into it on unlock.
[xml]$vidXaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        WindowStyle="None" ResizeMode="NoResize" Topmost="True" ShowInTaskbar="False"
        ShowActivated="False" Focusable="False" Background="Black">
  <Grid>
    <MediaElement Name="Vid" Stretch="UniformToFill" LoadedBehavior="Manual" UnloadedBehavior="Manual" IsMuted="True"/>
    <!-- frosted glass for the password box, blurred from the live video right here (the lock window's
         own glass can't see another window) -->
    <Canvas>
      <Grid Name="VGlass">
        <Canvas><Grid Name="VLens" ClipToBounds="True"><Rectangle Name="VBlur"><Rectangle.Effect><BlurEffect Radius="22" KernelType="Gaussian"/></Rectangle.Effect></Rectangle></Grid></Canvas>
      </Grid>
    </Canvas>
  </Grid>
</Window>
'@
$vidWin = $null; $vid = $null; $vGlass = $null; $vBlur = $null; $vBrush = $null
$nearClear = New-Object Windows.Media.SolidColorBrush ([Windows.Media.Color]::FromArgb(1, 0, 0, 0))   # alpha 1: invisible but still catches clicks
function Ensure-VidWin {
  if ($script:vidWin) { return }
  $script:vidWin = [Windows.Markup.XamlReader]::Load((New-Object System.Xml.XmlNodeReader $vidXaml))
  $script:vidWin.Left = 0; $script:vidWin.Top = 0; $script:vidWin.Width = $W; $script:vidWin.Height = $H
  $script:vid = $script:vidWin.FindName('Vid'); $script:vGlass = $script:vidWin.FindName('VGlass'); $script:vBlur = $script:vidWin.FindName('VBlur')
  $script:vBrush = New-Object Windows.Media.VisualBrush $script:vid
  $script:vBrush.ViewboxUnits = 'Absolute'; $script:vBrush.Stretch = 'Fill'; $script:vBlur.Fill = $script:vBrush
  $script:vGlass.RenderTransform = $box.RenderTransform   # same Shake transform, so the glass shakes with the box
  $script:vid.Add_MediaEnded({ $script:vid.Position = [TimeSpan]::Zero; $script:vid.Play() })   # loop
  $script:vid.Add_MediaFailed({ Write-Log "video failed: $($_.ErrorException.Message)"; Stop-Video })
  $script:vid.Add_MediaOpened({ Set-VidLive })
}
# Set-VidLive: gives the decoder a moment to put frames up, then lets the lock window go see-through
function Set-VidLive {
  $t = New-Object Windows.Threading.DispatcherTimer; $t.Interval = [TimeSpan]::FromMilliseconds(150)
  $t.Add_Tick({
    $this.Stop()
    if (-not $vidWin -or -not $vidWin.IsVisible -or $script:unlocking) { return }
    $script:vidLive = $true
    (& $f BgHost).Visibility = 'Hidden'; (& $f Shade).Fill = $nearClear; (& $f BoxBlur).Opacity = 0
  })
  $t.Start()
}
# Set-VGlass: lines the live-video glass up with the password box (both windows cover the screen from 0,0)
function Set-VGlass {
  if (-not $vGlass -or $box.ActualWidth -eq 0) { return }
  $pt = $box.TransformToVisual($win).Transform((New-Object Windows.Point 0, 0))
  $bw = $box.ActualWidth; $bh = $box.ActualHeight; $rr = $bh / 2 - 1
  [Windows.Controls.Canvas]::SetLeft($vGlass, $pt.X + 1); [Windows.Controls.Canvas]::SetTop($vGlass, $pt.Y + 1)
  $vGlass.Width = $bw - 2; $vGlass.Height = $bh - 2
  $vGlass.Clip = New-Object Windows.Media.RectangleGeometry (New-Object Windows.Rect 0, 0, ($bw - 2), ($bh - 2)), $rr, $rr
  Set-BoxLens ($vidWin.FindName('VLens')) $vBlur $vBrush $pt
  $vGlass.Visibility = $(if ($script:noPw) { 'Hidden' } else { (& $f BoxBlur).Visibility })
}
# Start-Video: plays wallpaper.mp4 in its own plain window under the lock (GPU-composited, far cheaper
# than video inside the layered window) and lines up a live blurred copy behind the password box.
# Does nothing when there is no video, the lock is hidden, or an unlock is running.
function Start-Video {
  if (-not (On 'liveWallpaper') -or -not (Test-Path $video) -or -not $win.IsVisible -or $script:unlocking -or ($vidWin -and $vidWin.IsVisible)) { return }
  Ensure-VidWin
  Set-VGlass
  # the lock still scales in while this runs: line the glass up again once it has settled
  $t = New-Object Windows.Threading.DispatcherTimer; $t.Interval = [TimeSpan]::FromMilliseconds(900); $t.Add_Tick({ $this.Stop(); Set-VGlass }); $t.Start()
  # locked again within ~1.4 s of an unlock: the player is only paused on the frame frozen into the still,
  # so carry on from there (seamless). The same Source would never fire MediaOpened, so go live ourselves.
  $script:vidResume = [bool]$vid.Source
  if (-not $script:vidResume) { $vid.Source = New-Object Uri $video }
  # show it off-screen, put the lock back on top, then slide it in underneath: it never covers the lock.
  # The raise waits a moment: done in the same pass as Show() it lost to it and the video covered the lock.
  $vidWin.Left = -$W * 3; $vidWin.Show()
  $vid.Play()
  $vs = New-Object Windows.Threading.DispatcherTimer; $vs.Interval = [TimeSpan]::FromMilliseconds(50)
  $vs.Add_Tick({ $this.Stop()
    if (-not $vidWin.IsVisible) { return }
    if ($win.IsVisible -and -not $script:unlocking) { [WinWindow]::Raise((New-Object Windows.Interop.WindowInteropHelper $win).Handle); $vidWin.Left = 0 } else { Stop-Video; return }
    if ($script:vidResume) { Set-VidLive } })
  $vs.Start()
}
# Stop-Video: freezes the current video frame into the still wallpaper (so the unlock fade starts
# from exactly what was on screen), hides the video window and releases the player.
function Stop-Video {
  if (-not $vidWin) { $script:vidLive = $false; return }
  # freeze the frame on screen into the still, so the unlock fade starts from exactly what you saw
  if ($script:vidLive) {
    try {
      $s = [Windows.PresentationSource]::FromVisual($win).CompositionTarget.TransformToDevice.M11
      $rtb = New-Object Windows.Media.Imaging.RenderTargetBitmap ([int]($W * $s)), ([int]($H * $s)), (96 * $s), (96 * $s), ([Windows.Media.PixelFormats]::Pbgra32)
      $rtb.Render($vid); $rtb.Freeze()
      Set-BgSource $rtb; $script:imgStamp = $null   # next lock reloads the real still
    } catch { Write-Log "video freeze failed: $_" }
  }
  $script:vidLive = $false
  (& $f BgHost).Visibility = 'Visible'; if (-not $script:swiping) { (& $f Shade).Fill = [Windows.Media.Brushes]::Black }; (& $f BoxBlur).Opacity = 1
  if ($vidWin.IsVisible) { $vidWin.Hide() }
  if ($script:unlocking) {
    # unlocking: the player's teardown finishes on the UI thread a moment later and stalled the unlock motion,
    # so pause now (hidden anyway) and close it once the motion is over
    $vid.Pause()
    $vc = New-Object Windows.Threading.DispatcherTimer; $vc.Interval = [TimeSpan]::FromMilliseconds(1400)
    $vc.Add_Tick({ $this.Stop(); if (-not $vidWin.IsVisible) { $vid.Stop(); $vid.Close(); $vid.Source = $null } }); $vc.Start()
  } else { $vid.Stop(); $vid.Close(); $vid.Source = $null }
}

$pw = & $f Pwd
$script:passwordTask = $null
$script:passwordTaskPassword = $null
$script:passwordTaskStored = $null
$script:passwordTaskFromEnter = $false
$script:passwordEnterPending = $false
$passwordDebounce = New-Object Windows.Threading.DispatcherTimer
$passwordDebounce.Interval = [TimeSpan]::FromMilliseconds(250)
$passwordCheckPoll = New-Object Windows.Threading.DispatcherTimer
$passwordCheckPoll.Interval = [TimeSpan]::FromMilliseconds(40)
function Reject-Password {
  $pw.Password = ''
  $shake = New-Object Windows.Media.Animation.DoubleAnimation -10, 10, ([TimeSpan]::FromMilliseconds(50))
  $shake.AutoReverse = $true; $shake.RepeatBehavior = New-Object Windows.Media.Animation.RepeatBehavior 3
  $shake.FillBehavior = 'Stop'
  (& $f Shake).BeginAnimation([Windows.Media.TranslateTransform]::XProperty, $shake)
}
function Start-PasswordVerification([string]$password, [switch]$FromEnter) {
  if ($script:passwordTask) {
    if ($FromEnter) { $script:passwordEnterPending = $true }
    return
  }
  try {
    $stored = (Get-Content -LiteralPath $pwFile -Raw -ErrorAction Stop).Trim()
    $script:passwordTaskPassword = $password
    $script:passwordTaskStored = $stored
    $script:passwordTaskFromEnter = [bool]$FromEnter -or $script:passwordEnterPending
    $script:passwordEnterPending = $false
    $script:passwordTask = [PasswordKdf]::CheckAsync($password, $stored)
    $passwordCheckPoll.Start()
  } catch {
    Write-Log "password verification failed: $_"
    if ($FromEnter) { Reject-Password }
  }
}
$passwordCheckPoll.Add_Tick({
  $task = $script:passwordTask
  if (-not $task -or -not $task.IsCompleted) { return }
  $passwordCheckPoll.Stop()
  $tested = $script:passwordTaskPassword
  $stored = $script:passwordTaskStored
  $taskFromEnter = $script:passwordTaskFromEnter
  $pendingEnter = $script:passwordEnterPending
  $script:passwordTask = $null
  $script:passwordTaskPassword = $null
  $script:passwordTaskStored = $null
  $script:passwordTaskFromEnter = $false
  $script:passwordEnterPending = $false
  try { $result = $task.GetAwaiter().GetResult() }
  catch { Write-Log "password verification failed: $_"; $result = $null }
  $samePassword = $pw.Password -ceq $tested
  $fromEnter = $pendingEnter -or ($samePassword -and $taskFromEnter)
  if (-not $samePassword) {
    if ($pw.Password -and (Test-Path -LiteralPath $pwFile)) {
      if ($fromEnter) { Start-PasswordVerification $pw.Password -FromEnter }
      else { $passwordDebounce.Start() }
    }
    return
  }
  if (-not (Test-Path -LiteralPath $pwFile)) { Unlock; return }
  try { $currentStored = (Get-Content -LiteralPath $pwFile -Raw -ErrorAction Stop).Trim() }
  catch { Write-Log "password verification failed: $_"; if ($fromEnter) { Reject-Password }; return }
  if ($currentStored -cne $stored) { Start-PasswordVerification $pw.Password -FromEnter:$fromEnter; return }
  if ($result -and $result.Valid) {
    if ($result.UpgradeHash) {
      try {
        if ((Get-Content -LiteralPath $pwFile -Raw -ErrorAction Stop).Trim() -ceq $stored) {
          [IO.File]::WriteAllText($pwFile, $result.UpgradeHash, [Text.Encoding]::ASCII)
          Write-Log 'password: upgraded an old hash to PBKDF2-SHA256'
        }
      } catch { Write-Log "password hash migration failed: $_" }
    }
    if ($faceOk -and $script:faceUi -eq 'failed' -and [FaceCam]::LearnLast()) { Write-Log 'Face ID: learned this look (password after a miss)' }
    Unlock
  } elseif ($fromEnter) { Reject-Password }
})
$passwordDebounce.Add_Tick({
  $passwordDebounce.Stop()
  if ($pw.Password -and (Test-Path -LiteralPath $pwFile)) { Start-PasswordVerification $pw.Password }
})
$pw.Add_PasswordChanged({
  (& $f Hint).Visibility = if ($pw.Password) { 'Hidden' } else { 'Visible' }
  $script:passwordEnterPending = $false
  $passwordDebounce.Stop()
  if ($pw.Password -and (Test-Path $pwFile)) { $passwordDebounce.Start() }
})
# New-Anim from to ms [begin] [ease]: one DoubleAnimation from -> to over <ms>, starting after <begin> ms.
# Returns the animation; the caller starts it with BeginAnimation(property, anim).
# Windows "Animation effects" off (or FAKELOCK_NOMOTION): these jump straight to their end value; start delays
# are kept so sequences stay in order. shortcut: the per-frame springs (Spring/SpringPop, liquid balls) still move.
$script:motion = [Windows.SystemParameters]::ClientAreaAnimation -and -not $env:FAKELOCK_NOMOTION
function New-Anim($from, $to, $ms, $begin = 0, $ease = $null) {
  if (-not $script:motion) { $ms = 0 }
  $a = New-Object Windows.Media.Animation.DoubleAnimation $from, $to, ([TimeSpan]::FromMilliseconds($ms))
  $a.BeginTime = [TimeSpan]::FromMilliseconds($begin)
  if ($ease) { $a.EasingFunction = $ease }
  $a
}
# keyframes: each item is @(ms, value[, easing into this frame]); one timeline per property avoids jumps
function New-Keys($frames) {
  $a = New-Object Windows.Media.Animation.DoubleAnimationUsingKeyFrames
  foreach ($k in $frames) {
    $kt = [Windows.Media.Animation.KeyTime]::FromTimeSpan([TimeSpan]::FromMilliseconds($k[0]))
    # no motion: step to each value at its time (holds such as "show Saved, then hide" keep their timing)
    if (-not $script:motion) { [void]$a.KeyFrames.Add((New-Object Windows.Media.Animation.DiscreteDoubleKeyFrame ([double]$k[1]), $kt)); continue }
    $kf = New-Object Windows.Media.Animation.EasingDoubleKeyFrame ([double]$k[1]), $kt
    if ($k.Count -gt 2) { $kf.EasingFunction = $k[2] }
    [void]$a.KeyFrames.Add($kf)
  }
  $a
}
# Step-Spring x v to w dt: one frame of a critically damped spring (damping ratio 1, Apple's default: settles
# with no wobble). Exact solution, so 60 Hz and 144 Hz move the same. The velocity carries over, so a flick or
# fast wheel keeps its speed, and a target pulled back inside an edge makes the rebound. Returns @(x, v).
# For gestures and per-frame motion; one-shot moves use New-Anim / New-Keys with SpringSettle (the same curve).
function Step-Spring([double]$x, [double]$v, [double]$to, [double]$w, [double]$dt) {
  if (-not $script:motion) { return @($to, 0.0) }
  $c1 = $x - $to; $c2 = $v + $w * $c1; $e = [math]::Exp(-$w * $dt)
  @(($to + ($c1 + $c2 * $dt) * $e), (($c2 - $w * ($c1 + $c2 * $dt)) * $e))
}
# Get-Rubber over size: how far content moves when pushed $over past its edge (Apple's rubber band: follows at
# first, stiffens, never gets past $size)
function Get-Rubber([double]$over, [double]$size) { [math]::Sign($over) * (1 - 1 / ([math]::Abs($over) * 0.55 / $size + 1)) * $size }
# Get-Stretch p lo hi size: where to draw position $p kept between $lo and $hi: as is inside, rubber band past either end
function Get-Stretch([double]$p, [double]$lo, [double]$hi, [double]$size) {
  if ($p -gt $hi) { $hi + (Get-Rubber ($p - $hi) $size) } elseif ($p -lt $lo) { $lo + (Get-Rubber ($p - $lo) $size) } else { $p } }
# Get-FrameDt key: seconds since this loop's last frame (capped, so a stall or the first frame never jumps);
# Get-FrameDt key -Reset when the loop goes idle
$script:frameSw = [Diagnostics.Stopwatch]::StartNew(); $script:frameAt = @{}
function Get-FrameDt([string]$k, [switch]$Reset) {
  if ($Reset) { $script:frameAt.Remove($k); return 0.0 }
  $now = $script:frameSw.Elapsed.TotalSeconds; $l = $script:frameAt[$k]; $script:frameAt[$k] = $now
  if ($null -eq $l) { 1.0 / 60 } else { [math]::Min(1.0 / 30, $now - $l) }
}
# Unlock [-Face] [-Swipe]: the single way out of the lock (password, Face ID or swipe).
# Turns the camera and video off, plays the notch / shackle / Face ID tick animation, fades the
# scene out and shrinks the window to the notch. $script:unlocking makes repeat calls no-ops.
function Unlock([switch]$Face, [switch]$Swipe) {
  if ($script:unlocking) { return }
  $script:unlocking = $true
  if ($script:muActOff) { Set-MusicActivityHidden $false }   # notch pill back before the handoff (Set-MusicMode)
  if (-not $actWin.IsVisible) { $actWin.ShowActivated = $false; $actWin.Show() }   # the empty notch under the lock island (Show-Lock hid it)
  $script:lastTick = $null   # a timer gap from while the lock was up must not read as "woke from sleep" and re-lock
  Stop-Face   # camera off the moment we unlock
  (& $f FaceHint).Visibility = 'Hidden'
  # Face ID: hold the green success in the card for a moment, then let the desktop in
  $script:swiping = [bool]$Swipe
  $d = if ($Face -and -not $Swipe) { 700 } else { 0 }   # swipe: you already saw the tick while it waited
  # live wallpaper keeps playing through the Face ID hold, then freezes into the still that fades out
  if ($d -eq 0) { Stop-Video } else {
    $vt = New-Object Windows.Threading.DispatcherTimer; $vt.Interval = [TimeSpan]::FromMilliseconds($d)
    $vt.Add_Tick({ $this.Stop(); if ($script:unlocking) { Stop-Video } }); $vt.Start()   # locked again meanwhile: leave the new lock's video alone
  }
  $fadeTarget = $null
  try {   # an animation error must never stop the screen from unlocking
  $spring = New-Object Spring       # gentle settle, ~2% overshoot (notch, shackle)
  $pop = New-Object SpringPop       # livelier, ~9% overshoot (Face ID)
  $soft = New-Object Windows.Media.Animation.SineEase; $soft.EasingMode = 'EaseInOut'
  $out = New-Object SpringSettle   # Apple-style fast start, soft landing
  # Unlocked at once (like iPhone): the scene fades in 300 ms so you can use the desktop,
  # while the notch finishes its Face ID animation on top. Timeline (ms):
  #   0-380 notch springs open, Face ID green   120-450 shackle pops open (together with Face ID, like iPhone)
  #   380 Face ID crossfades into the spinning rings -> 700 circle draws -> 840 tick draws
  #   1100-1550 notch springs shut + fades (WacOS notch takes over)
  $SX = [Windows.Media.ScaleTransform]::ScaleXProperty; $SY = [Windows.Media.ScaleTransform]::ScaleYProperty
  $OP = [Windows.UIElement]::OpacityProperty; $DASH = [Windows.Shapes.Shape]::StrokeDashOffsetProperty
  # Morph to black, then the desktop: WacOS's desktop shows as black until it redraws a moment after the
  # lock stops covering it (not fixable from here), so the black is made part of the transition. The
  # wallpaper blurs and dims into the black Shade; the shrink then lets the home screen appear out of it.
  $bgBlur = New-Object Windows.Media.Effects.BlurEffect; $bgBlur.Radius = 0; (& $f BgHost).Effect = $bgBlur
  $bgBlur.BeginAnimation([Windows.Media.Effects.BlurEffect]::RadiusProperty, (New-Anim 0 40 450 $d $soft))
  # WacOS hides its Dock and stops drawing its desktop (black) while a window sits exactly at the top-left
  # corner full screen. Measured: moving it 1 px right brings them back in ~15 ms (1 px shorter does not).
  # The content shifts back 1 px so nothing moves on screen; the 1 px column on the far right is cut off.
  $px = 1 / [Windows.PresentationSource]::FromVisual($win).CompositionTarget.TransformToDevice.M11
  $win.Left = $px; $win.Content.RenderTransform = New-Object Windows.Media.TranslateTransform (-$px), 0
  # wallpaper dims in place (no zoom: any zoom read as a slide); clock and box go a little quicker
  $desk = & $f Desk; $script:deskMotion = [bool]$desk.Source
  if ($script:deskMotion) {
    # one continuous motion (Face ID and password alike): the lock lifts a little and fades while the desktop
    # behind it resolves from 0.96 + blur to 1.0 sharp, all on one ease-out curve (spring-like landing, no
    # overshoot, no linear segment). The shrink timer then cross-fades the shot into the live desktop.
    $YP = [Windows.Media.TranslateTransform]::YProperty
    $ease = New-Object SpringSettle   # critically damped: starts from rest (an exponential ease-out popped on frame 1)
    $T = 700
    $dm = $d + 120   # start just after the one-off unlock work (video freeze, card fade): it stalled the first frames
    $desk.BeginAnimation($OP, $null); $desk.Opacity = 1; $desk.Visibility = 'Visible'; $desk.Effect = $null
    (& $f BgHost).Effect = $null   # no per-frame blur on this path (a full-screen blur in a layered window dropped frames)
    foreach ($p in $SX, $SY) { (& $f DeskScale).BeginAnimation($p, (New-Anim 0.96 1 $T $dm $ease)) }
    # blur resolves: the pre-blurred copy (same scale) fades out over the sharp shot, opacity only
    $dbl = & $f DeskBlur; $dbl.RenderTransform = (& $f DeskScale); $dbl.Visibility = 'Visible'
    $dbl.BeginAnimation($OP, (New-Anim 1 0 ($T * 0.85) $dm $ease))
    # the lock (wallpaper, clock, password box) flattened into one picture before anything moves: one full-screen
    # layer lifts and fades instead of three (five translucent full-screen layers dropped a frame at the peak)
    $flat = $false
    try {
      $s = [Windows.PresentationSource]::FromVisual($win).CompositionTarget.TransformToDevice.M11
      $rt = New-Object Windows.Media.Imaging.RenderTargetBitmap ([int]($W * $s)), ([int]($H * $s)), (96 * $s), (96 * $s), ([Windows.Media.PixelFormats]::Pbgra32)
      foreach ($n in 'BgHost', 'Top', 'Bottom') { $e = & $f $n; if ($e.Visibility -eq 'Visible' -and $e.Opacity -gt 0) { $rt.Render($e) } }
      $rt.Freeze(); $script:lockSnapImg.Source = $rt; $script:lockSnapImg.BeginAnimation($OP, $null); $script:lockSnapImg.Opacity = 1; $script:lockSnapImg.Visibility = 'Visible'
      foreach ($n in 'BgHost', 'Top', 'Bottom') { (& $f $n).Visibility = 'Hidden' }
      $tt = New-Object Windows.Media.TranslateTransform; $script:lockSnapImg.RenderTransform = $tt
      $tt.BeginAnimation($YP, (New-Anim 0 (-$H * 0.04) $T $dm $ease))
      $script:lockSnapImg.BeginAnimation($OP, (New-Anim 1 0 ($T * 0.7) $dm $ease)); $flat = $true
    } catch { Write-Log "unlock flatten failed: $_" }
    $layers = if ($flat) { @('OpenHint') } else { @('Bottom', 'BgHost', 'OpenHint') }
    if (-not $flat) { (& $f TopMove).BeginAnimation($YP, (New-Anim 0 (-$H * 0.04) $T $dm $ease)); (& $f Top).BeginAnimation($OP, (New-Anim 1 0 ($T * 0.7) $dm $ease)) }
    foreach ($n in $layers) { $tt = New-Object Windows.Media.TranslateTransform; (& $f $n).RenderTransform = $tt
      $tt.BeginAnimation($YP, (New-Anim 0 (-$H * 0.04) $T $dm $ease)); (& $f $n).BeginAnimation($OP, (New-Anim 1 0 ($T * 0.7) $dm $ease)) }
    # the shot to the live desktop: 220 ms cross-fade once the motion has landed (a hard swap popped:
    # the shot is from when it locked). Shade goes first so the window is see-through under the shot.
    $script:deskFade = New-Object Windows.Threading.DispatcherTimer; $script:deskFade.Interval = [TimeSpan]::FromMilliseconds($dm + $T)
    $script:deskFade.Add_Tick({ $this.Stop(); (& $f Shade).Visibility = 'Collapsed'
      $k = New-Object Windows.Media.Animation.SineEase; $k.EasingMode = 'EaseInOut'
      (& $f Desk).BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Anim 1 0 220 0 $k)) })
    $script:deskFade.Start()
  } else {
  (& $f BgHost).BeginAnimation($OP, (New-Anim 1 0 450 $d $soft))
  (& $f Shade).BeginAnimation($OP, (New-Anim 1 0 450 $d $soft))   # with the wallpaper: dissolve straight to the desktop (the black backing alone stayed up ~1 s)
  foreach ($n in 'Top', 'Bottom') { (& $f $n).BeginAnimation($OP, (New-Anim 1 0 300 $d $out)) }
  # the clock lifts away as it fades
  (& $f TopMove).BeginAnimation([Windows.Media.TranslateTransform]::YProperty, (New-Anim 0 (-$H * 0.025) 300 $d $out))
  }
  if (-not $env:FAKELOCK_LOCKDEMO) { [WinWindow]::ForceFocus($script:prevFg) }   # hand the keyboard back to the app you were using (demo: stay on the home screen, refocusing restored a minimised window)
  # once the scene has faded, drop everything but the notch. The window keeps its size: resizing it to just the
  # notch (as before) drew one empty frame, and the desktop notch blinked through mid-animation (two islands).
  # The see-through window is click-through anyway and hides once the pill has landed on the desktop notch.
  $script:shrinkTimer = New-Object Windows.Threading.DispatcherTimer
  # desk motion: wait for the motion (700) and the cross-fade (220) to finish, so the clean-up happens unseen
  $script:shrinkTimer.Interval = [TimeSpan]::FromMilliseconds($(if ($script:deskMotion) { $d + 120 + 700 + 260 } else { 460 + $d }))
  $script:shrinkTimer.Add_Tick({
    $script:shrinkTimer.Stop()
    foreach ($n in 'Shade', 'BgHost', 'Top', 'Bottom') { (& $f $n).Visibility = 'Collapsed' }
    foreach ($n in 'BgHost', 'Bottom', 'OpenHint') { (& $f $n).RenderTransform = $null }   # undo the swipe for the next lock
    $dk = & $f Desk; $dk.Visibility = 'Collapsed'; $dk.Effect = $null; $dk.BeginAnimation([Windows.UIElement]::OpacityProperty, $null); $dk.Opacity = 1; Hide-OpenHint
    $dkb = & $f DeskBlur; $dkb.Visibility = 'Collapsed'; $dkb.BeginAnimation([Windows.UIElement]::OpacityProperty, $null); $dkb.Opacity = 1
    $script:lockSnapImg.Visibility = 'Collapsed'; $script:lockSnapImg.Source = $null
    foreach ($n in 'Top', 'OpenHint') { (& $f $n).BeginAnimation([Windows.UIElement]::OpacityProperty, $null) }; (& $f TopMove).BeginAnimation([Windows.Media.TranslateTransform]::YProperty, $null)
    (& $f Shade).Fill = [Windows.Media.Brushes]::Black; $script:swiping = $false
    (& $f BgHost).Effect = $null   # drop the blur so the next lock starts sharp (and no blur cost while hidden)
  })
  $script:shrinkTimer.Start()
  if ($Face) {
    # card already shows the green tick (Show-CardSuccess); hold it only until it has drawn (~0.6 s), then spring shut
    # into the notch with the lock already open, like the iPhone after Face ID
    # the small notch with the open lock stays long enough to see before it hands over to the desktop notch
    # (~0.6 s; shorter while recording, so the recording pill can come back without popping over it)
    $hold = if ($script:rec) { 1250 } else { 1750 }
    $wk = @(@(0,$isl.ActualWidth), @(600,$isl.ActualWidth), @(1160,$lockW,$spring))
    # not recording: narrow to the desktop notch's own width before the window goes, so it reads as one island
    # (settle ease, no undershoot: the notch underneath must not peek out at the sides)
    if (-not $script:rec) { $wk += @(@($hold,$lockW), @(($hold + 450),$islW,$out)) }
    $isl.BeginAnimation([Windows.FrameworkElement]::WidthProperty,  (New-Keys $wk))
    $isl.BeginAnimation([Windows.FrameworkElement]::HeightProperty, (New-Keys @(@(0,$isl.ActualHeight), @(600,$isl.ActualHeight), @(1100,$islH,$spring))))
    $co = (& $f Card).Opacity   # 0 when the tick already went away while waiting for space: don't bring it back
    (& $f Card).BeginAnimation($OP, (New-Keys @(@(0,$co), @(600,$co), @(750,0,$out))))
    # after the green tick has drawn, the lock on the left springs open (same motion as the password unlock)
    if (-not $script:shackleOpen) {   # already open when Face ID matched before the key press
      (& $f Shackle).BeginAnimation([Windows.Media.TranslateTransform]::YProperty, (New-Keys @(@(0,0), @(520,0), @(620,-3,$out), @(880,-1.6,$spring))))
      (& $f Shackle).BeginAnimation([Windows.Media.TranslateTransform]::XProperty, (New-Keys @(@(0,0), @(570,0), @(870,4.6,$pop))))
    }
    foreach ($p in $SX, $SY) { (& $f LockScale).BeginAnimation($p, (New-Keys @(@(0,1), @(510,0.88,$out), @(850,1,$pop)))) }
    if ($script:rec) { (& $f IslandLock).BeginAnimation($OP, $null); (& $f IslandLock).Opacity = 1 }
    else { (& $f IslandLock).BeginAnimation($OP, (New-Keys @(@(0,1), @($hold,1), @(($hold + 150),0,$out)))) }   # lock goes as the pill narrows
    # window goes once the pill has landed on the desktop notch (same size and place, so no visible swap)
    $fade = New-Keys @(@(0,1), @(($hold + 460),1), @(($hold + 480),0))
  } else {
  if ($script:cardOpen) { $script:cardOpen = $false; Stop-Loops; (& $f Card).BeginAnimation($OP, (New-Anim (& $f Card).Opacity 0 150 0 $out)) }
  # Dynamic-Island feel: fast start, visible overshoot, then settle (bouncier spring); height leads
  # width slightly, and the close at the end is a spring too instead of a plain fade
  # (starts from the current size, in case you typed the password while the Face ID card was open)
  $isl.BeginAnimation([Windows.FrameworkElement]::WidthProperty,  (New-Keys @(@(0,$isl.ActualWidth), @(480,$islW2,$pop), @(1100,$islW2), @(1550,$islW,$out))))   # lands on the desktop notch's width: one island, no swap
  $isl.BeginAnimation([Windows.FrameworkElement]::HeightProperty, (New-Keys @(@(0,$isl.ActualHeight), @(400,$islH2,$pop), @(1100,$islH2), @(1500,$islH,$spring))))
  # Face ID
  (& $f IslandOk).BeginAnimation($OP, (New-Keys @(@(0,0), @(120,1,$out), @(380,1), @(470,0,$soft))))
  foreach ($p in $SX, $SY) { (& $f OkScale).BeginAnimation($p, (New-Keys @(@(0,0.85), @(300,1,$pop), @(470,1.12,$soft)))) }
  # gyro rings: overlap the Face ID fade so there is never an empty gap
  (& $f IslandSpin).BeginAnimation($OP, (New-Keys @(@(0,0), @(380,0), @(460,1,$soft), @(700,1), @(760,0))))
  $spin = New-Anim 0 360 700; $spin.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever
  (& $f SpinRot).BeginAnimation([Windows.Media.RotateTransform]::AngleProperty, $spin)
  $i = 0
  foreach ($g in 'G1', 'G2', 'G3') {
    $sq = New-Anim 1 0.12 (280 + 70 * $i) 0 $soft; $sq.AutoReverse = $true
    $sq.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever
    (& $f $g).BeginAnimation($SX, $sq); $i++
  }
  foreach ($p in $SX, $SY) { (& $f GyroScale).BeginAnimation($p, (New-Keys @(@(0,0.75), @(380,0.75), @(520,1,$spring), @(640,1), @(740,0.1,$soft)))) }
  # done: circle + tick draw on
  (& $f IslandDone).BeginAnimation($OP, (New-Keys @(@(0,0), @(700,0), @(740,1), @(1100,1), @(1250,0,$soft))))
  (& $f DoneCircle).BeginAnimation($DASH, (New-Keys @(@(0,32), @(710,32), @(890,0,$out))))
  (& $f DoneCheck).BeginAnimation($DASH, (New-Keys @(@(0,8), @(840,8), @(1010,0,$out))))
  # lock: tiny press-in, then the shackle springs up and swings open while the lock bounces back
  # iPhone "lock.open": shackle pops up out of the body, then slides right so its left leg hangs free
  if (-not $script:shackleOpen) {
    (& $f Shackle).BeginAnimation([Windows.Media.TranslateTransform]::YProperty, (New-Keys @(@(0,0), @(120,0), @(220,-3,$out), @(480,-1.6,$spring))))
    (& $f Shackle).BeginAnimation([Windows.Media.TranslateTransform]::XProperty, (New-Keys @(@(0,0), @(170,0), @(470,4.6,$pop))))
  }
  foreach ($p in $SX, $SY) { (& $f LockScale).BeginAnimation($p, (New-Keys @(@(0,1), @(110,0.88,$out), @(450,1,$pop)))) }
  (& $f IslandLock).BeginAnimation($OP, (New-Keys @(@(0,1), @(1100,1), @(1250,0,$soft))))
  $fade = New-Keys @(@(0,1), @(1560,1), @(1580,0))   # window goes once the pill has landed on the desktop notch (same size: no visible swap)
  }
  if ($script:rec) {
    # recording: no ball on the lock notch any more, so no split / join dance. Once the notch is back to its small
    # size with the open lock ($sp), the lock fades and the notch itself stretches into the recording pill ($m),
    # then the real recording pill takes over at the same size and place and the lock window goes
    $sp = if ($Face) { 1160 } else { 1550 }
    $m = $sp + 120; $mt = 600
    if ((& $f BallRoot).Visibility -eq 'Visible') { Hide-Ball }
    $script:joinT = New-Object Windows.Threading.DispatcherTimer; $script:joinT.Interval = [TimeSpan]::FromMilliseconds($m)
    $script:joinT.Add_Tick({ $script:joinT.Stop(); if (-not $script:unlocking) { return }
      $sp2 = New-Object Spring; $o = New-Object SpringSettle
      (& $f IslandLock).BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Anim (& $f IslandLock).Opacity 0 140 0 $o))
      $isl.BeginAnimation([Windows.FrameworkElement]::WidthProperty, (New-Keys @(@(0,$isl.ActualWidth), @(560,$recW,$sp2))))
      $isl.BeginAnimation([Windows.FrameworkElement]::HeightProperty, (New-Keys @(@(0,$isl.ActualHeight), @(560,$islH,$sp2)))) }); $script:joinT.Start()
    $script:recBackTimer = New-Object Windows.Threading.DispatcherTimer; $script:recBackTimer.Interval = [TimeSpan]::FromMilliseconds($m + $mt + 20)
    $script:recBackTimer.Add_Tick({ $script:recBackTimer.Stop(); if ($script:rec -and $script:unlocking) { Show-RecBack } }); $script:recBackTimer.Start()
    $fade = New-Keys @(@(0,1), @(($m + $mt + 60),1), @(($m + $mt + 90),0))   # lock window goes once the pill is on top
    $fadeTarget = $goo   # an element nothing else animates, so the completion (hide the window) always fires
  } elseif ((& $f BallRoot).Visibility -eq 'Visible') { Retract-Ball }
  } catch { Write-Log "animation error: $_"; $fade = New-Anim 1 0 250 }
  # unlocked: give memory back to Windows, and stop running ahead of other apps
  $fade.Add_Completed({
    # Win+L during the long recording hand-off (~4 s) put the lock back up: this late fade must not hide it
    if (-not $script:unlocking) { return }
    Stop-Video   # no-op normally; catches a video that opened during the unlock
    $ro = New-Object Windows.Threading.DispatcherTimer; $ro.Interval = [TimeSpan]::FromMilliseconds(150)
    $ro.Add_Tick({ $this.Stop(); if (-not $win.IsVisible) { Refresh-Ongoing; Resume-AgentDone } }); $ro.Start()   # music / AI ball back beside the recording pill
    try { (Get-Process -Id $PID).PriorityClass = 'Normal' } catch { Write-Log "priority: $_" }
    $win.Hide()
    [GC]::Collect(); [GC]::WaitForPendingFinalizers()
    [WinWindow]::Trim()
  })
  if (-not $fadeTarget) { $fadeTarget = $isl }
  $fadeTarget.BeginAnimation($OP, $fade)
}

# ----- recording ball (second island) -----
$goo = & $f Goo; $script:gooOn = $false
function Update-Goo {
  $b = & $f Ball
  if (-not $win.IsVisible -or (& $f BallRoot).Visibility -ne 'Visible' -or (& $f BallRoot).Opacity -lt 0.5 -or $b.ActualWidth -gt ($ballD + 1) -or $isl.Opacity -lt 0.5) {
    if ($script:gooOn) { $goo.Data = $null; $script:gooOn = $false }; return }
  $xe = $W / 2 + (& $f IslPair).X + $isl.ActualWidth / 2                 # notch right edge
  $r = $ballD / 2 * (& $f BallScale).ScaleX
  $cx = $W / 2 + (& $f BallSlot).X + (& $f BallPair).X + (& $f BallMove).X
  $cy = $ballTop + $ballD / 2
  $gap = $cx - $r - $xe; $maxG = $ballGap * 0.98
  $k = 1 - [math]::Max([double]0, $gap) / $maxG
  $waist = $r * 1.0 * [math]::Pow([math]::Max([double]0, $k), 0.55)
  if ($gap -gt $maxG -or $waist -lt $r * 0.14 -or $cx -lt $xe) { if ($script:gooOn) { $goo.Data = $null; $script:gooOn = $false }; return }
  $a = [math]::Min($islH * 0.48, $r * 1.05); $ax = $xe - $r * 0.7; $mx = ($xe + $cx - $r) / 2
  $g = New-Object Windows.Media.StreamGeometry; $c = $g.Open()
  $c.BeginFigure((New-Object Windows.Point $ax, ($cy - $a)), $true, $true)
  $c.QuadraticBezierTo((New-Object Windows.Point $mx, ($cy - $waist)), (New-Object Windows.Point $cx, ($cy - $r * 0.85)), $true, $true)
  $c.LineTo((New-Object Windows.Point $cx, ($cy + $r * 0.85)), $true, $true)
  $c.QuadraticBezierTo((New-Object Windows.Point $mx, ($cy + $waist)), (New-Object Windows.Point $ax, ($cy + $a)), $true, $true)
  $c.Close(); $g.Freeze(); $goo.Data = $g; $script:gooOn = $true
}
# Per-frame work: one Rendering handler, attached only while some job has work. Any attached handler makes WPF
# redraw at full refresh rate and each PowerShell call costs, so idle the app must have none (that was the lag).
# Add-Frame { work } { has work? }; a 50 ms waker (and Start-Frames from the code that starts motion) re-attaches.
$script:frames = New-Object Collections.ArrayList; $script:framesOn = $false
$frameH = [EventHandler]{
  $busy = $false
  foreach ($j in $script:frames) { if (& $j.Need) { $busy = $true; & $j.Run } }
  if (-not $busy) { [Windows.Media.CompositionTarget]::remove_Rendering($frameH); $script:framesOn = $false } }
function Start-Frames { if (-not $script:framesOn) { $script:framesOn = $true; [Windows.Media.CompositionTarget]::add_Rendering($frameH) } }
function Add-Frame([scriptblock]$Run, [scriptblock]$Need) { [void]$script:frames.Add(@{ Run = $Run; Need = $Need }); Start-Frames }
$frameWake = New-Object Windows.Threading.DispatcherTimer; $frameWake.Interval = [TimeSpan]::FromMilliseconds(50)
$frameWake.Add_Tick({ if (-not $script:framesOn) { foreach ($j in $script:frames) { if (& $j.Need) { Start-Frames; break } } } }); $frameWake.Start()
Add-Frame { Update-Goo } { $script:gooOn -or (& $f BallRoot).Visibility -eq 'Visible' }
function Reset-Ball {
  $XP = [Windows.Media.TranslateTransform]::XProperty; $YP = [Windows.Media.TranslateTransform]::YProperty
  $OP = [Windows.UIElement]::OpacityProperty
  foreach ($a in @(@('BallMove', $XP), @('BallDotMove', $XP), @('BallSlot', $YP))) { (& $f $a[0]).BeginAnimation($a[1], $null) }
  foreach ($p in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) { (& $f BallScale).BeginAnimation($p, $null) }
  $b = & $f Ball
  $b.BeginAnimation([Windows.FrameworkElement]::WidthProperty, $null); $b.BeginAnimation([Windows.FrameworkElement]::HeightProperty, $null)
  $b.Width = $ballD; $b.Height = $ballD
  (& $f Bridge).BeginAnimation([Windows.FrameworkElement]::HeightProperty, $null)
  (& $f BallDot).BeginAnimation($OP, $null); (& $f BallDot).Opacity = 0
  (& $f BallRoot).BeginAnimation($OP, $null); (& $f BallRoot).Opacity = 1
  (& $f BallMove).X = $ballIn
  foreach ($n in 'IslPair', 'BallPair') { (& $f $n).BeginAnimation([Windows.Media.TranslateTransform]::XProperty, $null); (& $f $n).X = 0 }
}
function Hide-Ball { Reset-Ball; (& $f BallRoot).Visibility = 'Collapsed'; $script:slotLock = $false }
# notch + ball sit centred as a pair (iPhone): both slide left by half of gap + ball while the ball is out
$pairX = -($ballGap + $ballD) / 2
function Set-Pair($keys) {
  foreach ($n in 'IslPair', 'BallPair') { (& $f $n).BeginAnimation([Windows.Media.TranslateTransform]::XProperty, (New-Keys $keys)) }
}
# iPhone split (from the reference): the notch stretches into one long pill over where the ball will be, then
# its right edge springs back while the ball stays put; the liquid neck between them thins and snaps
$combW = $islW + $ballGap + $ballD
function Split-Ball([int]$delay = 0) {
  Reset-Ball; $br = & $f BallRoot; $br.Visibility = 'Visible'
  $sp = New-Object Spring; $out = New-Object SpringSettle
  $XP = [Windows.Media.TranslateTransform]::XProperty; $OP = [Windows.UIElement]::OpacityProperty
  $script:slotLock = $true; (& $f BallSlot).X = 0
  (& $f BallMove).BeginAnimation($XP, $null); (& $f BallMove).X = $ballOut
  (& $f BallPair).BeginAnimation($XP, $null); (& $f BallPair).X = $pairX
  $br.BeginAnimation($OP, (New-Keys @(@(0,0), @(($delay + 179),0), @(($delay + 180),1))))   # appears under the stretched end
  $isl.BeginAnimation([Windows.FrameworkElement]::WidthProperty, (New-Keys @(@(0,$islW), @($delay,$islW), @(($delay + 180),$combW,$out), @(($delay + 720),$islW,$sp))))
  (& $f IslPair).BeginAnimation($XP, (New-Keys @(@(0,0), @(($delay + 180),0), @(($delay + 720),$pairX,$sp))))
  (& $f BallDot).BeginAnimation($OP, (New-Keys @(@(0,0), @(($delay + 460),0), @(($delay + 680),1,$out))))
}
# join (the reverse): the notch's edge stretches out over the ball, they are one pill, then it eases to $toW
function Join-Ball([int]$delay = 0, [double]$toW = $islW) {
  $sp = New-Object Spring; $flow = New-Object Windows.Media.Animation.SineEase; $flow.EasingMode = 'EaseInOut'
  $out = New-Object SpringSettle
  $XP = [Windows.Media.TranslateTransform]::XProperty; $OP = [Windows.UIElement]::OpacityProperty
  $script:slotLock = $true; $px = (& $f IslPair).X
  $isl.BeginAnimation([Windows.FrameworkElement]::WidthProperty, (New-Keys @(@(0,$islW), @($delay,$islW), @(($delay + 380),$combW,$flow), @(($delay + 920),$toW,$sp))))
  (& $f IslPair).BeginAnimation($XP, (New-Keys @(@(0,$px), @($delay,$px), @(($delay + 380),0,$flow))))
  (& $f BallDot).BeginAnimation($OP, (New-Keys @(@(0,(& $f BallDot).Opacity), @($delay,(& $f BallDot).Opacity), @(($delay + 160),0,$out))))
  (& $f BallRoot).BeginAnimation($OP, (New-Keys @(@(0,1), @(($delay + 379),1), @(($delay + 380),0))))
}
function Retract-Ball {
  if ((& $f BallRoot).Visibility -ne 'Visible') { return }
  if (-not $script:cardOpen -and -not $script:unlocking) { Join-Ball 0 $islW; return }
  $in = New-Object Windows.Media.Animation.CubicEase; $in.EasingMode = 'EaseIn'
  (& $f BallMove).BeginAnimation([Windows.Media.TranslateTransform]::XProperty, (New-Keys @(@(0,(& $f BallMove).X), @(300,$ballIn,$in))))
  (& $f BallDot).BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Anim (& $f BallDot).Opacity 0 120))
  Set-Pair @(@(0,(& $f IslPair).X), @(300,0,$in))
}
# Win+L while recording: the recording notch shrinks to the notch (dot and timer fade), then the lock notch
# expands with its lock icon bouncing in, and at the same moment the recording pops out as the red ball
function Move-RecordingToLock {
  $script:recShrink = $true
  [WinWindow]::Raise((New-Object Windows.Interop.WindowInteropHelper $recWin).Handle)   # pill stays on top while it shrinks
  $inout = New-Object Windows.Media.Animation.CubicEase; $inout.EasingMode = 'EaseInOut'
  $out = New-Object SpringSettle
  $recPill.BeginAnimation([Windows.FrameworkElement]::WidthProperty, (New-Keys @(@(0,$recPill.ActualWidth), @(260,$islW,$inout))))
  (& $rf RecGrid).BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Anim 1 0 140 0 $out))
  $h = New-Object Windows.Threading.DispatcherTimer; $h.Interval = [TimeSpan]::FromMilliseconds(265)
  $h.Add_Tick({ $this.Stop(); $recWin.Hide(); $script:recShrink = $false; (& $rf RecGrid).BeginAnimation([Windows.UIElement]::OpacityProperty, $null) })
  $h.Start()
  $t = New-Object Windows.Threading.DispatcherTimer; $t.Interval = [TimeSpan]::FromMilliseconds(190)
  $t.Add_Tick({
    $this.Stop()
    $pop = New-Object SpringPop; $spring = New-Object Spring
    $o = New-Object SpringSettle
    (& $f IslandLock).BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Keys @(@(0,0), @(90,0), @(220,1,$o))))
    foreach ($p in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) {
      (& $f LockScale).BeginAnimation($p, (New-Keys @(@(0,0.4), @(90,0.4), @(520,1,$pop)))) }
    $canFace = $faceOk -and -not $env:FAKELOCK_NOTCHTEST -and -not $env:FAKELOCK_LOCKDEMO -and -not $env:FAKELOCK_SPRINGTEST -and [FaceCam]::Enrolled -and (On 'faceId')
    if ($canFace) { Start-Face }   # the Face ID notch opening is the expand
    else {
      $isl.BeginAnimation([Windows.FrameworkElement]::WidthProperty, (New-Keys @(@(0,$islW), @(170,($islWA * 1.1),$o), @(620,$islW,$spring))))
      $isl.BeginAnimation([Windows.FrameworkElement]::HeightProperty, (New-Keys @(@(0,$islH), @(170,($islH * 1.12),$o), @(600,$islH,$spring))))
    }
    # no red ball on the lock notch: the recording shows as a card above the password box instead
  })
  $t.Start()
}
# end of a recording unlock: the ball has just stretched into the recording notch, so the real pill takes
# over at exactly that size and place; only the timer fades in
function Show-RecBack {
  $script:recBack = $true
  $OP = [Windows.UIElement]::OpacityProperty
  $out = New-Object SpringSettle
  $soft = New-Object Windows.Media.Animation.SineEase; $soft.EasingMode = 'EaseInOut'
  $recPill.BeginAnimation($OP, $null); $recPill.Opacity = 1
  (& $rf RecGrid).BeginAnimation($OP, $null); (& $rf RecGrid).Opacity = 1
  $recPill.BeginAnimation([Windows.FrameworkElement]::HeightProperty, $null); $recPill.Height = $islH
  $recPill.BeginAnimation([Windows.FrameworkElement]::WidthProperty, $null); $recPill.Width = $recW
  (& $rf RecTime).BeginAnimation($OP, (New-Keys @(@(0,0), @(60,0), @(260,1,$out))))
  $pulse = New-Keys @(@(0,0), @(180,1,$out), @(880,0.35,$soft), @(1580,1,$soft)); $pulse.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever
  (& $rf RecDot).BeginAnimation($OP, $pulse)
  $recWin.Show(); [WinWindow]::Raise((New-Object Windows.Interop.WindowInteropHelper $recWin).Handle)
}
# screenshot of the desktop before the lock covers it, for the swipe unlock's zoom-in
# the unlock's flattened lock picture (see Unlock): sits right above Bottom, below the notch island
$script:lockSnapImg = New-Object Windows.Controls.Image; $script:lockSnapImg.Stretch = 'Fill'; $script:lockSnapImg.Visibility = 'Collapsed'; $script:lockSnapImg.IsHitTestVisible = $false
$lsRoot = (& $f Bottom).Parent; $lsRoot.Children.Insert($lsRoot.Children.IndexOf((& $f Bottom)) + 1, $script:lockSnapImg)
function Save-DeskShot {
  try {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object Drawing.Bitmap $b.Width, $b.Height
    $g = [Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
    # our notch pills (recording / activity) are in the shot: Show-Lock keeps the activity pill up until the lock has
    # drawn (hiding it first left ~200 ms with no notch at all). Cover that spot with the strip beside it, or the
    # unlock fades the shot in with a second island beside the lock's.
    if ($recWin.IsVisible -or $actWin.IsVisible) {
      $k = $b.Width / $W
      $pw = [int]([math]::Max($(if ($recWin.IsVisible) { $recW * 1.6 } else { 0 }), [math]::Max($islW, $actPill.ActualWidth) * 1.3) * $k)
      $ph = [int]([math]::Max($islH * 1.4, $actPill.ActualHeight * 1.3) * $k); $px = [int](($b.Width - $pw) / 2)
      $strip = $bmp.Clone((New-Object Drawing.Rectangle ($px - $pw), 0, $pw, $ph), $bmp.PixelFormat)
      $g.DrawImage($strip, $px, 0, $pw, $ph); $strip.Dispose()
    }
    $g.Dispose()
    # blurred copy: averaged down to 1/12 size, WPF stretches it back up smoothly
    $sm = New-Object Drawing.Bitmap ([int]($b.Width / 12)), ([int]($b.Height / 12)); $gs = [Drawing.Graphics]::FromImage($sm)
    $gs.InterpolationMode = 'HighQualityBicubic'; $gs.DrawImage($bmp, 0, 0, $sm.Width, $sm.Height); $gs.Dispose()
    $toBi = { param($bm) $ms = New-Object IO.MemoryStream; $bm.Save($ms, [Drawing.Imaging.ImageFormat]::Bmp); $bm.Dispose(); $ms.Position = 0
      $x = New-Object Windows.Media.Imaging.BitmapImage; $x.BeginInit(); $x.CacheOption = 'OnLoad'; $x.StreamSource = $ms; $x.EndInit(); $x.Freeze(); $x }
    (& $f Desk).Source = & $toBi $bmp
    (& $f DeskBlur).Source = & $toBi $sm
    # pre-warm: drawn (invisibly) from now on, so the GPU upload of both shots happens here, not in the unlock's first frames
    foreach ($n in 'Desk', 'DeskBlur') { $e = & $f $n; $e.BeginAnimation([Windows.UIElement]::OpacityProperty, $null); $e.Opacity = 0.004; $e.Visibility = 'Visible' }
  } catch { (& $f Desk).Source = $null; Write-Log "desktop shot failed: $_" }
}
# Show-Lock [-Instant]: puts the lock back up. Clears leftover unlock animations, reloads the wallpaper
# if it changed, then fades in macOS-style (or shows at once with -Instant, used by self-tests).
function Show-Lock([switch]$Instant) {
  $script:unlocking = $false
  $pw.Password = ''
  # drop the unlock animations so the island is back to closed lock, no tick
  $isl.BeginAnimation([Windows.FrameworkElement]::WidthProperty, $null)
  $isl.BeginAnimation([Windows.FrameworkElement]::HeightProperty, $null)
  (& $f IslandOk).BeginAnimation([Windows.UIElement]::OpacityProperty, $null)
  (& $f OkScale).BeginAnimation([Windows.Media.ScaleTransform]::ScaleXProperty, $null)
  (& $f OkScale).BeginAnimation([Windows.Media.ScaleTransform]::ScaleYProperty, $null)
  (& $f Shackle).BeginAnimation([Windows.Media.TranslateTransform]::YProperty, $null)
  (& $f Shackle).BeginAnimation([Windows.Media.TranslateTransform]::XProperty, $null); $script:shackleOpen = $false
  foreach ($p in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) { (& $f LockScale).BeginAnimation($p, $null) }
  (& $f IslandSpin).BeginAnimation([Windows.UIElement]::OpacityProperty, $null)
  (& $f SpinRot).BeginAnimation([Windows.Media.RotateTransform]::AngleProperty, $null)
  (& $f IslandLock).BeginAnimation([Windows.UIElement]::OpacityProperty, $null)
  foreach ($g in 'G1', 'G2', 'G3') { (& $f $g).BeginAnimation([Windows.Media.ScaleTransform]::ScaleXProperty, $null) }
  foreach ($p in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) { (& $f GyroScale).BeginAnimation($p, $null) }
  (& $f IslandDone).BeginAnimation([Windows.UIElement]::OpacityProperty, $null)
  foreach ($n in 'DoneCircle', 'DoneCheck') { (& $f $n).BeginAnimation([Windows.Shapes.Shape]::StrokeDashOffsetProperty, $null) }
  Reset-Card
  foreach ($n in 'Shade', 'BgHost', 'Top', 'Bottom', 'Island') { (& $f $n).BeginAnimation([Windows.UIElement]::OpacityProperty, $null); (& $f $n).Opacity = 1 }
  foreach ($n in 'Shade', 'BgHost', 'Top', 'Bottom') { (& $f $n).Visibility = 'Visible' }
  # a clean scan from last time: clock and password back, Face ID gone
  $script:clean = $false; (& $f BigFace).BeginAnimation([Windows.UIElement]::OpacityProperty, $null); (& $f BigFace).Opacity = 0; (& $f Bottom).IsHitTestVisible = $true; (& $f Box).IsHitTestVisible = $true
  foreach ($n in 'DateText', 'TimeText', 'AvatarBox', 'NameText', 'Box', 'FaceHint') { (& $f $n).BeginAnimation([Windows.UIElement]::OpacityProperty, $null); (& $f $n).Opacity = 1 }
  (& $f DeskBlur).Visibility = 'Collapsed'
  $script:lockSnapImg.BeginAnimation([Windows.UIElement]::OpacityProperty, $null); $script:lockSnapImg.Visibility = 'Collapsed'; $script:lockSnapImg.Source = $null
  (& $f Desk).Visibility = 'Collapsed'   # the swipe unlock's desktop shot: left up, it showed through the next lock (live wallpaper hides BgHost)
  Hide-OpenHint
  # no password set: no box, Space opens (the hint says so); checked each lock, so Settings changes apply at once
  $script:noPw = -not (Test-Path $pwFile)
  (& $f Box).Visibility = $(if ($script:noPw) { 'Hidden' } else { 'Visible' }); if ($script:noPw) { if ($vGlass) { $vGlass.Visibility = 'Hidden' }; Show-OpenHint }
  $script:recBack = $false; if ($script:recBackTimer) { $script:recBackTimer.Stop() }
  foreach ($t in $script:splitT, $script:joinT, $script:deskFade) { if ($t) { $t.Stop() } }
  $isl.BeginAnimation([Windows.UIElement]::OpacityProperty, $null)
  # the lock notch carries the recording ball itself: the normal notch's side ball (music / AI) steps away
  if ($script:nOn) { $script:nOn = $false; $script:nPersist = $null; $nHold.Stop(); (& $af NBall).Visibility = 'Collapsed'; if ($script:nGooOn) { $nGoo.Data = $null; $script:nGooOn = $false } }
  # always back to the bare notch: a stale pill (now playing etc.) under the lock showed as a second island beside it
  # while locked or unlocking; the lock owns the notch, so the pill window stays see-through until the unlock starts
  $lockFromW = if ($actWin.Opacity -gt 0 -and $actPill.ActualWidth -gt 0) { $actPill.ActualWidth } else { $islW }   # the lock island grows out of the pill as it was
  # hidden, not only see-through: a WPF opacity change reaches the screen only on its next render, too late for Save-DeskShot
  # Win+L from the desktop: the pill stays up under the lock until the lock window has drawn (see below), so the notch never blinks out
  Set-MusicActivityHidden $true; if ($win.IsVisible) { $actWin.Hide() }
  # activity kind / lyUi too: left as 'media', the lyrics tick kept resizing the hidden pill and it came back during the unlock
  $script:activity.Kind = ''; $script:lyUi = $null; $script:lyX = $null
  $actTimer.Stop(); $script:activity.Open = $false; $script:activity.Ball = $false; $script:activity.Shown = $false; (& $af ActBall).Visibility = 'Collapsed'; (& $af ActBallL).Visibility = 'Collapsed'; (& $af ActBallL2).Visibility = 'Collapsed'; $script:l2Kind = $null; $script:lb.On = $false; $script:lb.RipT = -1.0; $lGoo.Data = $null; Set-IdleNotch
  Hide-Ball
  if ($script:shrinkTimer) { $script:shrinkTimer.Stop() }
  # back to full screen after the unlock shrank it to the notch: set the bounds explicitly, because
  # "Maximized" kept the shrunken window's left edge and left the lock screen shifted right
  $win.WindowState = 'Normal'
  $win.Left = 0; $win.Top = 0; $win.Width = $W; $win.Height = $H; $win.Content.RenderTransform = $null; (& $f BgHost).Effect = $null
  $win.BeginAnimation([Windows.Window]::OpacityProperty, $null); $win.Opacity = 1
  if (-not $win.IsVisible) {
    $script:shownAt = Get-Date
    $script:prevFg = [WinWindow]::Fg()
    Save-DeskShot
  }
  # re-read the wallpaper each time it locks, so a new desktop wallpaper shows up without restarting.
  # Also when re-locked mid-unlock (window still up) after the video froze its frame into the still (imgStamp
  # cleared) and its player is already closed: the video restarts from frame 0, so show that, not the old frame.
  # (Player only paused: Start-Video resumes on the frozen frame, so keep it.)
  if (-not $win.IsVisible -or (-not $script:imgStamp -and (-not $vid -or -not $vid.Source))) {
    # reload only when the wallpaper file actually changed
    $img = Resolve-WallpaperStill
    if (Test-Path $img) {
      $stamp = "$img|$((Get-Item $img).LastWriteTimeUtc.Ticks)"   # path too: switching files must reload
      if ($stamp -ne $script:imgStamp) {
        try { Set-BgSource (Load-Bitmap $img); $script:imgStamp = $stamp } catch { Write-Log "wallpaper load failed: $_" }
      }
    }
  }
  if ($script:vidLive) { (& $f BgHost).Visibility = 'Hidden' }   # Win+L while the live wallpaper already plays
  $intro = -not $win.IsVisible
  Update-ClockText -Force
  & $tick
  if ($lkTick) { $lkTick.Start() }
  # live wallpaper swaps in under the still once the lock-in has settled (no-op if already playing)
  $vt = New-Object Windows.Threading.DispatcherTimer
  $vt.Interval = [TimeSpan]::FromMilliseconds($(if ($intro -and -not $Instant) { 750 } else { 300 }))
  $vt.Add_Tick({ $this.Stop(); Start-Video }); $vt.Start()
  # hide the scene before the window appears so the first frame is transparent (no flash).
  # At logon (-Instant) the wallpaper is already up (logon cover), so only the clock and box fade in.
  if ($intro) { foreach ($n in 'Shade', 'BgHost', 'Top', 'Bottom') { if (-not $Instant -or $n -in 'Top', 'Bottom') { (& $f $n).Opacity = 0 } } }
  $handoff = $intro -and $script:rec -and $recWin.IsVisible
  if ($handoff) { (& $f IslandLock).Opacity = 0 }   # the notch pops its lock in after the pill has shrunk away
  elseif ($intro -and $lockFromW -ne $lockW) {
    # grow (or shrink) out of the desktop pill (idle notch or now playing) instead of popping up over it
    $isl.BeginAnimation([Windows.FrameworkElement]::WidthProperty, (New-Keys @(@(0,$lockFromW), @(480,$lockW,(New-Object Spring)))))
    (& $f IslandLock).BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Keys @(@(0,0), @(120,0), @(300,1,(New-Object SpringSettle)))))
  }
  if ($intro -and -not $Instant) {
    # WacOS drops its Dock and menu bar the instant a window covers the screen from the top-left corner, so they
    # popped off before the lock had faded in. Sit 1 px right (content shifted back) until the fade has covered them.
    $src = [Windows.PresentationSource]::FromVisual($win); $dpx = if ($src) { 1 / $src.CompositionTarget.TransformToDevice.M11 } else { 0.8 }
    $win.Left = $dpx; $win.Content.RenderTransform = New-Object Windows.Media.TranslateTransform (-$dpx), 0
    $script:lockSnap = New-Object Windows.Threading.DispatcherTimer; $script:lockSnap.Interval = [TimeSpan]::FromMilliseconds(650)
    $script:lockSnap.Add_Tick({ $this.Stop(); if ($win.IsVisible -and -not $script:unlocking) { $win.Left = 0; $win.Content.RenderTransform = $null } }); $script:lockSnap.Start()
  }
  $win.Show(); [void]$win.Activate(); [void]$pw.Focus()
  if ($actWin.IsVisible) {
    # the lock island now covers the pill: drop the pill window once the lock has painted (its first frames fade in)
    $script:activity.OffT = New-Object Windows.Threading.DispatcherTimer; $script:activity.OffT.Interval = [TimeSpan]::FromMilliseconds(300)
    $script:activity.OffT.Add_Tick({ $this.Stop(); if ($win.IsVisible -and -not $script:unlocking) { $actWin.Opacity = 0; $actWin.Hide() } }); $script:activity.OffT.Start()
  }
  if ($handoff) { Move-RecordingToLock }
  if ($intro) {
    # macOS-style lock-in (~0.6 s): the wallpaper dissolves straight over the desktop (still + video fade
    # as one layer, so nothing pops or goes black), eases in from a slight zoom, the clock drifts down
    $soft = New-Object Windows.Media.Animation.SineEase; $soft.EasingMode = 'EaseInOut'
    $spring = New-Object Spring
    $OP = [Windows.UIElement]::OpacityProperty
    (& $f Top).BeginAnimation($OP, (New-Keys @(@(0,0), @(100,0), @(480,1,$soft))))
    (& $f Bottom).BeginAnimation($OP, (New-Keys @(@(0,0), @(200,0), @(560,1,$soft))))
    if (-not $Instant) {
      (& $f BgHost).BeginAnimation($OP, (New-Anim 0 1 420 0 $soft))
      (& $f Shade).BeginAnimation($OP, (New-Keys @(@(0,0), @(420,0), @(421,1))))   # black backing only once the wallpaper covers it
      foreach ($p in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) {
        (& $f BgScale).BeginAnimation($p, (New-Anim 1.06 1 700 0 $spring))
      }
    }
    (& $f TopMove).BeginAnimation([Windows.Media.TranslateTransform]::YProperty, (New-Anim (-$H * 0.025) 0 650 80 $spring))
    if (-not $handoff -and (On 'faceId')) { Start-Face }   # recording: Move-RecordingToLock starts it once the pill has shrunk
  }
}

# ---------- Face ID (2D webcam, facecam.cs) ----------
# small notch -> a face comes into view: notch pops into the square card, rings spin while comparing
#   -> match: green Face ID + tick, unlock        -> not you: red Face ID, shrink back, shake
#   -> face leaves / nobody there: rings keep looping while the card shrinks back (never a tick)
# The camera only runs while looking: from locking until a result, or 10 s without a face.
# After that, click the notch (or move the mouse, if it just timed out) to look again.
$script:faceUi = 'off'; $script:cardOpen = $false
$SXp = [Windows.Media.ScaleTransform]::ScaleXProperty; $SYp = [Windows.Media.ScaleTransform]::ScaleYProperty
$OPp = [Windows.UIElement]::OpacityProperty; $DASHp = [Windows.Shapes.Shape]::StrokeDashOffsetProperty
# New-Ease 'spring'|'pop'|'out'|'soft': shared easing curves. 'spring' / 'pop' are the damped C# springs
# compiled into WinL.dll (tight / livelier), 'out' is SpringSettle (damping 1, no wobble), anything else SineEase in-out.
function New-Ease($kind) {
  switch ($kind) {
    'pop' { New-Object SpringPop } 'spring' { New-Object Spring }
    'out' { $e = New-Object SpringSettle; $e }
    default { $e = New-Object Windows.Media.Animation.SineEase; $e.EasingMode = 'EaseInOut'; $e }
  }
}
# the hint fades in, stays, fades out and comes back, like the iPhone's "swipe up to open"
function Show-OpenHint {
  (& $f OpenHint).Visibility = 'Visible'
  $k = New-Keys @(@(0,0), @(350,1), @(2850,1), @(3200,0), @(3700,0))
  $k.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever
  (& $f OpenText).BeginAnimation([Windows.UIElement]::OpacityProperty, $k)
}
function Hide-OpenHint { (& $f OpenText).BeginAnimation([Windows.UIElement]::OpacityProperty, $null); (& $f OpenText).Opacity = 0; (& $f OpenHint).Visibility = 'Collapsed' }
function Set-FaceHint($text) { $h = & $f FaceHint; $h.Text = $text; $h.Visibility = if ($text) { 'Visible' } else { 'Hidden' } }
# Start-Face [-Enroll]: starts the FaceCam camera thread and opens the notch card to scan (or to set up).
# Skipped when Face ID is unavailable or not set up, an unlock is running, or a snapshot self-test runs.
function Start-Face([switch]$Enroll) {
  if (-not $faceOk -or $script:unlocking -or -not $win.IsVisible) { return }
  if ($env:FAKELOCK_FACETEST -or $env:FAKELOCK_CLEANTEST -or $env:FAKELOCK_DONETEST -or $env:FAKELOCK_NOTCHTEST -or $env:FAKELOCK_LOCKDEMO) { return }
  if (-not $Enroll -and -not [FaceCam]::Enrolled) { return }
  [FaceCam]::Start([bool]$Enroll)
  $script:faceUi = if ($Enroll) { 'enroll' } else { 'looking' }
  $script:faceT0 = Get-Date; $script:lastFace = Get-Date
  # the island opens and scans straight away, like the iPhone when you raise it
  $script:cardOpen = $true; Open-Card
  if (-not $Enroll) { Show-Face }   # blue rings the whole time the camera scans, face or not
  Set-FaceHint $(if ($Enroll) { 'Look at the camera and move your head a little' } else { '' })
}
function Stop-Face { if ($faceOk) { [FaceCam]::Stop() }; $script:faceUi = 'off' }
function Start-Rings {
  $spin = New-Anim 0 360 1400; $spin.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever
  (& $f CardSpinRot).BeginAnimation([Windows.Media.RotateTransform]::AngleProperty, $spin)
  $i = 0
  foreach ($g in 'C1', 'C2', 'C3') {   # three rings squashing on different beats = one tumbling gyroscope
    $sq = New-Anim 1 0.12 (560 + 140 * $i) 0 (New-Ease 'soft'); $sq.AutoReverse = $true
    $sq.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever
    (& $f $g).BeginAnimation($SXp, $sq); $i++
  }
  foreach ($n in 'Ring2', 'Ring3') { (& $f $n).BeginAnimation($OPp, $null) }
  # while searching the rings breathe dim / bright, like the reference
  $br = New-Keys @(@(0,1), @(900,0.45,(New-Ease 'soft')), @(1800,1,(New-Ease 'soft')))
  $br.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever
  (& $f CardSpinBox).BeginAnimation($OPp, $br)
}
# endless animations keep WPF redrawing every frame, so they must be stopped whenever they are hidden
function Stop-Rings {
  (& $f CardSpinRot).BeginAnimation([Windows.Media.RotateTransform]::AngleProperty, $null)
  foreach ($g in 'C1', 'C2', 'C3') { (& $f $g).BeginAnimation($SXp, $null) }
  (& $f CardSpinBox).BeginAnimation($OPp, $null)
}
function Stop-Loops { Stop-Rings; (& $f FeatX).BeginAnimation([Windows.Media.TranslateTransform]::XProperty, $null) }
function Reset-Card {
  Stop-Loops; $script:cardOpen = $false; $script:faceShown = $false
  foreach ($n in 'Card', 'CardSpin', 'CardFace', 'CardDone', 'FaceFeat', 'FaceSmile', 'FaceFrown', 'FaceFrame', 'Ring2', 'Ring3') { (& $f $n).BeginAnimation($OPp, $null) }
  (& $f Card).Opacity = 0; (& $f CardSpin).Opacity = 1; (& $f CardFace).Opacity = 1; (& $f CardDone).Opacity = 0
  (& $f FaceFeat).Opacity = 1; (& $f FaceSmile).Opacity = 1; (& $f FaceFrown).Opacity = 0; (& $f FaceFrame).Opacity = 1
  foreach ($n in 'CardSpinScale', 'CardFaceScale', 'FrameScale', 'CardDoneScale') { foreach ($p in $SXp, $SYp) { (& $f $n).BeginAnimation($p, $null) } }
  (& $f FrameRot).BeginAnimation([Windows.Media.RotateTransform]::AngleProperty, $null)
  (& $f FaceBrush).BeginAnimation([Windows.Media.SolidColorBrush]::ColorProperty, $null); (& $f FaceBrush).Color = [Windows.Media.ColorConverter]::ConvertFromString('#8E8E93')
  foreach ($n in 'CardCircle', 'CardCheck') { (& $f $n).BeginAnimation($DASHp, $null) }
  (& $f IslShake).BeginAnimation([Windows.Media.TranslateTransform]::XProperty, $null)
  Set-FaceHint ''
}
function Open-Card {
  $spring = New-Ease 'spring'; $out = New-Ease 'out'
  Reset-Card; $script:cardOpen = $true
  # pill flows into the rounded square: quick start, tightly damped settle (no cartoon bounce); height leads
  $isl.BeginAnimation([Windows.FrameworkElement]::WidthProperty,  (New-Keys @(@(0,$isl.ActualWidth), @(620,$cardW,$spring))))
  $isl.BeginAnimation([Windows.FrameworkElement]::HeightProperty, (New-Keys @(@(0,$isl.ActualHeight), @(560,$cardH,$spring))))
  (& $f IslandLock).BeginAnimation($OPp, $null); (& $f IslandLock).Opacity = 1   # lock stays on the left
  (& $f Card).Opacity = 1
  # waiting: the right side stays blank; the blue scanning ball only appears once a face is seen
  (& $f CardSpin).Opacity = 0; (& $f CardFace).Opacity = 0
}
function Close-Card([int]$delay = 0) {
  $spring = New-Ease 'spring'; $out = New-Ease 'out'
  $script:cardOpen = $false
  $isl.BeginAnimation([Windows.FrameworkElement]::WidthProperty,  (New-Keys @(@(0,$isl.ActualWidth), @($delay,$isl.ActualWidth), @(($delay + 560),$lockW,$spring))))
  $isl.BeginAnimation([Windows.FrameworkElement]::HeightProperty, (New-Keys @(@(0,$isl.ActualHeight), @($delay,$isl.ActualHeight), @(($delay + 500),$islH,$spring))))
  # whatever is showing (rings keep looping, no tick) shrinks and fades as the card closes
  foreach ($p in $SXp, $SYp) {
    (& $f CardSpinScale).BeginAnimation($p, (New-Keys @(@(0,1), @($delay,1), @(($delay + 400),0.4,$out))))
    (& $f CardFaceScale).BeginAnimation($p, (New-Keys @(@(0,1), @($delay,1), @(($delay + 400),0.5,$out))))
  }
  $cf = New-Keys @(@(0,1), @($delay,1), @(($delay + 240),0,$out))
  $cf.Add_Completed({ if (-not $script:cardOpen) { Stop-Loops } })
  (& $f Card).BeginAnimation($OPp, $cf)
  $lo = (& $f IslandLock).Opacity
  (& $f IslandLock).BeginAnimation($OPp, (New-Keys @(@(0,$lo), @(($delay + 260),$lo), @(($delay + 460),1,$out))))
}
# a face is in view: the Face ID icon turns into the blue scanning ball (same spot, right side)
function Show-Face {
  $spring = New-Ease 'spring'; $out = New-Ease 'out'
  $script:faceShown = $true
  (& $f CardFace).BeginAnimation($OPp, (New-Anim (& $f CardFace).Opacity 0 180 0 $out))
  foreach ($p in $SXp, $SYp) {
    (& $f CardFaceScale).BeginAnimation($p, (New-Anim 1 0.7 200 0 $out))
    (& $f CardSpinScale).BeginAnimation($p, (New-Keys @(@(0,0.6), @(100,0.6), @(560,1,$spring))))
  }
  (& $f CardSpin).BeginAnimation($OPp, (New-Keys @(@(0,0), @(100,0), @(300,1,$out))))
  Start-Rings
}
# success: the blue ball turns green, settles into one circle and the tick draws (the lock opens after, in Unlock)
function Show-CardSuccess {
  $spring = New-Ease 'spring'; $out = New-Ease 'out'
  $script:cardOpen = $false
  if (-not $script:faceShown) { (& $f CardFace).BeginAnimation($OPp, (New-Anim (& $f CardFace).Opacity 0 150 0 $out)) }
  foreach ($g in 'C1', 'C2', 'C3') { (& $f $g).BeginAnimation($SXp, (New-Anim (& $f $g).ScaleX 1 200 0 $spring)) }
  foreach ($n in 'Ring2', 'Ring3') { (& $f $n).BeginAnimation($OPp, (New-Anim (& $f $n).Opacity 0 200 0 $out)) }
  (& $f CardSpinRot).BeginAnimation([Windows.Media.RotateTransform]::AngleProperty, $null)
  (& $f CardSpinBox).BeginAnimation($OPp, (New-Anim (& $f CardSpinBox).Opacity 1 120 0 $out))
  (& $f CardSpin).BeginAnimation($OPp, (New-Keys @(@(0,(& $f CardSpin).Opacity), @(180,1), @(300,0,$out))))
  $c0 = 170
  (& $f CardDone).BeginAnimation($OPp, (New-Keys @(@(0,0), @($c0,0), @(($c0 + 60),1))))
  foreach ($p in $SXp, $SYp) { (& $f CardDoneScale).BeginAnimation($p, (New-Keys @(@(0,0.9), @($c0,0.9), @(($c0 + 380),1,$spring)))) }
  (& $f CardCircle).BeginAnimation($DASHp, (New-Keys @(@(0,34), @($c0,34), @(($c0 + 240),0,$out))))
  (& $f CardCheck).BeginAnimation($DASHp, (New-Keys @(@(0,9), @(($c0 + 200),9), @(($c0 + 400),0,$out))))
  $t = New-Object Windows.Threading.DispatcherTimer; $t.Interval = [TimeSpan]::FromMilliseconds(420)
  $t.Add_Tick({ $this.Stop(); Stop-Loops }); $t.Start()
}
# fail: the ball turns back into the Face ID icon, red and frowning, which shakes its head while the
# whole island shakes "no", then the island shrinks back to the pill
function Show-CardFail([string]$hint) {
  $spring = New-Ease 'spring'; $out = New-Ease 'out'; $soft = New-Ease 'soft'
  (& $f CardSpin).BeginAnimation($OPp, (New-Anim (& $f CardSpin).Opacity 0 150 0 $out))
  (& $f CardFace).BeginAnimation($OPp, (New-Anim (& $f CardFace).Opacity 1 150 0 $out))
  foreach ($p in $SXp, $SYp) { (& $f CardFaceScale).BeginAnimation($p, (New-Keys @(@(0,0.8), @(400,1,$spring)))) }
  $script:faceShown = $false; Stop-Rings
  $red = [Windows.Media.ColorConverter]::ConvertFromString('#AEAEB2')   # grey, not red: calmer, more like Apple
  (& $f FaceBrush).BeginAnimation([Windows.Media.SolidColorBrush]::ColorProperty, (New-Object Windows.Media.Animation.ColorAnimation $red, ([TimeSpan]::FromMilliseconds(150))))
  (& $f FaceSmile).BeginAnimation($OPp, (New-Anim 1 0 180 0 $out))
  (& $f FaceFrown).BeginAnimation($OPp, (New-Anim 0 1 180 0 $out))
  (& $f FeatX).BeginAnimation([Windows.Media.TranslateTransform]::XProperty, (New-Keys @(@(0,(& $f FeatX).X), @(150,0,$out), @(260,-2.4,$out), @(410,2.4,$soft), @(560,-1.7,$soft), @(700,1,$soft), @(840,0,$spring))))
  $a = $islH * 0.28
  (& $f IslShake).BeginAnimation([Windows.Media.TranslateTransform]::XProperty, (New-Keys @(@(0,0), @(150,0), @(200,(-$a)), @(270,$a), @(340,(-$a * 0.8)), @(410,($a * 0.6)), @(480,(-$a * 0.3)), @(580,0,$out))))
  Close-Card 950
  Set-FaceHint $hint
}
# ---------- Face ID setup (iPhone style, 4 directions) ----------
$enW = $H * 0.34; $enH = $H * 0.42; $ringD = $enW * 0.74
function Build-Ticks {
  $c = & $f Ticks; $c.Children.Clear(); $script:ticks = @()
  $c.Width = $ringD; $c.Height = $ringD
  (& $f Preview).Width = $ringD * 0.8; (& $f Preview).Height = $ringD * 0.8
  (& $f EnrollRing).Width = $ringD; (& $f EnrollRing).Height = $ringD
  (& $f EnrollText).FontSize = $H * 0.016; (& $f EnrollText).Width = $enW * 0.85; (& $f EnrollText).Margin = "0,$([int]($H * 0.018)),0,0"
  # four arcs round the face (up / right / down / left, iOS 27 style): grey until that direction is captured, then blue
  $rr = $ringD * 0.47; $cc = $ringD / 2; $half = 31
  for ($q = 0; $q -lt 4; $q++) {
    $a1 = ($q * 90 - $half) * [math]::PI / 180; $a2 = ($q * 90 + $half) * [math]::PI / 180   # 0 = top, clockwise
    $fig = New-Object Windows.Media.PathFigure; $fig.StartPoint = New-Object Windows.Point ($cc + $rr * [math]::Sin($a1)), ($cc - $rr * [math]::Cos($a1))
    $arc = New-Object Windows.Media.ArcSegment (New-Object Windows.Point ($cc + $rr * [math]::Sin($a2)), ($cc - $rr * [math]::Cos($a2))), (New-Object Windows.Size $rr, $rr), 0, $false, ([Windows.Media.SweepDirection]::Clockwise), $true
    $fig.Segments.Add($arc); $geo = New-Object Windows.Media.PathGeometry; $geo.Figures.Add($fig)
    $l = New-Object Windows.Shapes.Path; $l.Data = $geo; $l.StrokeThickness = [math]::Max(3, $ringD * 0.032); $l.StrokeStartLineCap = 'Round'; $l.StrokeEndLineCap = 'Round'
    $l.Stroke = New-Object Windows.Media.SolidColorBrush ([Windows.Media.Color]::FromArgb(0x59, 255, 255, 255))
    $script:ticks += ,@($l, $q, 0); [void]$c.Children.Add($l)
  }  foreach ($n in 'EnrollSpin', 'EnrollDone') { (& $f $n).Width = $ringD * 0.36; (& $f $n).Height = $ringD * 0.36; (& $f $n).BeginAnimation($OPp, $null); (& $f $n).Opacity = 0 }
  foreach ($n in 'EnrollCheck', 'Preview', 'ERing2', 'ERing3', 'EnrollText') { (& $f $n).BeginAnimation($OPp, $null) }
  (& $f EnrollCheck).Opacity = 0; (& $f Preview).Opacity = 1; (& $f ERing2).Opacity = 0.85; (& $f ERing3).Opacity = 0.8
  foreach ($n in 'EnrollCircle', 'EnrollCheck') { (& $f $n).BeginAnimation($DASHp, $null) }  $script:dirsShown = 0
}
function Update-Ticks([int]$dirs) {
  $green = [Windows.Media.ColorConverter]::ConvertFromString('#0A84FF')   # blue, like the iOS setup arcs
  foreach ($tk in $script:ticks) {
    $bit = 1 -shl $tk[1]
    if (($dirs -band $bit) -and -not ($script:dirsShown -band $bit)) {
      # that direction's arc lights up blue
      $ca = New-Object Windows.Media.Animation.ColorAnimation $green, ([TimeSpan]::FromMilliseconds(260))
      $ca.BeginTime = [TimeSpan]::FromMilliseconds(12 * ($tk[2] % 12))
      $tk[0].Stroke.BeginAnimation([Windows.Media.SolidColorBrush]::ColorProperty, $ca)
    }
  }
  $script:dirsShown = $script:dirsShown -bor $dirs
}
# Start-FaceEnrollment: Face ID setup. Springs the notch into the big card with a mirrored live camera
# preview and the four direction arcs; Update-FaceEnrollment then drives it.
function Start-FaceEnrollment {
  if (-not $faceOk -or $script:unlocking -or -not $win.IsVisible) { return }
  Stop-Face; Reset-Card; Build-Ticks
  $spring = New-Ease 'spring'; $out = New-Ease 'out'
  $script:wb = New-Object Windows.Media.Imaging.WriteableBitmap ([FaceCam]::Width), ([FaceCam]::Height), 96, 96, ([Windows.Media.PixelFormats]::Bgra32), $null
  $br = New-Object Windows.Media.ImageBrush $script:wb; $br.Stretch = 'UniformToFill'
  $br.RelativeTransform = New-Object Windows.Media.ScaleTransform -1, 1, 0.5, 0.5   # mirror, like the front camera
  (& $f Preview).Fill = $br
  (& $f Preview).Effect = $null   # no effect while the camera is live: it was redrawn every frame (lag)
  (& $f EnrollText).Text = 'Position your face in the circle'
  $en = & $f Enroll; $en.Visibility = 'Visible'
  (& $f IslandLock).BeginAnimation($OPp, (New-Anim (& $f IslandLock).Opacity 0 120 0 $out))
  $isl.BeginAnimation([Windows.FrameworkElement]::WidthProperty,  (New-Keys @(@(0,$isl.ActualWidth), @(700,$enW,$spring))))
  $isl.BeginAnimation([Windows.FrameworkElement]::HeightProperty, (New-Keys @(@(0,$isl.ActualHeight), @(650,$enH,$spring))))
  $en.BeginAnimation($OPp, (New-Keys @(@(0,0), @(200,0), @(450,1,$out))))
  foreach ($pp in $SXp, $SYp) { (& $f EnrollScale).BeginAnimation($pp, (New-Keys @(@(0,0.7), @(150,0.7), @(700,1,$spring)))) }
  [FaceCam]::Start($true)
  $script:faceUi = 'enroll'; $script:faceT0 = Get-Date; $script:lastSeq = -1
  if (-not $script:pvTimer) {
    $script:pvTimer = New-Object Windows.Threading.DispatcherTimer
    $script:pvTimer.Interval = [TimeSpan]::FromMilliseconds(33)
    $script:pvTimer.Add_Tick({
      $sq = [FaceCam]::PreviewSeq
      if ($sq -eq $script:lastSeq -or -not [FaceCam]::Preview) { return }
      $script:lastSeq = $sq
      [Threading.Monitor]::Enter([FaceCam]::PreviewLock)
      try { $script:wb.WritePixels((New-Object Windows.Int32Rect 0, 0, ([FaceCam]::Width), ([FaceCam]::Height)), [FaceCam]::Preview, [FaceCam]::Width * 4, 0) }
      finally { [Threading.Monitor]::Exit([FaceCam]::PreviewLock) }
    })
  }
  $script:pvTimer.Start()
}
# Update-FaceEnrollment: polled by the 100 ms key timer during setup. Mirrors FaceCam progress into the ticks
# and instruction text; finishes on success (Saved), error (Failed) or after 45 s.
function Update-FaceEnrollment {
  $s = [FaceCam]::State; $age = ((Get-Date) - $script:faceT0).TotalSeconds
  if ([FaceCam]::CenterDone) { (& $f EnrollText).Text = 'Move your head slowly up, right, down and left to complete the circle' }
  Update-Ticks ([FaceCam]::Dirs)
  if ($s -eq [FaceCam]::Saved) {
    Write-Log ('Face ID set up (threshold {0:N2}, own-sample spread {1:N2})' -f [FaceCam]::Threshold, [FaceCam]::LastDist)
    Complete-FaceEnrollment $true
  } elseif ($s -eq [FaceCam]::Failed -or $age -gt 45) {
    Write-Log "Face ID setup failed: state $s, dirs $([FaceCam]::Dirs), $([FaceCam]::Error)"
    Complete-FaceEnrollment $false
  }
}
# Complete-FaceEnrollment $ok: stops the camera. Success: blurs the last frame, spins rings into a green tick,
# holds 2.5 s; failure: shows a retry message for 1.3 s. Then the card shrinks back into the notch.
function Complete-FaceEnrollment([bool]$ok) {
  $script:faceUi = 'off'; if ($script:pvTimer) { $script:pvTimer.Stop() }; [FaceCam]::Stop()
  $spring = New-Ease 'spring'; $out = New-Ease 'out'; $soft = New-Ease 'soft'
  if ($ok) {
    Update-Ticks 15
    # the last camera frame stays, blurred (the camera is already off, so the blur costs nothing)
    if (-not $env:FAKELOCK_LOCKDEMO) {   # demo has no camera frame to blur (and the blur slowed its capture)
    $bl = New-Object Windows.Media.Effects.BlurEffect; (& $f Preview).Effect = $bl
      $bl.BeginAnimation([Windows.Media.Effects.BlurEffect]::RadiusProperty, (New-Anim 0 16 450 0 $out)) }
    (& $f Preview).BeginAnimation($OPp, (New-Anim 1 0.6 450 0 $out))
    # blue scanning rings spin on top...
    $sp = & $f EnrollSpin
    $sp.BeginAnimation($OPp, (New-Keys @(@(0,0), @(150,0), @(350,1,$out), @(1150,1), @(1300,0,$out))))
    foreach ($pp in $SXp, $SYp) { (& $f EnrollSpinScale).BeginAnimation($pp, (New-Keys @(@(0,0.6), @(150,0.6), @(600,1,$spring)))) }
    $rot = New-Anim 0 360 1400; $rot.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever
    (& $f ERot).BeginAnimation([Windows.Media.RotateTransform]::AngleProperty, $rot)
    $i = 0
    foreach ($g in 'E1', 'E2', 'E3') {
      # squash on different beats, then all settle into one circle at ~1 s
      (& $f $g).BeginAnimation($SXp, (New-Keys @(@(0,1), @((280 + 70 * $i),0.12,$soft), @((560 + 140 * $i),1,$soft), @((780 + 70 * $i),0.2,$soft), @(1100,1,$spring)))); $i++
    }
    foreach ($n in 'ERing2', 'ERing3') { (& $f $n).BeginAnimation($OPp, (New-Keys @(@(0,(& $f $n).Opacity), @(950,(& $f $n).Opacity), @(1100,0,$out)))) }
    # ...and become a green circle with a tick
    (& $f EnrollDone).BeginAnimation($OPp, (New-Keys @(@(0,0), @(1100,0), @(1180,1))))
    (& $f EnrollCircle).BeginAnimation($DASHp, (New-Keys @(@(0,41), @(1100,41), @(1350,0,$out))))
    (& $f EnrollCheck).BeginAnimation($OPp, (New-Keys @(@(0,0), @(1290,0), @(1300,1))))   # round cap would show a dot before it draws
    (& $f EnrollCheck).BeginAnimation($DASHp, (New-Keys @(@(0,10), @(1300,10), @(1520,0,$out))))
    $st = New-Object Windows.Threading.DispatcherTimer; $st.Interval = [TimeSpan]::FromMilliseconds(1400)
    $st.Add_Tick({ $this.Stop(); (& $f ERot).BeginAnimation([Windows.Media.RotateTransform]::AngleProperty, $null) }); $st.Start()
    (& $f EnrollText).Text = 'Face ID is set up'
  } else { (& $f EnrollText).Text = "Setup didn't finish - try again" }
  # hold, then the card springs back into the notch with everything inside shrinking in proportion
  # (same spring, same time), fading only at the very end
  $hold = if ($ok) { 2500 } else { 1300 }; $dur = 600
  $isl.BeginAnimation([Windows.FrameworkElement]::WidthProperty,  (New-Keys @(@(0,$isl.ActualWidth), @($hold,$isl.ActualWidth), @(($hold + $dur),$lockW,$spring))))
  $isl.BeginAnimation([Windows.FrameworkElement]::HeightProperty, (New-Keys @(@(0,$isl.ActualHeight), @($hold,$isl.ActualHeight), @(($hold + $dur),$islH,$spring))))
  $k = $islH / $enH
  foreach ($pp in $SXp, $SYp) { (& $f EnrollScale).BeginAnimation($pp, (New-Keys @(@(0,1), @($hold,1), @(($hold + $dur),$k,$spring)))) }
  $fo = New-Keys @(@(0,1), @(($hold + 250),1), @(($hold + 450),0,$out))
  $fo.Add_Completed({ if ($script:faceUi -ne 'enroll') { (& $f Enroll).Visibility = 'Collapsed'; (& $f Preview).Fill = $null; (& $f Preview).Effect = $null; $script:wb = $null } })
  (& $f Enroll).BeginAnimation($OPp, $fo)
  (& $f IslandLock).BeginAnimation($OPp, (New-Keys @(@(0,0), @(($hold + 350),0), @(($hold + 550),1,$out))))
  Set-FaceHint $(if ($ok) { 'Face ID is ready' } else { '' })
}
function Update-FaceScan {
  if (-not $faceOk -or $script:faceUi -in 'off', 'idle', 'failed', 'ready') { return }
  $s = [FaceCam]::State; $now = Get-Date; $age = ($now - $script:faceT0).TotalSeconds
  if ($script:faceUi -eq 'enroll') { Update-FaceEnrollment; return }
  switch ($s) {
    ([FaceCam]::Comparing) { $script:lastFace = $now; if (-not $script:cardOpen) { $script:cardOpen = $true; Open-Card }; if (-not $script:faceShown) { Show-Face } }
    ([FaceCam]::Looking) {
      $gone = ($now - $script:lastFace).TotalSeconds
      # nobody there: no error, the camera turns off and the notch shrinks back quietly (space or a click scans again);
      # a clean scan brings the password back (checked below)
      if ($gone -gt 5) { Stop-Face; $script:faceUi = 'idle'; Close-Card; Set-FaceHint 'Click the notch to use Face ID' }
    }
    ([FaceCam]::Matched) { Write-Log ('Face ID: matched (distance {0:N2} < {1:N2}, learned looks {2})' -f [FaceCam]::LastDist, [FaceCam]::Threshold, [FaceCam]::Learned); Stop-Face; $script:faceUi = 'ready'; $script:faceTicked = $false
      # let the blue scan run ~1 s longer before the green face -> tick
      $st2 = New-Object Windows.Threading.DispatcherTimer; $st2.Interval = [TimeSpan]::FromMilliseconds(1000)
      $st2.Add_Tick({ $this.Stop(); if ($script:faceUi -eq 'ready' -and -not $script:unlocking) { $script:faceTicked = $true; Show-CardSuccess; Set-FaceHint ''; Open-ReadyShackle; if (On 'faceAuto') { Open-AfterFace } else { Show-OpenHint } } }); $st2.Start()   # mostly scan, a short tick, then open (or wait for a key, per Settings)
      # the match is kept (lock stays open) until space, a click, or the next lock - no 30 s timeout
    }
    ([FaceCam]::NoMatch) {
      Write-Log ('Face ID: not recognised (best distance {0:N2}, needs < {1:N2})' -f [FaceCam]::LastDist, [FaceCam]::Threshold)
      Stop-Face; $script:faceUi = 'failed'; Show-CardFail 'Not recognised - click the notch to try again, or type your password'
    }
    ([FaceCam]::Failed) { Write-Log "Face ID camera error: $([FaceCam]::Error)"; Stop-Face; if ($script:cardOpen) { Close-Card } }
  }
  if ($script:faceUi -eq 'looking' -and $age -gt 20) { Stop-Face; $script:faceUi = 'idle'; if ($script:cardOpen) { Close-Card }; Set-FaceHint 'Click the notch to use Face ID' }
  # clean (space pressed early): a match opens straight away; anything else (no match, nobody, timeout) brings the password back
  if ($script:clean) {
    if ($script:faceUi -eq 'ready') { if (-not $script:unlocking) { Open-AfterFace } }
    elseif ($script:faceUi -eq 'failed') { Show-CleanScanFailure }   # not you: the Face ID frowns and shakes, then the password
    elseif ($script:faceUi -ne 'looking') { Exit-Clean }  # nobody / timeout / error: straight back, no shake
  }
}
# Show-CleanScanFailure: the big Face ID stops pulsing, frowns and shakes its head "no", then the password page comes back
function Show-CleanScanFailure {
  if (-not $script:clean -or $script:cleanFailing) { return }
  $script:cleanFailing = $true; $out = New-Ease 'out'
  (& $f BigFace).BeginAnimation($OPp, (New-Anim (& $f BigFace).Opacity 1 120 0 $out))
  (& $f BigSmile).BeginAnimation($OPp, (New-Anim 1 0 160 0 $out)); (& $f BigFrown).BeginAnimation($OPp, (New-Anim 0 1 160 0 $out))
  $k = New-Keys @(@(0,0), @(70,-2.2), @(150,2.2), @(230,-1.8), @(310,1.4), @(390,-0.8), @(470,0))
  (& $f BigFaceShake).BeginAnimation([Windows.Media.TranslateTransform]::XProperty, $k)
  (& $f BigFeatX).BeginAnimation([Windows.Media.TranslateTransform]::XProperty, (New-Keys @(@(0,0), @(70,-0.8), @(150,0.8), @(230,-0.6), @(310,0.5), @(470,0))))
  $t = New-Object Windows.Threading.DispatcherTimer; $t.Interval = [TimeSpan]::FromMilliseconds(750)
  $t.Add_Tick({ $this.Stop(); $script:cleanFailing = $false; Exit-Clean }); $t.Start()
}
# Enter-Clean: space pressed before Face ID matched (iPhone swipe-up). The clock and password fade, a Face ID
# scans under the notch, and a match then opens with no second key press. Exit-Clean puts the password back.
$script:clean = $false
function Enter-Clean {
  if ($script:clean) { return }
  $script:clean = $true; $out = New-Ease 'out'; $spring = New-Ease 'spring'
  Write-Log 'Face ID: early space, clean scan'
  (& $f BigSmile).BeginAnimation($OPp, $null); (& $f BigSmile).Opacity = 1; (& $f BigFrown).BeginAnimation($OPp, $null); (& $f BigFrown).Opacity = 0   # smiling again after a fail
  $bf = & $f BigFace; $bf.Width = $islH * 1.5; $bf.Height = $islH * 1.5; $bf.Margin = New-Object Windows.Thickness 0, ($islH * 1.9), 0, 0
  foreach ($n in 'DateText', 'TimeText', 'AvatarBox', 'NameText', 'Box', 'FaceHint') { (& $f $n).BeginAnimation($OPp, (New-Anim (& $f $n).Opacity 0 220 0 $out)) }
  (& $f Bottom).IsHitTestVisible = $false; Hide-OpenHint
  foreach ($p in $SXp, $SYp) { (& $f BigFaceScale).BeginAnimation($p, (New-Keys @(@(0,0.7), @(420,1,$spring)))) }
  $br = New-Keys @(@(0,0), @(260,1,$out), @(1100,0.5,(New-Ease 'soft')), @(1900,1,(New-Ease 'soft')))
  $br.Add_Completed({ if ($script:clean) { $k = New-Keys @(@(0,1), @(800,0.5,(New-Ease 'soft')), @(1600,1,(New-Ease 'soft'))); $k.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever; (& $f BigFace).BeginAnimation($OPp, $k) } })
  (& $f BigFace).BeginAnimation($OPp, $br)
  if ($script:faceUi -ne 'looking') { Start-Face }
  if ($script:faceUi -ne 'looking') { Exit-Clean; return }   # Face ID could not start: straight back to the password
  # the blue scanning rings run in the notch together with the Face ID under it
  $script:lastFace = Get-Date
  if (-not $script:cardOpen) { $script:cardOpen = $true; Open-Card }
  if (-not $script:faceShown) { Show-Face }
}
function Exit-Clean([switch]$Quiet) {
  if (-not $script:clean) { return }
  $script:clean = $false; $out = New-Ease 'out'
  (& $f BigFace).BeginAnimation($OPp, (New-Anim (& $f BigFace).Opacity 0 180 0 $out))
  if ($Quiet) { return }
  Write-Log 'Face ID: clean scan ended, password back'
  $i = 0; foreach ($n in 'DateText', 'TimeText', 'AvatarBox', 'NameText', 'Box', 'FaceHint') { (& $f $n).BeginAnimation($OPp, (New-Keys @(@(0,0), @((80 + 40 * $i),0), @((380 + 40 * $i),1,$out)))); $i++ }
  (& $f Bottom).IsHitTestVisible = $true; [void]$pw.Focus()
}
$isl.Add_MouseLeftButtonUp({ if ($script:faceUi -in 'off', 'idle', 'failed' -and -not $script:unlocking) { Start-Face } })
(& $f FaceHint).Add_MouseLeftButtonUp({ if ($script:faceUi -in 'off', 'idle', 'failed' -and -not $script:unlocking) { Start-Face } })
# matched and waiting: any key or click opens with the swipe (Preview so the password box never sees it)
# open: the green face -> tick plays now, with the lock springing open, and they leave together
# matched, waiting for space: the lock on the left already springs open (the tick stays on the right)
$script:shackleOpen = $false
function Open-ReadyShackle {
  if ($script:shackleOpen) { return }; $script:shackleOpen = $true
  $out = New-Ease 'out'; $spring = New-Ease 'spring'; $pop = New-Ease 'pop'
  # unlocked by face: no password needed, so the box fades away (comes back on the next lock)
  $bx = & $f Box; $bx.BeginAnimation($OPp, (New-Anim $bx.Opacity 0 250 0 $out)); $bx.IsHitTestVisible = $false
  (& $f Shackle).BeginAnimation([Windows.Media.TranslateTransform]::YProperty, (New-Keys @(@(0,0), @(100,-3,$out), @(360,-1.6,$spring))))
  (& $f Shackle).BeginAnimation([Windows.Media.TranslateTransform]::XProperty, (New-Keys @(@(0,0), @(50,0), @(350,4.6,$pop))))
  # after 4 s the tick goes and the notch shrinks back to its normal size; the open lock stays
  $t = New-Object Windows.Threading.DispatcherTimer; $t.Interval = [TimeSpan]::FromSeconds(4)
  $t.Add_Tick({ $this.Stop(); if ($script:faceUi -eq 'ready' -and $script:shackleOpen -and -not $script:unlocking) {
    Close-Card
    # the open lock must stay on the small notch
    $il = & $f IslandLock; $il.BeginAnimation($OPp, $null); $il.Opacity = 1; $il.Visibility = 'Visible'
    foreach ($p in $SXp, $SYp) { (& $f LockScale).BeginAnimation($p, $null); (& $f LockScale).SetValue($p, [double]1) }
    Write-Log ("ready: notch shrunk, lock op={0} vis={1} w={2:N0} isl={3:N0}" -f $il.Opacity, $il.Visibility, $il.ActualWidth, $isl.ActualWidth) } }); $t.Start()
}
function Open-AfterFace { $script:faceUi = 'off'; Exit-Clean -Quiet; if (-not $script:faceTicked) { Show-CardSuccess }; Unlock -Face -Swipe }   # opened during the extra scan: tick now
# space never types into the password: after a match it opens; before one it starts the clean scan.
# Any other key during the clean scan brings the password back and types into it.
$win.Add_PreviewKeyDown({
  if ($script:unlocking -or (& $f Custom).Visibility -eq 'Visible') { return }
  if ($_.Key -eq 'Space') {
    $_.Handled = $true
    if ($script:faceUi -eq 'ready') { Open-AfterFace }
    elseif ($script:clean) {   # space again during the clean scan: give up on Face ID, back to the password page
      if ($script:faceUi -eq 'looking') { Stop-Face; $script:faceUi = 'idle'; if ($script:cardOpen) { Close-Card } }
      Exit-Clean
    }
    elseif ($script:noPw) { Unlock }
    elseif ($faceOk -and [FaceCam]::Enrolled) { Enter-Clean }
  } elseif ($script:clean) { Exit-Clean }
})
# after a Face ID match only Space opens the lock: a click is free for the cards (tap the stack, Stop, play / pause)
$win.Add_MouseMove({ if ($script:faceUi -eq 'idle' -and -not $script:unlocking) { Start-Face } })   # "wake" after a timeout, not after a fail
$pw.Add_KeyDown({
  if ($_.Key -ne 'Return') { return }
  $passwordDebounce.Stop()
  if (-not (Test-Path -LiteralPath $pwFile)) { Unlock; return }
  Start-PasswordVerification $pw.Password -FromEnter
})
$win.Add_MouseDown({ if ((& $f Custom).Visibility -ne 'Visible') { [void]$pw.Focus() } })   # not while the customise panel is open (it has its own box)
$win.Add_Closing({ $_.Cancel = $true })   # Alt+F4 does nothing
$win.Add_SourceInitialized({ [PinTop]::Attach((New-Object Windows.Interop.WindowInteropHelper $win).Handle) })

# Win+L: needs Windows' own Win+L lock disabled (DisableLockWorkstation policy)
$lockOff = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Policies\System' -ErrorAction SilentlyContinue).DisableLockWorkstation
Write-Log "started; hook=$([WinHook]::Start()) osdHide=$([OsdHide]::Start()) windowsLockDisabled=$lockOff"
$script:winHwnd = [IntPtr]::Zero
$script:actHwnd = [IntPtr]::Zero
$toggleFile = Join-Path $PSScriptRoot 'rec.toggle'
$keyTimer = New-Object Windows.Threading.DispatcherTimer
$keyTimer.Interval = [TimeSpan]::FromMilliseconds(100)
$keyTimer.Add_Tick({
  if ([WinHook]::Pressed) { [WinHook]::Pressed = $false; Write-Log 'Win+L caught'; if (On 'lockScreen') { Show-Lock } }   # lockScreen off = Dynamic Island only (Windows / WacOS lock screen locks)
  # Settings "Dynamic Island" switch off: no notch at all on the desktop (the lock screen keeps its own)
  if ($actWin) { $nv = if (On 'notch') { 'Visible' } else { 'Hidden' }
    if ($actWin.Visibility -ne $nv) { $actWin.Visibility = $nv; Write-Log "notch: $nv" } }
  $winVis = $win.IsVisible
  if ([PinTop]::Blocked) { Write-Log "lock window push blocked: $([PinTop]::Blocked)"; [PinTop]::Blocked = $null }
  $fgProc = $null; $fsNow = $null
  # the player app itself in front, maximized or full screen: its own song / lyrics are on screen, so the
  # now-playing pill steps aside to the empty notch, and comes back once it is minimised or not filling the screen
  if ($actWin -and -not $winVis) {
    $mh = $false; if ($script:media.App) {
      $fgProc = [WinWindow]::FgProcess()
      if ($fgProc -and $script:media.App -match "^$([regex]::Escape($fgProc))(\.exe)?$") {
        $fsNow = [WinWindow]::FullScreen()
        $mh = [WinWindow]::FgZoomed() -or $fsNow
      }
    }
    if ($mh -ne [bool]$script:media.Hid) { $script:media.Hid = $mh; Write-Log "player in front: $mh"
      if ($mh -and $script:activity.Open -and $script:activity.Kind -like 'media*') { Close-Activity } else { Refresh-Ongoing } }
  }
  if ($actWin -and -not $winVis) {
    # desktop / shell / Alt+Tab can report "busy" for a moment: ignore them and wait 1 s so the notch never blinks
    if ($null -eq $fsNow) { $fsNow = [WinWindow]::FullScreen() }
    $fs = $false
    if ($fsNow) {
      if ($null -eq $fgProc) { $fgProc = [WinWindow]::FgProcess() }
      $fs = $fgProc -notmatch '^(explorer|WacOS.*|ShellExperienceHost|SearchHost|StartMenuExperienceHost|powershell|FakeLock)$'
    }
    if ($fs) { if (-not $script:fsSince) { $script:fsSince = Get-Date }; $fs = ((Get-Date) - $script:fsSince).TotalMilliseconds -ge 1000 } else { $script:fsSince = $null }
    if ($fs -ne [bool]$script:fsHidden) {
      $script:fsHidden = $fs; Write-Log "fullscreen: $fs"
      $o = if ($fs) { 0 } else { 1 }
      $sine = New-Object Windows.Media.Animation.SineEase
      foreach ($w2 in $actWin, $recWin) { $w2.BeginAnimation([Windows.Window]::OpacityProperty, (New-Anim $w2.Opacity $o 200 0 $sine)) }
    }
  }
  if ($actWin) {
    if ([WinHook]::UsagePressed) { [WinHook]::UsagePressed = $false; Show-AgentUsage }
    if ([WinHook]::CapsPressed) { [WinHook]::CapsPressed = $false; Show-Caps ([Windows.Forms.Control]::IsKeyLocked('CapsLock')) }
    if ([WinHook]::NumPressed) { [WinHook]::NumPressed = $false;
      # read the toggle a beat later: on key-down the LED state hadn't flipped yet, so it always read "on"
      $nt = New-Object Windows.Threading.DispatcherTimer; $nt.Interval = [TimeSpan]::FromMilliseconds(150)
      $nt.Add_Tick({ $this.Stop(); Show-NumLock ([Windows.Forms.Control]::IsKeyLocked('NumLock')) }); $nt.Start() }
    if (-not $script:volWatch) {
      # fallback when the volume event isn't available: read a moment after the key
      if ([WinHook]::VolPressed) { [WinHook]::VolPressed = $false; $script:volAt = Get-Date }
      if ($script:volAt -and ((Get-Date) - $script:volAt).TotalMilliseconds -ge 60) { $script:volAt = $null; $mu = $false; $v = [single]0
        if ([WinAudio]::TryGetVolume([ref]$v, [ref]$mu)) { Show-Volume $mu $v } }
    } else { [WinHook]::VolPressed = $false }
    if ([WinDisplay]::BriChanged) { [WinDisplay]::BriChanged = $false; Show-Level 'brightness' ([string][char]0xE706) ([WinDisplay]::Brightness / 100) }
    Test-Clip
  }
  if ($winVis -and $script:winHwnd -eq [IntPtr]::Zero) { $script:winHwnd = (New-Object Windows.Interop.WindowInteropHelper $win).Handle }
  if ($actWin -and $script:actHwnd -eq [IntPtr]::Zero) { $script:actHwnd = (New-Object Windows.Interop.WindowInteropHelper $actWin).Handle }
  # the idle notch too: the WacOS menu bar is topmost and would otherwise cover it
  # not while locked: raising it and then the lock in the same tick let the compositor show a frame of the blank
  # activity pill over the lock's notch every few seconds (the lock icon blinked out)
  if ($script:actHwnd -ne [IntPtr]::Zero -and (On 'notch') -and -not ($winVis -and -not $script:unlocking) -and ($script:activity.Shown -or (-not $winVis -and -not $script:fsHidden))) { [WinWindow]::Raise($script:actHwnd) }
  # locked: the lock screen (its notch with the lock icon) stays above our activity pill, which would cover it with a blank notch
  if ($winVis -and $script:winHwnd -ne [IntPtr]::Zero -and -not $script:unlocking -and -not $recWin.IsVisible -and -not $script:dialogOpen) { [WinWindow]::Raise($script:winHwnd) }
  # our notch replaces WacOS's; WacOS re-shows its own on focus changes, so hide it every tick
  [WinWindow]::WacNotch($false)
  # wall clock ran 10 s+ ahead of awake time = the PC really slept: wake up on the lock screen
  # (a plain timer gap also fires when the UI thread stalls, e.g. under a fullscreen game)
  $now = Get-Date; $awake = [WinWindow]::AwakeSeconds()
  if ($script:lastTick -and (($now - $script:lastTick).TotalSeconds - ($awake - $script:lastAwake)) -gt 10 -and -not $winVis -and (On 'lockScreen')) { Write-Log 'woke from sleep'; Show-Lock }
  $script:lastTick = $now; $script:lastAwake = $awake
  Update-FaceScan
  # Ctrl+Alt+R, or the "Screen Recording" shortcut (it drops a rec.toggle file here)
  if ($script:recTogglePending -or (-not $script:rootWatcher -and (Test-Path $toggleFile))) {
    $script:recTogglePending = $false
    if (Test-Path $toggleFile) { Remove-Item $toggleFile -Force -ErrorAction SilentlyContinue; [WinHook]::RecPressed = $true }
  }
  if ([WinHook]::RecPressed) { [WinHook]::RecPressed = $false; if ($script:rec) { Stop-Rec } else { Start-Rec } }
  # during the unlock animation keep our notch above the WacOS notch (it is topmost too)
  if ($script:unlocking -and $winVis -and $script:winHwnd -ne [IntPtr]::Zero) { [WinWindow]::Raise($script:winHwnd) }
  # live wallpaper: its window is topmost too and sometimes climbed over the lock (video with no clock / Face ID)
  if (-not $script:unlocking -and $vidWin -and $vidWin.IsVisible -and $vidWin.Left -eq 0 -and $winVis -and -not $recWin.IsVisible -and -not $script:dialogOpen -and $script:winHwnd -ne [IntPtr]::Zero) { [WinWindow]::Raise($script:winHwnd) }
  # take focus back from apps that pop up, but only for the first 8 s after locking (startup apps),
  # and never from screen recorders / screenshot tools, or the two fight and the screen flickers
  $grabbing = $winVis -and $script:shownAt -and ((Get-Date) - $script:shownAt).TotalSeconds -lt 8
  if ($grabbing) {
    if ($null -eq $fgProc) { $fgProc = [WinWindow]::FgProcess() }
    if ($fgProc -match '^(ScreenClippingHost|SnippingTool|ScreenSketch|obs64|obs32|ShareX|GameBar|XboxGameBar|WacOSScreenshot)$') { $grabbing = $false }
  }
  if ($winVis -and -not $script:unlocking -and $grabbing -and -not $script:dialogOpen -and (& $f Custom).Visibility -ne 'Visible') {
    if ($script:winHwnd -ne [IntPtr]::Zero) { [WinWindow]::ForceFocus($script:winHwnd) }
    if (-not $pw.IsKeyboardFocused) { [void]$pw.Focus() }
  }
})
[WinWindow]::WacNotch($false)   # our notch replaces WacOS's
$keyTimer.Start()
# ---------- Screen recording (Ctrl+Alt+R) with an iPhone-style indicator on the notch ----------
# Desktop Duplication capture + GPU encoding (NVENC), so it barely uses the CPU. Videos go to
# Videos\Recordings. While recording, a notch pill shows a pulsing red dot and a timer; click it to stop.
[xml]$recXaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        WindowStyle="None" AllowsTransparency="True" Background="Transparent" Topmost="True"
        ShowInTaskbar="False" ShowActivated="False" ResizeMode="NoResize">
  <Grid><Border Name="RecPill" Background="Black" HorizontalAlignment="Center" VerticalAlignment="Top" Cursor="Hand">
    <Grid Name="RecGrid">
      <Ellipse Name="RecDot" Fill="#FF3B30" HorizontalAlignment="Left" VerticalAlignment="Center"/>
      <TextBlock Name="RecTime" Text="0:00" Foreground="White" FontWeight="SemiBold"
                 FontFamily="SF Pro Text, Segoe UI" HorizontalAlignment="Right" VerticalAlignment="Center"/>
      <TextBlock Name="RecSaved" Text="Saved" Foreground="#34C759" FontWeight="SemiBold" Opacity="0"
                 FontFamily="SF Pro Text, Segoe UI" HorizontalAlignment="Right" VerticalAlignment="Center"/>
      <Ellipse Name="RecPriv" HorizontalAlignment="Right" VerticalAlignment="Center" Visibility="Collapsed" IsHitTestVisible="False"/>
    </Grid>
  </Border></Grid>
</Window>
'@
$recWin =[Windows.Markup.XamlReader]::Load((New-Object System.Xml.XmlNodeReader $recXaml))
$rf = New-XamlLookup $recWin
$recPill = & $rf RecPill; Add-NotchEars $recPill; Set-Squircle $recPill -Clip
# The pill is wider than the WacOS notch and the dot / timer sit in the "ears" on either side, outside
# the area the WacOS notch covers, so they stay visible even if that notch pops in front for a moment.
$recW = $islW + 2 * ($islH * 1.45)   # ears wide enough for the dot (left) and "0:00" (right) with even margins, both outside the notch
$ear = ($recW - $islW) / 2
$recWin.Width = $recW * 1.1 + 8 + $islH; $recWin.Height = $islH * 1.4; $recWin.Top = $islGap; $recWin.Left = ($W - $recWin.Width) / 2   # room for the spring overshoot
$recPill.Width = $islW; $recPill.Height = $islH; $r2 = Get-PillR $islH ($islH * 0.35); $recPill.CornerRadius = New-PillCR $r2   # numbers, not text: "13.2" breaks with comma-decimal locales
(& $rf RecGrid).Margin = '0'
$dotD = $islH * 0.3
(& $rf RecDot).Width = $dotD; (& $rf RecDot).Height = $dotD; (& $rf RecDot).Margin = "$([int](($ear - $dotD) / 2)),0,0,0"
foreach ($n in 'RecTime', 'RecSaved') { (& $rf $n).FontSize = $islH * 0.36; (& $rf $n).Width = $ear; (& $rf $n).TextAlignment = 'Center' }
(& $rf RecSaved).Width = [double]::NaN; (& $rf RecSaved).HorizontalAlignment = 'Center'
# the time hugs the right edge with the same margin the dot keeps on the left
$rt = & $rf RecTime; $rt.Width = [double]::NaN; $rt.TextAlignment = 'Right'; $rt.Margin = "0,0,$([int](($ear - $dotD) / 2 - $islH * 0.05)),0"   # stays inside the ear: the notch would cover anything further in   # "Saved" sits in a compact, notch-sized pill
$recWin.Focusable = $false   # ShowActivated=False already keeps focus where it is
$recPill.Add_MouseLeftButtonUp({ Stop-Rec })

$recClock = New-Object Windows.Threading.DispatcherTimer
$recClock.Interval = [TimeSpan]::FromMilliseconds(250)
$recClock.Add_Tick({
  if (-not $script:rec) { return }
  $s = [int]((Get-Date) - $script:recStart).TotalSeconds
  (& $rf RecTime).Text = '{0}:{1:00}' -f [math]::Floor($s / 60), ($s % 60)
  # while the lock screen (or its unlock animation) is up, the pill steps aside instead of fighting
  # the lock notch for the top spot; recording carries on and the pill returns once the lock is gone
  if ($win.IsVisible -and -not $script:recBack) { if ($recWin.IsVisible -and -not $script:recShrink) { $recWin.Hide() }; return }
  if ($script:activity.Ball) { return }   # a live activity is showing with recording as its ball
  if (-not $recWin.IsVisible) {
    $recWin.Show()   # back after the lock screen: spring out of the notch again instead of popping in
    $recPill.BeginAnimation([Windows.FrameworkElement]::WidthProperty, (New-Keys @(@(0,$islW), @(650,$recW,(New-Object Spring)))))
  }
  [WinWindow]::Raise((New-Object Windows.Interop.WindowInteropHelper $recWin).Handle)   # stay above the WacOS notch
  if ($script:rec.HasExited) { Write-Log 'recording stopped unexpectedly'; Hide-RecPill }
})

# Start-Rec: starts an ffmpeg screen recording (ddagrab capture + h264_nvenc, fragmented MP4) into
# Videos\Recordings and shows the red-dot timer pill in the notch. Needs ffmpeg on PATH.
function Start-Rec {
  $ff = (Get-Command ffmpeg -ErrorAction SilentlyContinue).Source
  if (-not $ff) { Write-Log 'recording: ffmpeg not found'; return }
  if ($script:recDone -and -not $script:recDone.P.HasExited) { return }   # previous video still being saved
  if ($script:recHideTimer) { $script:recHideTimer.Stop() }   # don't let a pending "Saved" close hide the new pill
  $dir = Join-Path ([Environment]::GetFolderPath('MyVideos')) 'Recordings'
  New-Item -ItemType Directory -Force $dir | Out-Null
  $script:recFile = Join-Path $dir ('Screen Recording {0:yyyy-MM-dd} at {0:HH.mm.ss}.mp4' -f (Get-Date))
  $psi = New-Object Diagnostics.ProcessStartInfo $ff, ("-loglevel error -nostats -y -f lavfi -i `"ddagrab=framerate=60,hwdownload,format=bgra`" " +
         "-c:v h264_nvenc -preset p4 -cq 21 -pix_fmt yuv420p -rc-lookahead 0 -bf 0 -surfaces 4 -delay 0 -movflags +frag_keyframe+empty_moov -frag_duration 1000000 `"$script:recFile`"")
  $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true; $psi.RedirectStandardInput = $true
  $script:rec = [Diagnostics.Process]::Start($psi)
  $script:recStart = Get-Date
  Write-Log "recording started: $script:recFile"
  # pill pops out of the notch: spring wider, dot pulses
  $pop = New-Object SpringPop; $soft = New-Object Windows.Media.Animation.SineEase; $soft.EasingMode = 'EaseInOut'
  $out = New-Object SpringSettle
  $OP = [Windows.UIElement]::OpacityProperty
  (& $rf RecTime).Text = '0:00'
  (& $rf RecSaved).BeginAnimation($OP, $null); (& $rf RecSaved).Opacity = 0
  $recPill.BeginAnimation($OP, $null); $recPill.Opacity = 1
  $recWin.Show()
  # Dynamic-Island pop: springs out of the notch with a little overshoot, a touch taller, and the
  # dot / timer fade in as the ears open (not before)
  $recPill.BeginAnimation([Windows.FrameworkElement]::WidthProperty, (New-Keys @(@(0,$islW), @(650,$recW,$pop))))
  $recPill.BeginAnimation([Windows.FrameworkElement]::HeightProperty, (New-Keys @(@(0,$islH), @(180,($islH * 1.12),$out), @(600,$islH,$pop))))
  (& $rf RecTime).BeginAnimation($OP, (New-Keys @(@(0,0), @(150,0), @(350,1,$out))))
  $pulse = New-Keys @(@(0,0), @(150,0), @(350,1,$out), @(1050,0.35,$soft), @(1750,1,$soft))
  $pulse.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever
  (& $rf RecDot).BeginAnimation($OP, $pulse)
  $recClock.Start()
  if ($script:activity.Open -and ($script:activity.Kind -eq 'media' -or $script:activity.Kind -like 'ai-work-*' -or $script:activity.Kind -eq 'prog') -and -not $script:pinned) {
    # the now-playing pill turns into the recording pill (same spot), then now playing pops out as its ball
    $recWin.Hide(); $script:activity.Ball = $true; Close-Activity }
  elseif ($script:activity.Open) { $script:activity.Ball = $true; $recWin.Hide(); Set-ActGroup $script:activity.W }   # a flash is showing: recording rides beside it
  $rr = New-Object Windows.Threading.DispatcherTimer; $rr.Interval = [TimeSpan]::FromMilliseconds(900); $rr.Add_Tick({ $this.Stop(); Refresh-Ongoing }); $rr.Start()
}
function Hide-RecPill([int]$hold = 0) {
  if ($win.IsVisible -and -not $script:unlocking) { Retract-Ball }
  if ($script:nPersist) { $script:nPersist = $null; Hide-NotifBall }
  $script:rec = $null; $recClock.Stop()
  $spring = New-Object Spring
  $out = New-Object SpringSettle
  $OP = [Windows.UIElement]::OpacityProperty
  # tuck back into the notch: content fades first, then the black pill springs shut (it is black on the
  # black WacOS notch, so it only fades once it is closed - that is what makes it read as a spring)
  (& $rf RecSaved).BeginAnimation($OP, (New-Keys @(@(0,(& $rf RecSaved).Opacity), @($hold,(& $rf RecSaved).Opacity), @(($hold + 150),0,$out))))
  $recPill.BeginAnimation([Windows.FrameworkElement]::WidthProperty, (New-Keys @(@(0,$recPill.ActualWidth), @(($hold + 80),$recPill.ActualWidth), @(($hold + 600),$islW,$spring))))
  $recPill.BeginAnimation([Windows.FrameworkElement]::HeightProperty, (New-Keys @(@(0,$recPill.ActualHeight), @(($hold + 80),$recPill.ActualHeight), @(($hold + 550),$islH,$spring))))
  $fadeOut = New-Keys @(@(0,1), @(($hold + 520),1), @(($hold + 650),0,$out))
  $fadeOut.Add_Completed({ if (-not $script:rec) { $recWin.Hide(); Refresh-Ongoing } })
  $recPill.BeginAnimation($OP, $fadeOut)
}
# Stop-Rec: asks ffmpeg to finish by sending 'q' (a killed recording is unplayable). A timer checks
# the save instead of waiting here, so the UI thread never freezes; ffmpeg is killed after 6 s.
function Stop-Rec {
  if (-not $script:rec) { return }
  # "q" makes ffmpeg finish the file properly (a killed recording would be unplayable). Don't wait for it
  # here: waiting froze the UI thread, so the save animation stuttered. A timer checks it finished instead.
  $p = $script:rec
  try { $p.StandardInput.Write('q'); $p.StandardInput.Flush() } catch { Write-Log "recording: could not tell ffmpeg to stop: $_" }
  $script:recDone = @{ P = $p; File = $script:recFile; Until = (Get-Date).AddSeconds(6) }
  if (-not $script:recWatch) {
    $script:recWatch = New-Object Windows.Threading.DispatcherTimer
    $script:recWatch.Interval = [TimeSpan]::FromMilliseconds(300)
    $script:recWatch.Add_Tick({
      $d = $script:recDone
      if ($d.P.HasExited) { Write-Log "recording saved: $($d.File)" }
      elseif ((Get-Date) -gt $d.Until) { $d.P.Kill(); Write-Log "recording: ffmpeg had to be killed: $($d.File)" }
      else { return }
      $script:recWatch.Stop()
    })
  }
  $script:recWatch.Start()
  # dot and timer give way to a green "Saved" with a small iPhone-style bump, then the pill tucks away
  $pop = New-Object SpringPop; $out = New-Object SpringSettle
  $OP = [Windows.UIElement]::OpacityProperty
  (& $rf RecDot).BeginAnimation($OP, (New-Anim (& $rf RecDot).Opacity 0 150 0 $out))
  (& $rf RecTime).BeginAnimation($OP, (New-Anim (& $rf RecTime).Opacity 0 150 0 $out))
  (& $rf RecSaved).BeginAnimation($OP, (New-Keys @(@(0,0), @(100,0), @(300,1,$out))))
  $sp = New-Object Spring
  $recPill.BeginAnimation([Windows.FrameworkElement]::WidthProperty, (New-Keys @(@(0,$recPill.ActualWidth), @(500,($islWA * 1.05),$sp))))
  $recPill.BeginAnimation([Windows.FrameworkElement]::HeightProperty, (New-Keys @(@(0,$islH), @(160,($islH * 1.06),$out), @(500,$islH,$sp))))
  # Hide-RecPill reads the pill's current size, so start it after the bump has settled
  $script:recHideTimer = New-Object Windows.Threading.DispatcherTimer
  $script:recHideTimer.Interval = [TimeSpan]::FromMilliseconds(550)
  $script:recHideTimer.Add_Tick({ $script:recHideTimer.Stop(); Hide-RecPill 350 })
  $script:recHideTimer.Start()
  $script:rec = $null; $recClock.Stop()
  # recording was riding as the red ball beside another live activity: the ball shrinks away and the group re-centres
  if ($script:activity.Ball) {
    $script:activity.Ball = $false; $in = New-Object Windows.Media.Animation.CubicEase; $in.EasingMode = 'EaseIn'
    foreach ($p in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) { (& $af ActBallScale).BeginAnimation($p, (New-Keys @(@(0,1), @(260,0.3,$in)))) }
    (& $af ActBall).BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Keys @(@(0,1), @(200,1), @(260,0))))
    $t = New-Object Windows.Threading.DispatcherTimer; $t.Interval = [TimeSpan]::FromMilliseconds(280)
    $t.Add_Tick({ $this.Stop(); if (-not $script:activity.Ball) { $b = & $af ActBall; $b.Visibility = 'Collapsed'; $b.BeginAnimation([Windows.UIElement]::OpacityProperty, $null); $b.Opacity = 1 } }); $t.Start()
    if ($script:activity.Open -and $script:activity.W) { Set-ActGroup $script:activity.W }
  }
}

# Charger watch: plugged in -> WacOS / Wallpaper Engine / this lock screen prefer the NVIDIA GPU,
# on battery -> the AMD Radeon (saves battery). Windows applies it the next time each app starts.
Add-Type -AssemblyName System.Windows.Forms
$gpuKey = 'HKCU:\Software\Microsoft\DirectX\UserGpuPreferences'
$powerCheck = {
  $ps = [Windows.Forms.SystemInformation]::PowerStatus
  $ac = $ps.PowerLineStatus -eq 'Online'; $pct = [int][math]::Round($ps.BatteryLifePercent * 100)
  if ($ac -or $null -eq $script:lowWarned) { $script:lowWarned = @{} }   # (an empty @{} is falsy: test for null)
  elseif (Get-Command Show-Battery -ErrorAction SilentlyContinue) {
    foreach ($lv in 10, 20) { if ($pct -le $lv -and -not $script:lowWarned["$lv"]) { $script:lowWarned["$lv"] = $true; $script:lowWarned['20'] = $true; Show-Battery 'low' $pct; break } }
  }
  if ($ac -eq $script:onAc) { return }
  $script:onAc = $ac
  if ($null -ne $script:hadAc -and (Get-Command Show-Battery -ErrorAction SilentlyContinue)) { Show-Battery $(if ($ac) { 'charging' } else { 'battery' }) $pct }
  $pref = if ($ac) { 'GpuPreference=2;' } else { 'GpuPreference=1;' }   # 2 = high performance, 1 = power saving
  # the app list is rebuilt each time, so newly installed WacOS apps are covered too
  # WacOS has lived in both folders (it moved from WacOS-Rust to WacOS in an update)
  $apps = @(Get-ChildItem "$env:LOCALAPPDATA\Programs\WacOS\bin\*.exe", "$env:LOCALAPPDATA\Programs\WacOS-Rust\bin\*.exe" -ErrorAction SilentlyContinue | ForEach-Object FullName)
  $apps += (Get-Process wallpaper64 -ErrorAction SilentlyContinue | Select-Object -First 1).Path
  $apps += "$env:WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe"
  $apps = @($apps | Where-Object { $_ } | Select-Object -Unique)
  if (-not (Test-Path $gpuKey)) { New-Item $gpuKey -Force | Out-Null }
  foreach ($a in $apps) { Set-ItemProperty $gpuKey -Name $a -Value $pref }
  Write-Log "power: $(if ($ac) {'plugged in -> NVIDIA'} else {'battery -> AMD'}) ($($apps.Count) apps)"
  # just unplugged (not the first check at startup): restart the WacOS shell (Dock, menu bar, notch,
  # title bars) and Wallpaper Engine so they move to the AMD now. Apps that may hold unsaved work
  # (Notes, TextEdit, ...) are left alone and switch the next time they open.
  if (-not $ac -and $null -ne $script:hadAc) {
    $wp = (Get-Process wallpaper64 -ErrorAction SilentlyContinue | Select-Object -First 1).Path
    Get-Process WacOSShell, WacOSTitleBars, WacOSTroca, wallpaper64 -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Milliseconds 800
    schtasks /run /tn WacOS | Out-Null      # WacOS's own startup task brings the shell back
    if ($wp) { Start-Process $wp }
    Write-Log 'power: restarted WacOS shell + Wallpaper Engine on AMD'
  }
  $script:hadAc = $ac
}
# first check once the lock is on screen (dozens of registry writes would otherwise delay it)
$null = $win.Dispatcher.BeginInvoke([Action]{ & $powerCheck }, [Windows.Threading.DispatcherPriority]::ApplicationIdle)
$powerTimer = New-Object Windows.Threading.DispatcherTimer
$powerTimer.Interval = [TimeSpan]::FromSeconds(10); $powerTimer.Add_Tick($powerCheck); $powerTimer.Start()
try { [Microsoft.Win32.SystemEvents]::add_PowerModeChanged({ $win.Dispatcher.BeginInvoke([Action]{ & $powerCheck }) | Out-Null }) } catch { }

$win.Add_ContentRendered({
  Write-Log "lock on screen $([int]((Get-Date) - (Get-Process -Id $PID).StartTime).TotalMilliseconds) ms after start ($($script:phases -join ', '), painted $($script:sw.ElapsedMilliseconds))"
})
Mark 'show'
# no lock at logon (it showed late, after the desktop); only Win+L and waking from sleep lock.
# Self-tests still start locked.
# ---------- Live activities: the notch opens into a pill (volume, brightness, copied, now playing...) ----------
# One pill in its own click-through window. Show-Activity springs it open from the notch (or from the
# recording notch, which then becomes a red ball beside it, centred as a pair), the same kind updates in
# place with a little bump, a new kind morphs to its size, and it springs shut after $hold ms.
[xml]$actXaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        WindowStyle="None" AllowsTransparency="True" Background="Transparent" Topmost="True"
        ShowInTaskbar="False" ShowActivated="False" ResizeMode="NoResize">
  <Grid>
    <Grid Name="ActBall" HorizontalAlignment="Center" VerticalAlignment="Top" Visibility="Collapsed" RenderTransformOrigin="0.5,0.5">
      <Grid.RenderTransform><TransformGroup><ScaleTransform x:Name="ActBallScale"/><TranslateTransform x:Name="ActBallMove"/></TransformGroup></Grid.RenderTransform>
      <Ellipse Fill="Black"/>
      <Ellipse Name="ActBallDot" Fill="#FF3B30" HorizontalAlignment="Center" VerticalAlignment="Center"/>
    </Grid>
    <Border Name="ActPill" Background="Black" HorizontalAlignment="Center" VerticalAlignment="Top" ClipToBounds="True">
      <Border.RenderTransform><TranslateTransform x:Name="ActPillMove"/></Border.RenderTransform>
      <Grid><Grid Name="ActBody" Opacity="0"/><Ellipse Name="PrivDot" HorizontalAlignment="Right" VerticalAlignment="Top" Visibility="Collapsed" IsHitTestVisible="False" RenderTransformOrigin="0.5,0.5"><Ellipse.RenderTransform><ScaleTransform/></Ellipse.RenderTransform></Ellipse></Grid>
    </Border>
    <!-- side ball (notification app icon) with its liquid neck (neck under the ball, over the pill) -->
    <Canvas IsHitTestVisible="False"><Path Name="NGoo" Fill="Black"/><Path Name="LGoo" Fill="Black"/><Path Name="RGoo" Fill="Black"/><Path Name="L2Goo" Fill="Black"/><Path Name="MGoo" Fill="Black"/></Canvas>
    <!-- mic / camera in use while the pill is open: the dot leaves the pill as its own small ball (MacBook Pro) -->
    <Grid Name="MicBall" HorizontalAlignment="Center" VerticalAlignment="Top" Visibility="Collapsed" IsHitTestVisible="False" RenderTransformOrigin="0.5,0.5">
      <Grid.RenderTransform><TransformGroup><ScaleTransform x:Name="MicBallScale"/><TranslateTransform x:Name="MicBallMove"/></TransformGroup></Grid.RenderTransform>
      <Ellipse Fill="Black"/>
      <Ellipse Name="MicBallDot" HorizontalAlignment="Center" VerticalAlignment="Center"/>
    </Grid>
    <!-- left side ball (an ongoing activity such as Quick Share): above its neck so the icon is never covered -->
    <Grid Name="ActBallL" HorizontalAlignment="Center" VerticalAlignment="Top" Visibility="Collapsed" RenderTransformOrigin="0.5,0.5">
      <Grid.RenderTransform><TransformGroup><ScaleTransform x:Name="ActBallLScale"/><TranslateTransform x:Name="ActBallLMove"/></TransformGroup></Grid.RenderTransform>
      <Ellipse Fill="Black"/>
      <Image Name="ActBallLIcon" HorizontalAlignment="Center" VerticalAlignment="Center" RenderOptions.BitmapScalingMode="HighQuality"/>
    </Grid>
    <!-- second side ball: a third live activity (e.g. AI + timer + music), on the right of the pill -->
    <Grid Name="ActBallL2" HorizontalAlignment="Center" VerticalAlignment="Top" Visibility="Collapsed" RenderTransformOrigin="0.5,0.5">
      <Grid.RenderTransform><TransformGroup><ScaleTransform x:Name="ActBallL2Scale"/><TranslateTransform x:Name="ActBallL2Move"/></TransformGroup></Grid.RenderTransform>
      <Ellipse Fill="Black"/>
      <Image Name="ActBallL2Icon" HorizontalAlignment="Center" VerticalAlignment="Center" RenderOptions.BitmapScalingMode="HighQuality"/>
    </Grid>
    <Grid Name="NBall" HorizontalAlignment="Center" VerticalAlignment="Top" Visibility="Collapsed" RenderTransformOrigin="0.5,0.5">
      <Grid.RenderTransform><TransformGroup><ScaleTransform x:Name="NBallScale"/><TranslateTransform x:Name="NBallMove"/></TransformGroup></Grid.RenderTransform>
      <Ellipse Fill="Black"/>
      <Image Name="NIcon" HorizontalAlignment="Center" VerticalAlignment="Center" Opacity="0" RenderOptions.BitmapScalingMode="HighQuality">
        <Image.RenderTransform><ScaleTransform x:Name="NIconScale"/></Image.RenderTransform>
      </Image>
    </Grid>
  </Grid>
</Window>
'@
$actWin = [Windows.Markup.XamlReader]::Load((New-Object System.Xml.XmlNodeReader $actXaml))
$af = New-XamlLookup $actWin
$actPill = & $af ActPill; $actBody = & $af ActBody
$actWin.Width = $W * 0.5; $actWin.Height = $islH * 7.5; $actWin.Top = $islGap; $actWin.Left = ($W - $actWin.Width) / 2
$actPill.Width = $islW; $actPill.Height = $islH
(& $af ActBall).Width = $ballD; (& $af ActBall).Height = $ballD; (& $af ActBall).Margin = New-Object Windows.Thickness 0, $ballTop, 0, 0
(& $af ActBallDot).Width = $islH * 0.3; (& $af ActBallDot).Height = $islH * 0.3
(& $af ActBallL).Width = $ballD; (& $af ActBallL).Height = $ballD; (& $af ActBallL).Margin = New-Object Windows.Thickness 0, $ballTop, 0, 0
(& $af ActBallLIcon).Width = $ballD * 0.78; (& $af ActBallLIcon).Height = $ballD * 0.78
(& $af ActBallL2).Width = $ballD; (& $af ActBallL2).Height = $ballD; (& $af ActBallL2).Margin = New-Object Windows.Thickness 0, $ballTop, 0, 0
$bi78 = $ballD * 0.78; (& $af ActBallLIcon).Clip = New-Object Windows.Media.RectangleGeometry (New-Object Windows.Rect 0, 0, $bi78, $bi78), ($bi78 * 0.3), ($bi78 * 0.3)   # a square cover reads as a rounded tile inside the ball
# square top like the notch; the bottom corners grow rounder as the pill gets taller
$actPill.Add_SizeChanged({ $r = Get-PillR $actPill.ActualHeight ([math]::Min($actPill.ActualHeight * 0.42, $islH * 0.95)); $actPill.CornerRadius = New-PillCR $r
  if ($script:nOn -and -not ($script:rec -and $recWin.IsVisible) -and $script:nShownAt -and ((Get-Date) - $script:nShownAt).TotalMilliseconds -gt 650) {
    $nm = & $af NBallMove; $nm.BeginAnimation([Windows.Media.TranslateTransform]::XProperty, $null); $nm.X = $actPill.ActualWidth / 2 + (& $af ActPillMove).X + $ballGap + $ballD / 2 } })
Add-NotchEars $actPill; Set-Squircle $actPill -Clip
$actWin.Add_SourceInitialized({ [WinWindow]::NoActivate((New-Object Windows.Interop.WindowInteropHelper $actWin).Handle) })
$script:activity.Open = $false; $script:activity.Kind = ''; $script:activity.Ball = $false; $script:activity.Shown = $false
# the window stays shown (empty and click-through): a freshly shown window misses its first frames
# FakeLock draws the notch itself when idle (WacOS's notch stays hidden): no hand-back, so it never goes missing
function Set-IdleNotch {
  foreach ($dp in [Windows.FrameworkElement]::WidthProperty, [Windows.FrameworkElement]::HeightProperty, [Windows.UIElement]::OpacityProperty) { $actPill.BeginAnimation($dp, $null) }
  (& $af ActPillMove).BeginAnimation([Windows.Media.TranslateTransform]::XProperty, $null); (& $af ActPillMove).X = 0
  $actPill.Width = $islW; $actPill.Height = $islH; $actPill.Opacity = 1; $actBody.Children.Clear()
}
Set-IdleNotch; $actWin.Show()
$actTimer = New-Object Windows.Threading.DispatcherTimer
$actTimer.Add_Tick({ $actTimer.Stop()
  if ($script:nTick -and (Test-AgentDone) -and -not $win.IsVisible) { Hide-NotifBall
    $rt = New-Object Windows.Threading.DispatcherTimer; $rt.Interval = [TimeSpan]::FromMilliseconds(560); $rt.Add_Tick({ $this.Stop(); if (-not $win.IsVisible) { Show-AgentDone $script:aiAn -Resume } }); $rt.Start(); return }
  # a flash over something still running: morph straight back to it (crossfade), no empty notch in between
  $o = @(Update-OngoingOrder)
  if ($o.Count -and $o[0] -ne 'rec' -and -not $win.IsVisible -and -not $script:fsHidden) {
    if ($o[0] -eq 'ai') { Show-AgentWorking (Get-WorkingAgent) } elseif ($o[0] -eq 'prog') { Show-Progress } elseif ($o[0] -eq 'timer') { Show-Timer } else { Show-Media $script:media.Icon }
    return
  }
  Close-Activity })
function Set-ActPair([double]$x, [int]$ms, $ease) {
  $x = 0   # the notch never shifts off centre for a side ball
  $XP = [Windows.Media.TranslateTransform]::XProperty
  (& $af ActPillMove).BeginAnimation($XP, (New-Anim (& $af ActPillMove).X $x $ms 0 $ease))
}
# $fill builds the content into $actBody (only when the kind changes); callers keep refs to update later
function Set-ActGroup([double]$w) {
  $XP = [Windows.Media.TranslateTransform]::XProperty; $kind = $script:activity.Kind
  # several live activities (iPhone 18 style): the flash takes the centre, recording rides on the right,
  # now playing on the left, and the whole group stays centred
  $sp2 = New-Object Spring
  $centreK = if ($kind -in 'media', 'media-x') { 'media' } elseif ($kind -like 'ai-work-*') { 'ai' } elseif ($kind -in 'prog', 'prog-x') { 'prog' } elseif ($kind -in 'timer', 'timer-x') { 'timer' } else { '' }   # expanded views own their activity: no copy of it as a side ball
  $others = @(Update-OngoingOrder | Where-Object { $_ -ne 'rec' -and $_ -ne $centreK })
  # a big view (player, big timer, progress detail) is one island: every side ball merges into it (iPhone)
  if ($kind -in 'media-x', 'timer-x', 'prog-x', 'ai-fin-x', 'ai-usage') { $others = @() }
  if (Test-Transient $kind) { $others = @() }   # a short HUD: every live activity folds into the notch until it's gone
  $leftK = $others | Select-Object -First 1
  $leftImg = if ($leftK) { Get-OngoingImage $leftK } else { $null }
  $left = $null -ne $leftImg; $script:leftKind = $leftK
  $step = ($ballGap + $ballD) / 2
  $pair = 0   # the notch stays centred: side balls sit at the same gap on both sides
  $out2 = $w / 2 + $ballGap + $ballD / 2
  if ($script:activity.Ball) {
    $b = & $af ActBall; $b.Visibility = 'Visible'
    (& $af ActBallMove).BeginAnimation($XP, (New-Keys @(@(0,(& $af ActBallMove).X), @(80,(& $af ActBallMove).X), @(620,($out2 + $pair),$sp2))))
    foreach ($p in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) {
      (& $af ActBallScale).BeginAnimation($p, (New-Keys @(@(0,(& $af ActBallScale).ScaleX), @(80,(& $af ActBallScale).ScaleX), @(540,1,$sp2)))) }
  }
  if ($left) {
    Set-BallIcon (& $af ActBallLIcon) $leftK $leftImg
    Set-LBall (-$out2 + $pair) $true; $script:activity.Left = $true   # liquid physics (Step-LBall): buds out, travels, settles
  } elseif ($script:activity.Left) {
    Set-LBall 0 $false; $script:activity.Left = $false                 # reaches back into the pill and merges
  }
  # a third live activity: its own ball on the right, mirroring the left one (outside the recording ball if that's out)
  $l2K = if ($left -and $others.Count -gt 1) { $others[1] } else { $null }
  $l2Img = if ($l2K) { Get-OngoingImage $l2K } else { $null }
  Set-LBall2 $l2K $l2Img ($out2 + $(if ($script:activity.Ball) { $ballD + $ballGap * 0.6 } else { 0 }))
  Set-ActPair $pair 560 $sp2
  Update-MicBall
}
# Set-BallIcon image kind source: an album cover fills the ball as a circle; an app icon keeps its own shape.
# Every icon is cut to a circle concentric with the ball, so the black margin round it is even.
function Set-BallIcon($li, [string]$k, $img) {
  $li.Source = $img; $isCover = $k -eq 'media' -and $script:media.Cover; if ($isCover) { $li.Source = $script:media.Cover }
  $sz = $ballD * $(if ($isCover) { 0.84 } else { 0.78 }); $li.Width = $sz; $li.Height = $sz; $li.Stretch = $(if ($isCover) { 'UniformToFill' } else { 'Uniform' })
  $li.Clip = New-Object Windows.Media.EllipseGeometry (New-Object Windows.Point ($sz / 2), ($sz / 2)), ($sz / 2), ($sz / 2)
}
# Set-LBall2 kind image x: the second side ball springs out from behind the first ball (or tucks back in and hides)
function Set-LBall2([string]$k, $img, [double]$x) {
  $b = & $af ActBallL2; $mv = & $af ActBallL2Move; $sc = & $af ActBallL2Scale
  $XP = [Windows.Media.TranslateTransform]::XProperty; $SX = [Windows.Media.ScaleTransform]::ScaleXProperty; $SY = [Windows.Media.ScaleTransform]::ScaleYProperty
  $sp = New-Object Spring; $in = New-Object Windows.Media.Animation.CubicEase; $in.EasingMode = 'EaseIn'
  if ($k -and $img) {
    Set-BallIcon (& $af ActBallL2Icon) $k $img
    $from = if ($b.Visibility -eq 'Visible') { $mv.X } else { $x - [math]::Sign($x) * $ballD * 0.9 }   # buds out of the pill's edge
    $s0 = if ($b.Visibility -eq 'Visible') { $sc.ScaleX } else { 0.4 }
    $b.BeginAnimation([Windows.UIElement]::OpacityProperty, $null); $b.Opacity = 1; $b.Visibility = 'Visible'; $script:l2Kind = $k
    $mv.BeginAnimation($XP, (New-Keys @(@(0,$from), @(120,$from), @(680,$x,$sp))))
    foreach ($p in $SX, $SY) { $sc.BeginAnimation($p, (New-Keys @(@(0,$s0), @(120,$s0), @(600,1,$sp)))) }
  } elseif ($b.Visibility -eq 'Visible') {
    $script:l2Kind = $null
    $mv.BeginAnimation($XP, (New-Keys @(@(0,$mv.X), @(260,($mv.X - [math]::Sign($mv.X) * $ballD * 0.9),$in))))   # sinks into the pill
    foreach ($p in $SX, $SY) { $sc.BeginAnimation($p, (New-Keys @(@(0,$sc.ScaleX), @(300,0.4,$in)))) }
    $b.BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Keys @(@(0,1), @(220,1), @(300,0))))
    $t = New-Object Windows.Threading.DispatcherTimer; $t.Interval = [TimeSpan]::FromMilliseconds(320)
    $t.Add_Tick({ $this.Stop(); if (-not $script:l2Kind) { (& $af ActBallL2).Visibility = 'Collapsed' } }); $t.Start()
  }
}
# Show-Activity kind w h {fill} [hold] [data]: the shared Dynamic-Island pop-out. Springs the notch pill to
# w x h, runs {fill} to draw its content, and closes it after <hold> ms (0 = stays open, for
# ongoing things). Every notch activity (media, battery, language, progress, AI agents...) uses it.
# Does nothing while the lock screen is up, because the lock owns the notch.
# short-lived HUDs (volume, brightness, Fn+R / Fn+Q / Fn+Space, clipboard, screenshot): live activities step aside for them
function Test-Transient([string]$k) { $k -in 'volume', 'brightness' -or $k -like 'rr-*' -or $k -like 'pmode-*' -or $k -like 'kbl-[0-9]*' -or $k -like 'copy-*' }
function Show-Activity([string]$kind, [double]$w, [double]$h, [scriptblock]$fill, [int]$hold = 1800, $data = $null) {
  if ($win.IsVisible) { return }   # the lock screen owns the notch
  # short HUDs (volume, brightness, Fn keys, copied) open big like the MacBook's, then shrink back after 3 s
  # volume / brightness copy the MacBook HUD: a short, tall pill (~3.3:1); other HUDs just grow taller
  if ($isIsland -and $kind -in 'volume', 'brightness') { $h = $islH * 1.6; $w = $h * 3.4; $hold = 3000 }
  # Fn+Space / Fn+Q / Fn+R and the lock keys: same size as the lock screen's Face ID card ($cardW x $cardH)
  elseif ($isIsland -and ($kind -like 'kbl-[0-9]*' -or $kind -like 'pmode-*' -or $kind -like 'rr-*' -or $kind -match '^(caps|num|fnl|cam|mic|tpad|silent)-(on|off)$')) { $h = $cardH; $w = $cardW; $hold = 3000; if ($kind -like 'kbl-*') { $w = $cardW * 1.45 } elseif ($kind -like 'tpad-*' -or $kind -like 'silent-*') { $w = $cardW * 1.3 } }   # island only; Fn+Space (name + 6 dots) and Touchpad need more room
  elseif (Test-Transient $kind) { $h *= 1.3; $hold = 3000 }
  $script:activity.Big = [math]::Abs($h - $cardH) -lt 0.5 -and $w -ge $cardW - 0.5; $script:activity.BigW = $w   # HUD-size pill: New-ActRow balances a bigger icon and label
  if ($env:FAKELOCK_AUDIT) { $script:activity.Seen[$kind] = Get-Date }   # audit: what was shown, even if it already moved on
  $pop = New-Object SpringPop; $out = New-Object SpringSettle
  $WP = [Windows.FrameworkElement]::WidthProperty; $HP = [Windows.FrameworkElement]::HeightProperty; $OP = [Windows.UIElement]::OpacityProperty
  $XP = [Windows.Media.TranslateTransform]::XProperty
  $wasOpen = $script:activity.Open
  # anything new (a flash or a live activity) while "Done" is up: Done steps aside as the tick ball, which stays until dismissed
  $doneKinds = { param($k) $k -like 'ai-done-*' -or $k -eq 'ai-fin-x' }
  $toBall = $wasOpen -and (& $doneKinds $script:activity.Kind) -and (Test-AgentDone) -and -not (& $doneKinds $kind)
  if ($toBall) {
    $t = New-Object Windows.Threading.DispatcherTimer; $t.Interval = [TimeSpan]::FromMilliseconds(450)
    $t.Add_Tick({ $this.Stop(); if ($win.IsVisible -or -not (Test-AgentDone)) { return }; Show-NotifBall (New-TickImage) -Keep
      if ($script:nOn) { $script:nTick = $true; $nHold.Stop() } })
    $t.Start() }
  if ($wasOpen -and $script:activity.Kind -eq $kind) {
    # same thing again: a small jelly bump, keep it open (not for sliders: they update many times a second)
    if ($kind -notin 'volume', 'brightness') {
    $actPill.BeginAnimation($HP, (New-Keys @(@(0,$actPill.ActualHeight), @(90,($h * 1.06),$out), @(420,$h,$pop))))
    $actPill.BeginAnimation($WP, (New-Keys @(@(0,$actPill.ActualWidth), @(90,($w * 1.02),$out), @(420,$w,$pop))))
    }
  } else {
    # a short HUD over a live activity (or the activity coming back after it): the pill folds into the compact
    # notch first, then opens into the new one (MacBook Pro: media -> notch -> volume -> notch -> media)
    $via = $wasOpen -and $script:motion -and ((Test-Transient $kind) -ne (Test-Transient $script:activity.Kind))
    $script:activity.Kind = $kind; if ($kind -in 'media', 'media-x' -and $mpTick) { $mpTick.Start() }
    $dir = [double]$script:swipeDir; $script:swipeDir = 0; $sp3 = New-Object Spring
    $actBody.BeginAnimation($OP, $null); $actBody.Opacity = 1
    if ($wasOpen -and $actBody.Children.Count) {
      # crossfade: the old content leaves (sliding with the swipe) while the new one arrives, no blank moment
      $old = New-Object Windows.Controls.Grid; $kids = @($actBody.Children); $actBody.Children.Clear(); foreach ($k in $kids) { [void]$old.Children.Add($k) }
      $ot = New-Object Windows.Media.TranslateTransform; $old.RenderTransform = $ot; [void]$actBody.Children.Add($old)
      $old.BeginAnimation($OP, (New-Anim 1 0 140 0 $out)); if ($dir) { $ot.BeginAnimation($XP, (New-Anim 0 (-24 * $dir) 220 0 $out)) }
      $script:oldBody = $old; $rm = New-Object Windows.Threading.DispatcherTimer; $rm.Interval = [TimeSpan]::FromMilliseconds(240)
      $rm.Add_Tick({ $this.Stop(); if ($script:oldBody) { [void]$actBody.Children.Remove($script:oldBody); $script:oldBody = $null } }); $rm.Start()
    } else { $actBody.Children.Clear() }
    $nw = New-Object Windows.Controls.Grid; $nt = New-Object Windows.Media.TranslateTransform; $nw.RenderTransform = $nt; [void]$actBody.Children.Add($nw)
    if ($PSBoundParameters.ContainsKey('data')) { & $fill $nw $data } else { & $fill $nw }
    $nw.BeginAnimation($OP, (New-Keys @(@(0,0), @($(if ($via) { 330 } elseif ($wasOpen) { 40 } else { 140 }),0), @($(if ($via) { 500 } elseif ($wasOpen) { 220 } else { 320 }),1,$out))))
    if ($dir) { $nt.BeginAnimation($XP, (New-Keys @(@(0,(24 * $dir)), @(420,0,$sp3)))) }
    if (-not $wasOpen) {
      $actPill.BeginAnimation($OP, $null); $actPill.Opacity = 1
      $w0 = $islW
      if ($script:rec -and $recWin.IsVisible) {
        # the recording notch turns into this pill: same size, and it hides only once the pill is drawn on top
        $w0 = $recPill.ActualWidth; $script:activity.Ball = $true
        $ht = New-Object Windows.Threading.DispatcherTimer; $ht.Interval = [TimeSpan]::FromMilliseconds(40)
        $ht.Add_Tick({ $this.Stop(); $recWin.Hide() }); $ht.Start()
      }
      $actPill.Width = $w0; $actPill.Height = $islH; $script:activity.Shown = $true
      [WinWindow]::Raise((New-Object Windows.Interop.WindowInteropHelper $actWin).Handle)
    }
    if ($via) { $in2 = New-Object Windows.Media.Animation.CubicEase; $in2.EasingMode = 'EaseInOut'
      $actPill.BeginAnimation($WP, (New-Keys @(@(0,$actPill.ActualWidth), @(260,$islW,$in2), @(820,$w,$pop))))
      $actPill.BeginAnimation($HP, (New-Keys @(@(0,$actPill.ActualHeight), @(260,$islH,$in2), @(380,($islH + ($h - $islH) * 0.3),$out), @(820,$h,$pop)))) }
    else { $actPill.BeginAnimation($WP, (New-Keys @(@(0,$actPill.ActualWidth), @(560,$w,$pop)))) }
    # opening from the notch: height leads in two steps; morphing an open pill: straight to the new height (the two-step dipped a tall pill)
    if ($via) { }
    elseif ($wasOpen) { $actPill.BeginAnimation($HP, (New-Keys @(@(0,$actPill.ActualHeight), @(560,$h,$pop)))) }
    else { $actPill.BeginAnimation($HP, (New-Keys @(@(0,$actPill.ActualHeight), @(120,($islH + ($h - $islH) * 0.3),$out), @(560,$h,$pop)))) }
  }
  $script:activity.Open = $true
  if ($script:nOn -and $kind -ne 'media' -and -not $script:nTick) {   # the Done tick stays beside whatever comes next
    $script:nOn = $false; $nHold.Stop(); $nb = & $af NBall
    $nb.BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Anim $nb.Opacity 0 120)); $nb.Visibility = 'Collapsed'
    if ($script:nGooOn) { $nGoo.Data = $null; $script:nGooOn = $false }
  }
  $script:activity.W = $w
  if ($via -and -not (Test-Transient $kind)) {   # coming back from a HUD: side balls bud out once the pill has re-opened
    $gt = New-Object Windows.Threading.DispatcherTimer; $gt.Interval = [TimeSpan]::FromMilliseconds(320)
    $gt.Add_Tick({ $this.Stop(); if ($script:activity.Open -and -not (Test-Transient $script:activity.Kind)) { Set-ActGroup $script:activity.W } }); $gt.Start()
  } else { Set-ActGroup $w }
  $actTimer.Stop()
  if ($hold -gt 0) { $actTimer.Interval = [TimeSpan]::FromMilliseconds($hold); $actTimer.Start() }   # 0 = stays (ongoing)
}
# Close-Activity: springs the open activity pill back to the idle notch (or to the recording pill).
function Close-Activity {
  if (-not $script:activity.Open) { return }
  $spring = New-Object Spring; $in = New-Object Windows.Media.Animation.CubicEase; $in.EasingMode = 'EaseIn'
  $out = New-Object SpringSettle
  $OP = [Windows.UIElement]::OpacityProperty; $XP = [Windows.Media.TranslateTransform]::XProperty
  $actBody.BeginAnimation($OP, (New-Anim $actBody.Opacity 0 120 0 $out))
  $toW = if ($script:activity.Ball) { $recW } else { $islW }   # recording: the ball crashes back in and it becomes the recording notch
  $actPill.BeginAnimation([Windows.FrameworkElement]::WidthProperty, (New-Keys @(@(0,$actPill.ActualWidth), @(80,$actPill.ActualWidth), @(520,$toW,$spring))))
  $actPill.BeginAnimation([Windows.FrameworkElement]::HeightProperty, (New-Keys @(@(0,$actPill.ActualHeight), @(60,$actPill.ActualHeight), @(460,$islH,$spring))))
  if ($script:activity.Ball) {
    (& $af ActBallMove).BeginAnimation($XP, (New-Keys @(@(0,(& $af ActBallMove).X), @(80,((& $af ActBallMove).X + 4),$out), @(300,0,$in))))
    foreach ($p in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) {
      (& $af ActBallScale).BeginAnimation($p, (New-Keys @(@(0,1), @(300,0.6,$in)))) }
    Set-ActPair 0 380 $spring
  }
  Set-LBall2 $null $null 0; Update-MicBall -Closing
  if ($script:activity.Left) {
    Set-LBall 0 $false   # the ball is absorbed back into the closing pill
    Set-ActPair 0 380 $spring
  }
  if ($script:activity.Ball -and $script:rec) {
    # the recording pill takes over at once from the activity's size and springs to its own; dot + timer fade in early
    $recPill.BeginAnimation($OP, $null); $recPill.Opacity = 1
    $recPill.BeginAnimation([Windows.FrameworkElement]::WidthProperty, (New-Keys @(@(0,$actPill.ActualWidth), @(520,$recW,$spring))))
    $recPill.BeginAnimation([Windows.FrameworkElement]::HeightProperty, (New-Keys @(@(0,$actPill.ActualHeight), @(460,$islH,$spring))))
    (& $rf RecGrid).BeginAnimation($OP, (New-Keys @(@(0,0), @(110,0), @(240,1,$out))))
    (& $rf RecTime).BeginAnimation($OP, $null); (& $rf RecTime).Opacity = 1
    $script:recBack = $true; $recWin.Show(); [WinWindow]::Raise((New-Object Windows.Interop.WindowInteropHelper $recWin).Handle)
    $script:recEarly = $true
  }
  $script:activity.CloseT = New-Object Windows.Threading.DispatcherTimer; $script:activity.CloseT.Interval = [TimeSpan]::FromMilliseconds(540)
  $script:activity.CloseT.Add_Tick({
    $script:activity.CloseT.Stop()
    if ($script:activity.Open -and $actTimer.IsEnabled) { return }   # reopened meanwhile
    if ($script:activity.Ball -and $script:rec -and -not $script:recEarly) { Show-RecBack }    # same size and place: the real recording notch takes over
    $script:recEarly = $false
    $script:activity.Open = $false; $script:activity.Ball = $false; $script:activity.Kind = ''; Update-MicBall   # the dot sits back in the idle pill
    (& $af ActBall).Visibility = 'Collapsed'; $script:activity.Left = $false
    if (-not $script:lb.On) { (& $af ActBallL).Visibility = 'Collapsed' }   # a ball still merging finishes on its own
    $script:activity.Shown = $false; Set-IdleNotch   # back to the plain notch (under the recording pill if recording)
    Refresh-Ongoing   # an ongoing activity (now playing) flows back into the notch
    Resume-AgentDone   # nothing else took it: a waiting "Done" comes back
  })
  $script:activity.CloseT.Start()
  $script:activity.Open = $false
}
# ongoing activities: recording (its own pill) and now playing (while playing). Idle layout:
#   playing only        -> the now-playing pill stays in the notch
#   recording + playing -> recording pill in the centre, now-playing icon ball on its right
# ongoing activities in display order: the one you swiped to (pinned) first, then recording > AI working > now playing
# Update-OngoingOrder: refresh activity ordering state and return display order (recording, AI agent working, file progress,
# media playing), with the one you pinned by swiping moved to the front.
function Update-OngoingOrder {
  $wa = if (Get-Command Get-WorkingAgent -ErrorAction SilentlyContinue) { Get-WorkingAgent } else { $null }
  $all = @(); if ($script:rec) { $all += 'rec' }; if ($wa) { $all += 'ai' }; if ($script:progActive -and $script:progActive.Count) { $all += 'prog' }; if ($script:tm) { $all += 'timer' }; if ($script:media.Playing -and $script:media.Icon -and -not $script:media.Hid) { $all += 'media' }
  # newest first: whatever started last is the main pill, older ones ride as balls. A key that drops out for
  # under 10 s (next track, the agent between steps) keeps its place; a new one also ends any swipe pin.
  $now = Get-Date; if (-not $script:ongSince) { $script:ongSince = @{}; $script:ongGone = @{} }
  foreach ($k in $all) { $script:ongGone.Remove($k); if (-not $script:ongSince.ContainsKey($k)) { $script:ongSince[$k] = $now; $script:pinned = $null } }
  foreach ($k in @($script:ongSince.Keys)) { if ($all -notcontains $k) { if (-not $script:ongGone.ContainsKey($k)) { $script:ongGone[$k] = $now } elseif (($now - $script:ongGone[$k]).TotalSeconds -gt 10) { $script:ongSince.Remove($k); $script:ongGone.Remove($k) } } }
  $all = @($all | Sort-Object { $script:ongSince[$_] } -Descending)
  if ($script:pinned -and -not ($all -contains $script:pinned)) { $script:pinned = $null }   # what you picked has ended
  if ($script:pinned) { @($script:pinned) + @($all | Where-Object { $_ -ne $script:pinned }) } else { $all }
}
function Get-OngoingImage([string]$k) {
  if ($k -eq 'media') { return $script:media.Icon }
  if ($k -eq 'timer') { if (-not $script:tmImg) { $script:tmImg = New-GlyphImage ([string][char]0x23F1) $tmOrange }; return $script:tmImg }
  if ($k -eq 'prog') { $t = Get-ProgTop; if ($t) { return $t.P.Icon } }
  if ($k -eq 'ai') { $wa = Get-WorkingAgent; if ($wa) { $im = Get-AgentImage $wa.Name; if ($im) { return $im }; return (New-GlyphImage $agentLook[$wa.Name].Glyph $agentLook[$wa.Name].Color) } }
  $null
}
# Refresh-Ongoing [-Swipe]: shows the first ongoing activity from Update-OngoingOrder in the idle notch,
# or returns the notch to idle when nothing is running.
function Refresh-Ongoing([switch]$Swipe) {
  if ($win.IsVisible -or $script:fsHidden) { return }
  $order = @(Update-OngoingOrder)
  $sig = $order -join ','; $changed = $sig -ne $script:ongoingSig
  if ($script:activity.Open -and -not $Swipe -and $sig -ne $script:ongoingSig -and $script:activity.W) { $script:ongoingSig = $sig; Set-ActGroup $script:activity.W }   # something started/ended beside the open pill
  $script:ongoingSig = $sig
  $ongoingKind = $script:activity.Kind -in 'media', 'prog', 'timer' -or $script:activity.Kind -like 'ai-work-*'
  # a newer activity started while an older one is the main pill: it takes the centre, the old one becomes the ball
  $centreK = if ($script:activity.Kind -eq 'media') { 'media' } elseif ($script:activity.Kind -like 'ai-work-*') { 'ai' } else { $script:activity.Kind }
  $newMain = $script:activity.Open -and $ongoingKind -and $order.Count -and $order[0] -ne $centreK
  if ($newMain -and -not $Swipe) { $script:swipeDir = 1 }
  # a waiting "Done" makes way (as the tick ball) for an activity that started after it showed
  $newOver = $changed -and $script:activity.Kind -like 'ai-done-*' -and $order.Count -and $order[0] -ne 'rec' -and $script:doneShownAt -and $script:ongSince[$order[0]] -gt $script:doneShownAt
  if ($script:activity.Open -and -not ((($Swipe -or $newMain) -and $ongoingKind) -or $newOver)) { return }
  if ($order.Count -and $order[0] -ne 'rec') {
    # the centre is AI or now playing; recording (if any) rides as the red ball, the next one as the left ball
    if ($script:nPersist) { $script:nPersist = $null; Hide-NotifBall }
    if ($order[0] -eq 'ai') { Show-AgentWorking (Get-WorkingAgent) } elseif ($order[0] -eq 'prog') { Show-Progress } elseif ($order[0] -eq 'timer') { Show-Timer } else { Show-Media $script:media.Icon }
    return
  }
  if ($script:activity.Open -and $ongoingKind) { Close-Activity; return }   # recording back to the centre (its pill takes over)
  $wa = if (Get-Command Get-WorkingAgent -ErrorAction SilentlyContinue) { Get-WorkingAgent } else { $null }
  if ($script:rec) {
    $second = if ($order.Count -gt 1) { $order[1] } else { $null }
    $img = if ($second) { Get-OngoingImage $second } else { $null }
    if ($img) { if (-not $script:nOn) { Show-NotifBall $img -Persist } elseif ($script:nPersist -ne $img) { $script:nPersist = $img; (& $af NIcon).Source = $img } }
    elseif ($script:nPersist) { $script:nPersist = $null; Hide-NotifBall }
  } else {
    if ($script:nPersist) { $script:nPersist = $null; Hide-NotifBall }
    elseif ($wa) { Show-AgentWorking $wa }
    elseif ($script:media.Playing -and $script:media.Icon) { Show-Media $script:media.Icon }
  }
}
# ----- AI agents: Claude Code / Gemini CLI / Copilot CLI write their state ("working" / "approval" / "done") into agents\<name>.state
# from their hooks; Claude Desktop and Antigravity are picked up from their Windows notifications -----
# shared by the agent, progress and activity pills below (defined here: startup uses them before that)
$actIconFont = New-Object Windows.Media.FontFamily 'Segoe Fluent Icons, Segoe MDL2 Assets'
$actTextFont = New-Object Windows.Media.FontFamily 'SF Pro Text, Segoe UI'
function New-Brush($hex) { New-Object Windows.Media.SolidColorBrush ([Windows.Media.ColorConverter]::ConvertFromString($hex)) }
$agentDir = if ($env:FAKELOCK_AUDIT -or $env:FAKELOCK_PROMOTEST -or $env:FAKELOCK_PROMOTEST3 -or $env:FAKELOCK_PROMOTEST2 -or $env:FAKELOCK_LOCKDEMO -or $env:FAKELOCK_BALLTEST -or $env:FAKELOCK_INPUTTEST -or $env:FAKELOCK_NOTIFTEST) { Join-Path $env:TEMP 'fakelock-audit-agents' } elseif ($env:FAKELOCK_AGENTS) { $env:FAKELOCK_AGENTS } else { Join-Path $PSScriptRoot 'agents' }   # FAKELOCK_AGENTS: the folder the agents' hooks write to
New-Item -ItemType Directory -Force $agentDir | Out-Null; if ($env:FAKELOCK_AUDIT -or $env:FAKELOCK_PROMOTEST -or $env:FAKELOCK_PROMOTEST3 -or $env:FAKELOCK_PROMOTEST2 -or $env:FAKELOCK_LOCKDEMO -or $env:FAKELOCK_BALLTEST -or $env:FAKELOCK_INPUTTEST -or $env:FAKELOCK_NOTIFTEST) { Get-ChildItem $agentDir | Remove-Item -Force }
$script:agents = @{}   # name -> @{ State; Since; Seen }
$agentLook = @{
  claude      = @{ Glyph = [string][char]0x273B; Color = '#D97757'; Name = 'Claude Code' }
  gemini      = @{ Glyph = [string][char]0x2726; Color = '#8AB4F8'; Name = 'Gemini' }
  claudeapp   = @{ Glyph = [string][char]0x273B; Color = '#D97757'; Name = 'Claude' }
  antigravity = @{ Glyph = [string][char]0x25B2; Color = '#4C8DF6'; Name = 'Antigravity' }
  copilot     = @{ Glyph = [string][char]0x25C9; Color = '#A371F7'; Name = 'Copilot CLI' }
}
# a glyph drawn into a small bitmap (for the side ball, which shows images)
function New-TickImage {
  $br = New-Brush '#34C759'; $dg = New-Object Windows.Media.DrawingGroup
  $c = New-Object Windows.Media.GeometryDrawing $null, (New-Object Windows.Media.Pen $br, 1.8), (New-Object Windows.Media.EllipseGeometry (New-Object Windows.Point 12, 12), 9, 9)
  $pn = New-Object Windows.Media.Pen $br, 2; $pn.StartLineCap = 'Round'; $pn.EndLineCap = 'Round'; $pn.LineJoin = 'Round'
  $k = New-Object Windows.Media.GeometryDrawing $null, $pn, ([Windows.Media.Geometry]::Parse('M7.5,12.5 L10.8,15.8 L16.8,9'))
  [void]$dg.Children.Add($c); [void]$dg.Children.Add($k)
  $im = New-Object Windows.Media.DrawingImage $dg; $im.Freeze(); $im
}
# New-GlyphImage glyph color [size] [font] [pad]: a font glyph as a frozen bitmap (Segoe UI Symbol by default;
# the balls pass the MDL2 icon font, 40 pt, 2 px pad so the edge isn't clipped)
function New-GlyphImage([string]$glyph, [string]$color, [double]$size = 48, [Windows.Media.FontFamily]$font = $null, [int]$pad = 0) {
  if (-not $font) { $font = New-Object Windows.Media.FontFamily 'Segoe UI Symbol' }
  $t = New-Object Windows.Controls.TextBlock; $t.Text = $glyph; $t.FontSize = $size; $t.Foreground = New-Brush $color; $t.FontFamily = $font
  $t.Measure((New-Object Windows.Size 200, 200)); $t.Arrange((New-Object Windows.Rect $t.DesiredSize))
  $rt = New-Object Windows.Media.Imaging.RenderTargetBitmap ([int][math]::Ceiling($t.DesiredSize.Width) + $pad), ([int][math]::Ceiling($t.DesiredSize.Height) + $pad), 96, 96, ([Windows.Media.PixelFormats]::Pbgra32)
  $rt.Render($t); $rt.Freeze(); $rt
}
# New-IconImage glyph color: an MDL2 icon glyph sized for the activity balls
function New-IconImage([string]$glyph, [string]$color) { New-GlyphImage $glyph $color 40 $actIconFont 2 }
# Resize-Icon img: crops an icon's clear padding (square, centred) so the visible logo fills its slot
function Resize-Icon($img) {
  if (-not $img) { return $img }
  try {
      $src = New-Object Windows.Media.Imaging.FormatConvertedBitmap $img, ([Windows.Media.PixelFormats]::Pbgra32), $null, 0
      $w = $src.PixelWidth; $h = $src.PixelHeight; $px = New-Object byte[] ($w * $h * 4); $src.CopyPixels($px, $w * 4, 0)
      $x0 = $w; $y0 = $h; $x1 = -1; $y1 = -1
      for ($y = 0; $y -lt $h; $y++) { for ($x = 0; $x -lt $w; $x++) { if ($px[($y * $w + $x) * 4 + 3] -gt 40) { if ($x -lt $x0) { $x0 = $x }; if ($x -gt $x1) { $x1 = $x }; if ($y -lt $y0) { $y0 = $y }; if ($y -gt $y1) { $y1 = $y } } } }
      if ($x1 -gt $x0) { $s = [math]::Max($x1 - $x0, $y1 - $y0) + 1; $cx = [math]::Max(0, [math]::Min($w - $s, [int](($x0 + $x1 + 1 - $s) / 2))); $cy = [math]::Max(0, [math]::Min($h - $s, [int](($y0 + $y1 + 1 - $s) / 2)))
        $cb = New-Object Windows.Media.Imaging.CroppedBitmap $src, (New-Object Windows.Int32Rect $cx, $cy, $s, $s); $cb.Freeze(); return $cb }
  } catch { Write-Log "icon trim: $_" }
  $img
}
function Get-AgentImage([string]$name) {
  if ($name -notlike 'claude*') { return $null }
  # trimmed so its tile fills the round ball clip edge to edge
  if (-not $script:claudeImg) { $script:claudeImg = Resize-Icon (Get-ExeIcon 'claude') }
  $script:claudeImg
}
function New-AgentLogo([string]$name) {
  $im = Get-AgentImage $name
  if ($im) { $i = New-Object Windows.Controls.Image; $i.Source = $im; $i.Width = $islH * 0.62; $i.Height = $islH * 0.62; $i.VerticalAlignment = 'Center'
    [Windows.Media.RenderOptions]::SetBitmapScalingMode($i, 'HighQuality'); return $i }
  $lk = $agentLook[$name]; $i = New-Object Windows.Controls.TextBlock; $i.Text = $lk.Glyph; $i.FontFamily = New-Object Windows.Media.FontFamily 'Segoe UI Symbol'
  $i.FontSize = $islH * 0.5; $i.Foreground = New-Brush $lk.Color; $i.VerticalAlignment = 'Center'; $i
}
$thinkWords = 'Thinking', 'Clauding', 'Fathoming', 'Pondering', 'Brewing', 'Noodling', 'Cogitating', 'Percolating', 'Conjuring', 'Tinkering'
function Get-AgentDoing([string]$name) {
  $f = Join-Path $agentDir "$name.doing"
  if (Test-Path $f) { $t = (Get-Content $f -Raw -Encoding UTF8); if ($t) { return "$($t.Trim())..." } }
  if (-not $script:thinkWord -or ((Get-Date) - $script:thinkAt).TotalSeconds -gt 6) { $script:thinkWord = $thinkWords | Get-Random; $script:thinkAt = Get-Date }
  "$($script:thinkWord)..."
}
function Format-Elapsed($since) { $s = [int]((Get-Date) - $since).TotalSeconds; '{0}:{1:00}' -f [math]::Floor($s / 60), ($s % 60) }
# the newest agent that is working (the AI slot shows one; a badge counts the rest)
function Get-WorkingAgent {
  $w = @($script:agents.GetEnumerator() | Where-Object { $_.Value.State -eq 'working' } | Sort-Object { $_.Value.Since } -Descending)
  if ($w.Count) { @{ Name = $w[0].Key; Since = $w[0].Value.Since; Count = $w.Count } } else { $null }
}
# working: logo on the left, elapsed time on the right (orange, like the WacOS timer), a thin shimmer underneath
function Show-AgentWorking($wa) { if (-not (On 'agents')) { return };
  $script:aiWa = $wa
  Show-Activity "ai-work-$($wa.Name)" ($islWA * 1.45) $islH {
    param($b)
    $wa = $script:aiWa
    $g = New-Object Windows.Controls.Grid; $g.Margin = New-Object Windows.Thickness ($islH * 0.5), 0, ($islH * 0.5), 0
    $lg = New-AgentLogo $wa.Name; $lg.HorizontalAlignment = 'Left'
    $soft = New-Object Windows.Media.Animation.SineEase; $soft.EasingMode = 'EaseInOut'
    $pulse = New-Anim 1 0.45 700 0 $soft; $pulse.AutoReverse = $true; $pulse.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever
    $sp = New-Object Windows.Controls.StackPanel; $sp.Orientation = 'Horizontal'; $sp.HorizontalAlignment = 'Right'; $sp.VerticalAlignment = 'Center'
    if ($wa.Count -gt 1) { $bd = New-ActText "$($wa.Count)" '#FF9F0A'; $bd.FontSize = $islH * 0.26; $bd.Margin = New-Object Windows.Thickness 0, 0, ($islH * 0.2), 0; [void]$sp.Children.Add($bd) }
    $tm = New-ActText (Format-Elapsed $wa.Since) '#FF9F0A'; [void]$sp.Children.Add($tm); $script:aiTimer = $tm
    # what it's doing (agents\claude.doing, from its PreToolUse hook), or a thinking word until the first tool
    $dt = New-ActText (Get-AgentDoing $wa.Name) '#EBEBF5'; $dt.FontSize = $islH * 0.38; $dt.FontWeight = 'Medium'; $dt.TextTrimming = 'CharacterEllipsis'
    $dt.VerticalAlignment = 'Center'; $dt.Margin = New-Object Windows.Thickness ($islH * 0.9), 0, ($islH * 1.6), 0
    $dt.BeginAnimation([Windows.UIElement]::OpacityProperty, $pulse); $script:aiDoing = $dt
    [void]$g.Children.Add($dt); [void]$g.Children.Add($lg); [void]$g.Children.Add($sp); [void]$b.Children.Add($g)
  } 0
}
# approval: orange, a little taller, soft pulse; stays until the agent moves on
function Show-AgentApproval([string]$name, [string]$text = 'Needs approval', [string]$col = '#FF9F0A') { if (-not (On 'agents')) { return };
  $script:aiAn = $name; $script:aiApTxt = $text; $script:aiApCol = $col
  Show-Activity "ai-appr-$name-$col" ($islWA * 1.45) ($islH * 1.15) {
    param($b)
    $g = New-Object Windows.Controls.Grid; $g.Margin = New-Object Windows.Thickness ($islH * 0.5), 0, ($islH * 0.5), 0
    $lg = New-AgentLogo $script:aiAn; $lg.HorizontalAlignment = 'Left'
    $tx = New-ActText $script:aiApTxt $script:aiApCol; $tx.HorizontalAlignment = 'Right'; $tx.VerticalAlignment = 'Center'
    $soft = New-Object Windows.Media.Animation.SineEase; $soft.EasingMode = 'EaseInOut'
    $pl = New-Anim 1 0.55 650 0 $soft; $pl.AutoReverse = $true; $pl.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever
    $tx.BeginAnimation([Windows.UIElement]::OpacityProperty, $pl)
    [void]$g.Children.Add($lg); [void]$g.Children.Add($tx); [void]$b.Children.Add($g)
  } 0
  Start-Attention
}
# a premium chime when an agent needs you; if you're away (no input for 45 s) it calls again every 30 s,
# at most 5 more times, then stops for good
$chimePath = Join-Path $PSScriptRoot 'agents\chime.wav'
$script:chime = $null; try { if (Test-Path $chimePath) { $script:chime = New-Object System.Media.SoundPlayer $chimePath; $script:chime.Load() } } catch { Write-Log "chime.wav not loaded: $_" }
# one chime per moment: Claude Code's hook and the Claude app's own notification both report the same finish
function Play-Chime { if ($env:FAKELOCK_AUDIT) { return }
  if ($script:chimeAt -and ((Get-Date) - $script:chimeAt).TotalSeconds -lt 8) { return }; $script:chimeAt = Get-Date
  if ($script:chime) { $script:chime.Play() } else { [System.Media.SystemSounds]::Asterisk.Play() } }
$attnTimer = New-Object Windows.Threading.DispatcherTimer; $attnTimer.Interval = [TimeSpan]::FromSeconds(30)
$attnTimer.Add_Tick({
  if ($script:activity.Kind -notlike 'ai-appr-*' -or $script:attnLeft -le 0) { $attnTimer.Stop(); return }   # answered, or called enough
  if ([WinWindow]::IdleSeconds() -ge 45) { $script:attnLeft--; Write-Log "attention chime (away), $($script:attnLeft) left"; Play-Chime }
})
function Start-Attention { Play-Chime; $script:attnLeft = 5; $attnTimer.Stop(); $attnTimer.Start() }
# Test-AgentDone: a finished AI task is still waiting to be seen ("Done" stays until you dismiss it)
function Test-AgentDone { [bool]($script:doneUntil -and (Get-Date) -lt $script:doneUntil) }
# -Resume: Done comes back into the notch after something showed over it (no chime)
function Show-AgentDone([string]$name, [string]$text = 'Done', [switch]$Resume) { if (-not (On 'agents')) { return };
  $script:aiAn = $name; $script:aiTxt = $text; $script:doneShownAt = Get-Date
  Show-Activity "ai-done-$name" ($islWA * 1.27) $islH {
    param($b)
    $g = New-Object Windows.Controls.Grid; $g.Margin = New-Object Windows.Thickness ($islH * 0.5), 0, ($islH * 0.5), 0
    $lg = New-AgentLogo $script:aiAn; $lg.HorizontalAlignment = 'Left'
    $tx = New-ActText $script:aiTxt '#FFFFFF'; $tx.HorizontalAlignment = 'Right'; $tx.VerticalAlignment = 'Center'
    [void]$g.Children.Add($lg); [void]$g.Children.Add($tx); [void]$b.Children.Add($g)
  } 10000   # a 10 s flash: no waiting "Done", no tick ball (doneUntil stays unset)
  if ($Resume -or $text -ne 'Done') { return }
  $script:doneAt = Get-Date
  Play-Chime   # the chime on every finished AI task
}
# Dismiss-AgentDone: you've seen it: "Done" (or its tick ball) leaves the notch
function Dismiss-AgentDone {
  $script:doneUntil = $null; $doneClickT.Stop()
  if ($script:nTick) { Hide-NotifBall }
  if ($script:activity.Kind -like 'ai-done-*' -or $script:activity.Kind -eq 'ai-fin-x') { Close-Activity }
}
# Resume-AgentDone: a waiting "Done" comes back once the notch is free (its tick ball folds in first)
function Resume-AgentDone {
  if (-not (Test-AgentDone) -or $win.IsVisible -or $script:activity.Open) { return }
  if (-not $script:nTick) { Show-AgentDone $script:aiAn -Resume; return }
  Hide-NotifBall
  $rt = New-Object Windows.Threading.DispatcherTimer; $rt.Interval = [TimeSpan]::FromMilliseconds(560)
  $rt.Add_Tick({ $this.Stop(); if (-not $win.IsVisible -and -not $script:activity.Open -and (Test-AgentDone)) { Show-AgentDone $script:aiAn -Resume } }); $rt.Start()
}
# click "Done": it opens with when the task finished and a Done button that dismisses it (the rest opens the agent's app)
function Show-AgentDoneX {
  Show-Activity 'ai-fin-x' ($islWA * 1.75) ($islH * 2.3) {
    param($b)
    $g = New-Object Windows.Controls.Grid; $g.Margin = New-Object Windows.Thickness $xpP, 0, $xpP, 0
    $lt = New-Object Windows.Controls.StackPanel; $lt.Orientation = 'Horizontal'; $lt.HorizontalAlignment = 'Left'; $lt.VerticalAlignment = 'Center'
    $lg = New-AgentLogo $script:aiAn; $lg.Margin = New-Object Windows.Thickness 0, 0, ($islH * 0.35), 0; [void]$lt.Children.Add($lg)
    $tx = New-Object Windows.Controls.StackPanel; $tx.VerticalAlignment = 'Center'
    [void]$tx.Children.Add((New-ActText $(if ($agentLook[$script:aiAn]) { $agentLook[$script:aiAn].Name } else { $script:aiAn }) '#FFFFFF'))
    $sub = New-ActText $(if ($script:doneAt) { "Finished at $($script:doneAt.ToString('HH:mm'))" } else { 'Finished' }) '#99FFFFFF'
    $sub.FontSize = $islH * 0.34; $sub.FontWeight = 'Normal'; [void]$tx.Children.Add($sub); [void]$lt.Children.Add($tx)
    $bt = New-Object Windows.Controls.Border; $bt.Background = New-Brush '#34C759'; $bt.CornerRadius = New-Object Windows.CornerRadius ($islH * 0.45)
    $bt.Height = $islH * 0.9; $bt.Padding = New-Object Windows.Thickness ($islH * 0.55), 0, ($islH * 0.55), 0
    $bt.HorizontalAlignment = 'Right'; $bt.VerticalAlignment = 'Center'; $bt.Cursor = 'Hand'; $bt.ToolTip = 'Dismiss'
    [Windows.Automation.AutomationProperties]::SetName($bt, 'Dismiss')
    $bl = New-ActText 'Done' '#000000'; $bl.VerticalAlignment = 'Center'; $bt.Child = $bl
    $bt.Add_MouseLeftButtonUp({ $_.Handled = $true; Dismiss-AgentDone })
    [void]$g.Children.Add($lt); [void]$g.Children.Add($bt); [void]$b.Children.Add($g)
  } 0
}
# usage (Ctrl+Alt+U: every agent with numbers; right-click an agent pill: that agent's). Claude Code's come from its
# status line (plan limits as % left with reset time; without them, context used and cost) and are as of that
# session's last update. Copilot CLI's and Antigravity's come from agents\agent-usage.ps1, which this starts hidden
# (network calls stay off the UI thread): the pill opens with the last snapshot and redraws when fresh numbers land.
$usageAgents = 'claude', 'copilot', 'antigravity'
$usageNone = @{ claude = 'Starts with Claude Code in a terminal'; copilot = 'Needs gh signed in'; antigravity = 'Open Antigravity to read' }
function Format-Reset($epoch) { if (-not $epoch) { return '' }
  $t = [DateTimeOffset]::FromUnixTimeSeconds([long]$epoch).LocalDateTime
  if (($t - (Get-Date)).TotalHours -lt 20) { $t.ToString('HH:mm') } elseif (($t - (Get-Date)).TotalDays -lt 6) { $t.ToString('ddd HH:mm') } else { $t.ToString('MMM d') } }
function Get-UsageSection([string]$nm) {
  $f = Join-Path $agentDir "$nm-usage.json"; $u = $null
  if (Test-Path $f) { try { $u = Get-Content $f -Raw | ConvertFrom-Json } catch { Write-Log "usage file: $_" } }
  $s = @{ Name = $nm; Rows = @(); Note = $usageNone[$nm]; Has = [bool]$u }
  if (-not $u) { return $s }
  $at = (Get-Item $f).LastWriteTime; $s.Note = "as of $($at.ToString($(if ($at.Date -eq (Get-Date).Date) { 'HH:mm' } else { 'ddd HH:mm' })))"
  if ($nm -ne 'claude') {
    foreach ($r in @($u.rows)) { if ($null -eq $r.left) { continue }; $left = [double]$r.left
      $ex = if ($r.resets_at) { "resets $(Format-Reset $r.resets_at)" } elseif ($r.note) { ([string]$r.note).Substring(0, [math]::Min(18, ([string]$r.note).Length)) }
      $s.Rows += , @([string]$r.label, $left, "$([int][math]::Round($left))% left$(if ($ex) { ", $ex" })") }
    return $s }
  foreach ($p in @(@('five_hour', 'Session'), @('seven_day', 'Week'))) {
    $r = if ($u.rate_limits) { $u.rate_limits.($p[0]) } else { $null }
    if ($r -and $null -ne $r.used_percentage) { $left = 100 - [double]$r.used_percentage; $rs = Format-Reset $r.resets_at
      $s.Rows += , @($p[1], $left, "$([int][math]::Round($left))% left$(if ($rs) { ", resets $rs" })") }
  }
  if (-not $s.Rows.Count -and $u.context_window -and $null -ne $u.context_window.used_percentage) {
    $c = [double]$u.context_window.used_percentage; $s.Rows += , @('Context', (100 - $c), "$([int][math]::Round($c))% used") }
  if (-not $s.Rows.Count -and $null -ne $u.cost.total_cost_usd) { $s.Note = '${0:N2} this session' -f [double]$u.cost.total_cost_usd }
  $s
}
function Add-UsageRows($g) {
  $spr = New-Object Spring; $first = $true; $gap = if ($script:usSecs.Count -gt 1) { 0.18 } else { 0.32 }   # all agents: tighter, to fit the notch window
  $lw = if (@($script:usSecs | ForEach-Object { $_.Rows } | Where-Object { $_[0].Length -gt 7 }).Count) { 2.7 } else { 1.9 }   # Antigravity's model names need more room
  foreach ($s in $script:usSecs) {
    $lk = $agentLook[$s.Name]
    $top = New-Object Windows.Controls.Grid; if (-not $first) { $top.Margin = New-Object Windows.Thickness 0, ($islH * 0.4), 0, 0 }; $first = $false
    $hl = New-Object Windows.Controls.StackPanel; $hl.Orientation = 'Horizontal'
    $lg = New-AgentLogo $s.Name; $lg.Margin = New-Object Windows.Thickness 0, 0, ($islH * 0.3), 0; [void]$hl.Children.Add($lg)
    $tt = New-ActText "$($lk.Name -replace ' (Code|CLI)$') usage" '#FFFFFF'; $tt.VerticalAlignment = 'Center'; [void]$hl.Children.Add($tt); [void]$top.Children.Add($hl)
    $nt = New-ActText $s.Note '#99FFFFFF'; $nt.FontSize = $islH * 0.32; $nt.FontWeight = 'Normal'; $nt.HorizontalAlignment = 'Right'; $nt.VerticalAlignment = 'Center'
    [void]$top.Children.Add($nt); [void]$g.Children.Add($top)
    foreach ($r in $s.Rows) {
      $row = New-Object Windows.Controls.Grid; $row.Margin = New-Object Windows.Thickness 0, ($islH * $gap), 0, 0
      foreach ($cw in 'L', '*', 'A') { $c = New-Object Windows.Controls.ColumnDefinition
        $c.Width = switch ($cw) { 'L' { New-Object Windows.GridLength ($islH * $lw) } '*' { New-Object Windows.GridLength 1, 'Star' } default { [Windows.GridLength]::Auto } }
        $row.ColumnDefinitions.Add($c) }
      $lb = New-ActText $r[0] '#FFFFFF'; $lb.FontSize = $islH * 0.36; $lb.VerticalAlignment = 'Center'; [void]$row.Children.Add($lb)
      $left = [math]::Max(0, [math]::Min(100, $r[1])); $col = if ($left -le 10) { '#FF453A' } elseif ($left -le 30) { '#FF9F0A' } else { $lk.Color }
      $tr = New-Object Windows.Controls.Grid; $tr.Height = $islH * 0.2; $tr.VerticalAlignment = 'Center'; [Windows.Controls.Grid]::SetColumn($tr, 1)
      $bg = New-Object Windows.Controls.Border; $bg.Background = New-Brush '#3DFFFFFF'; $bg.CornerRadius = New-Object Windows.CornerRadius ($islH * 0.1)
      $fl = New-Object Windows.Controls.Border; $fl.Background = New-Brush $col; $fl.CornerRadius = $bg.CornerRadius
      $fl.RenderTransformOrigin = New-Object Windows.Point 0, 0.5; $sc = New-Object Windows.Media.ScaleTransform 0, 1; $fl.RenderTransform = $sc
      $sc.BeginAnimation([Windows.Media.ScaleTransform]::ScaleXProperty, (New-Keys @(@(0,0), @(150,0), @(750,($left / 100),$spr))))
      [void]$tr.Children.Add($bg); [void]$tr.Children.Add($fl); [void]$row.Children.Add($tr)
      $rt = New-ActText $r[2] '#CCFFFFFF'; $rt.FontSize = $islH * 0.34; $rt.FontWeight = 'Normal'; $rt.VerticalAlignment = 'Center'
      $rt.Margin = New-Object Windows.Thickness ($islH * 0.35), 0, 0, 0; [Windows.Controls.Grid]::SetColumn($rt, 2); [void]$row.Children.Add($rt)
      [void]$g.Children.Add($row)
    }
  }
}
function Show-AgentUsage([string[]]$names = $usageAgents) {
  # fresh Copilot / Antigravity numbers (not in test runs: their agents folder is a temp copy)
  if ($agentDir -notlike "$env:TEMP*" -and (-not $script:usProc -or $script:usProc.HasExited) -and (-not $script:usAt -or ((Get-Date) - $script:usAt).TotalSeconds -gt 30)) {
    $script:usAt = Get-Date
    try { $script:usProc = Start-Process powershell.exe -WindowStyle Hidden -PassThru -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$(Join-Path $agentDir 'agent-usage.ps1')`"", '-Dir', "`"$agentDir`"" } catch { Write-Log "usage fetch: $_" } }
  $script:usNames = $names
  $secs = @(foreach ($nm in $names) { Get-UsageSection $nm })
  if ($names.Count -gt 1) { $secs = @($secs | Where-Object { $_.Has }); if (-not $secs.Count) { $secs = @(Get-UsageSection 'claude') } }   # all: only agents with numbers
  $script:usSecs = $secs; $script:usRows = @($secs | ForEach-Object { $_.Rows }); $script:usNote = $secs[0].Note
  $n = [math]::Max(1, $script:usRows.Count)
  if ($script:activity.Open -and $script:activity.Kind -eq 'ai-usage' -and $script:usPanel) { $g = $script:usPanel; $g.Children.Clear() }   # already open: redraw in place
  else { $g = New-Object Windows.Controls.StackPanel; $g.Margin = New-Object Windows.Thickness $xpP, 0, $xpP, 0; $g.VerticalAlignment = 'Center' }
  Add-UsageRows $g; $script:usPanel = $g
  $h = $islH * (1.35 + 0.8 * $n)
  if ($secs.Count -gt 1) {   # all agents: as tall as the rows need, within the notch window
    $g.Measure((New-Object Windows.Size ($islWA * 2.05), ([double]::PositiveInfinity))); $h = [math]::Min($actWin.Height - $islH * 0.2, $g.DesiredSize.Height + $islH * 0.9) }
  Show-Activity 'ai-usage' ($islWA * 2.05) $h { param($b) [void]$b.Children.Add($script:usPanel) } 8000
}
# state files: read on change
$agyConv = Join-Path $env:USERPROFILE '.gemini\antigravity\conversations'; $script:agyChk = Get-Date; $script:agyW = $null; $script:agyBusy = $null; $script:agyLast = $null
$agPoll = New-Object Windows.Threading.DispatcherTimer;$agPoll.Interval = [TimeSpan]::FromMilliseconds(300)
$agPoll.Add_Tick({
  try {
    foreach ($nm in 'claude', 'gemini', 'copilot') {
      $f = Join-Path $agentDir "$nm.state"
      $t = [IO.File]::GetLastWriteTimeUtc($f); if ($t.Year -lt 1700) { continue }   # one disk call; a missing file reads as 1601
      $a = $script:agents[$nm]
      if ($a -and $a.Seen -eq $t) { continue }
      $st = ((Get-Content $f -Raw) -replace '\s', '').ToLower()
      if (-not $a) { $script:agents[$nm] = @{ State = 'idle'; Since = Get-Date; Seen = $t }; if (((Get-Date).ToUniversalTime() - $t).TotalMinutes -gt 30) { continue } ; $a = $script:agents[$nm] }
      $a.Seen = $t; $prev = $a.State
      if ($st -eq $prev -and $st -notin 'approval', 'input') { continue }
      if ($st -eq 'working' -and $prev -notin 'working', 'approval', 'input') { $a.Since = Get-Date }
      $a.State = $st; Write-Log "agent $nm : $st"
      switch ($st) {
        'approval' { Show-AgentApproval $nm }
        'input'    { Show-AgentApproval $nm 'Needs your input' '#0A84FF' }   # Claude asked you a question: stays until you answer
        'done'     { $a.State = 'idle'; Show-AgentDone $nm }
        'working'  { if ($nm -eq $script:aiAn -and (Test-AgentDone)) { $script:doneUntil = $null; if ($script:nTick) { Hide-NotifBall } }   # a new task: its last "Done" is old news
                     if ($script:activity.Kind -like 'ai-appr-*') { Close-Activity }
                     elseif ($script:activity.Kind -like 'ai-done-*' -or $script:activity.Kind -eq 'ai-fin-x') { $wa = Get-WorkingAgent; if ($wa) { Show-AgentWorking $wa } }
                     else { Refresh-Ongoing } }   # newest first: a new task takes the centre
      }
    }
    # Antigravity sends no Windows notification: its conversation db is written while the agent works, so
    # >= 5 s of writes then 15 s quiet reads as "Done". shortcut: a long silent model think also ends it early; swap for a real hook if Antigravity grows one
    if (((Get-Date) - $script:agyChk).TotalSeconds -ge 2) { $script:agyChk = Get-Date
      $cf = Get-ChildItem $agyConv -Filter *.db -ErrorAction SilentlyContinue | Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1
      if ($cf) { $now = Get-Date
        if ($script:agyW -and $cf.LastWriteTimeUtc -ne $script:agyW) { if (-not $script:agyBusy) { $script:agyBusy = $now }; $script:agyLast = $now }
        $script:agyW = $cf.LastWriteTimeUtc
        if ($script:agyBusy -and ($now - $script:agyLast).TotalSeconds -ge 15) {
          if (($script:agyLast - $script:agyBusy).TotalSeconds -ge 5) { Write-Log 'agent antigravity : done (db quiet)'; Show-AgentDone 'antigravity' }
          $script:agyBusy = $null } } }
    if ($script:aiApprT -and ((Get-Date) - $script:aiApprT).TotalSeconds -gt 12 -and $script:activity.Kind -match 'ai-appr-(claudeapp|antigravity)') { $script:aiApprT = $null; Close-Activity }
    if ($script:usProc -and $script:usProc.HasExited) { $script:usProc = $null; if ($script:activity.Open -and $script:activity.Kind -eq 'ai-usage') { Show-AgentUsage $script:usNames } }   # fresh numbers landed
    if ($script:aiTimer -and $script:activity.Kind -like 'ai-work-*' -and $script:aiWa) { $script:aiTimer.Text = Format-Elapsed $script:aiWa.Since
      if ($script:aiDoing) { $dn = Get-AgentDoing $script:aiWa.Name; if ($script:aiDoing.Text -ne $dn) { $script:aiDoing.Text = $dn } } }
  } catch { Write-Log "agent poll: $_" }
})
$agPoll.Start()
# ----- progress (file copy / zip / extract, 7-Zip, WinRAR, Quick Share, downloads): Buds-style green ring -----
$script:progActive = @{}   # key -> @{ Icon; Pct (-1 = unknown); Label; Kind; Final }
$script:qsSizes = @{}
$script:dlTotals = @{}; $script:dlTotAt = @{}
$script:progShown = $null
$progFolderImg = New-IconImage ([string][char]0xE8B7) '#FFD54F'
$progZipImg = New-IconImage ([string][char]0xF012) '#FFD54F'
# the one to show: closest to done; a badge counts the rest
function Get-ProgTop {
  if (-not $script:progActive.Count) { return $null }
  $l = @($script:progActive.GetEnumerator() | Sort-Object { $_.Value.Pct } -Descending)
  @{ Key = $l[0].Key; P = $l[0].Value; Count = $l.Count }
}
# Show-Progress: opens (or just updates) the green progress-ring pill for the top running copy, zip,
# extract or download job.
function Show-Progress { if (-not (On 'progress')) { return };
  $top = Get-ProgTop; if (-not $top) { return }
  $script:pgTop = $top
  $same = $script:activity.Open -and $script:activity.Kind -eq 'prog'
  if ($same) { Update-ProgressRing; return }
  Show-Activity 'prog' $cmpW $islH {
    param($b)
    $top = $script:pgTop
    $g = New-Object Windows.Controls.Grid; $g.Margin = New-Object Windows.Thickness ($islH * 0.45), 0, ($islH * 0.42), 0
    $i = New-Object Windows.Controls.Image; $i.Source = $top.P.Icon; $i.Width = $islH * 0.74; $i.Height = $islH * 0.74
    [Windows.Media.RenderOptions]::SetBitmapScalingMode($i, 'HighQuality'); $i.HorizontalAlignment = 'Left'; $i.VerticalAlignment = 'Center'
    $i.RenderTransformOrigin = New-Object Windows.Point 0.5, 0.5; $sc = New-Object Windows.Media.ScaleTransform; $i.RenderTransform = $sc
    $spr = New-Object Spring
    foreach ($pp in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) { $sc.BeginAnimation($pp, (New-Keys @(@(0,0.4), @(120,0.4), @(560,1,$spr)))) }
    $st = New-Object Windows.Controls.StackPanel; $st.HorizontalAlignment = 'Right'; $st.VerticalAlignment = 'Center'
    $n = New-ActText '' '#34C759'; $n.Visibility = 'Collapsed'   # % / MB live in the hover detail; the pill keeps just the ring
    $d = $islH * 0.56; $t = $islH * 0.09; $script:pgUnits = [math]::PI * ($d - $t) / $t
    $rg = New-Object Windows.Controls.Grid; $rg.Width = $d; $rg.Height = $d
    $tr = New-Object Windows.Shapes.Ellipse; $tr.Stroke = New-Brush '#3334C759'; $tr.StrokeThickness = $t
    $ar = New-Object Windows.Shapes.Ellipse; $ar.Stroke = New-Brush '#34C759'; $ar.StrokeThickness = $t; $ar.StrokeDashCap = 'Round'
    $ar.StrokeDashArray = New-Object Windows.Media.DoubleCollection (,[double[]]@($script:pgUnits, $script:pgUnits))
    $ar.RenderTransformOrigin = New-Object Windows.Point 0.5, 0.5; $rot = New-Object Windows.Media.RotateTransform -90; $ar.RenderTransform = $rot
    $ar.StrokeDashOffset = $script:pgUnits
    [void]$rg.Children.Add($tr); [void]$rg.Children.Add($ar)
    $bd = New-ActText '' '#34C759'; $bd.FontSize = $islH * 0.22; $bd.VerticalAlignment = 'Center'; $bd.Margin = New-Object Windows.Thickness 0, 0, ($islH * 0.18), 0
    $row = New-Object Windows.Controls.StackPanel; $row.Orientation = 'Horizontal'; $row.HorizontalAlignment = 'Right'; $row.VerticalAlignment = 'Center'
    [void]$st.Children.Add($n); [void]$st.Children.Add($rg); [void]$row.Children.Add($bd); [void]$row.Children.Add($st)
    [void]$g.Children.Add($i); [void]$g.Children.Add($row); [void]$b.Children.Add($g)
    $script:pgArc = $ar; $script:pgRot = $rot; $script:pgNum = $n; $script:pgBadge = $bd; $script:pgIcon = $i; $script:pgSpin = $false
  } 0
  Update-ProgressRing
}
# ring follows the real %; unknown size (downloads) spins a quarter ring with the size in MB
function Update-ProgressRing {
  $top = $script:pgTop; if (-not $top -or -not $script:pgArc) { return }
  $u = $script:pgUnits; $pct = [double]$top.P.Pct; $spr = New-Object Spring
  $script:pgIcon.Source = $top.P.Icon
  $script:pgBadge.Text = $(if ($top.Count -gt 1) { "$($top.Count)" } else { '' })
  $DP = [Windows.Shapes.Shape]::StrokeDashOffsetProperty; $AP = [Windows.Media.RotateTransform]::AngleProperty
  if ($pct -ge 0) {
    if ($script:pgSpin) { $script:pgRot.BeginAnimation($AP, $null); $script:pgRot.Angle = -90; $script:pgSpin = $false }
    $script:pgNum.Text = "$([int]$pct)"
    $script:pgArc.BeginAnimation($DP, (New-Keys @(@(0,$script:pgArc.StrokeDashOffset), @(450,($u * (1 - [math]::Min([double]1, $pct / 100))),$spr))))
  } else {
    $script:pgNum.Text = $top.P.Label
    if (-not $script:pgSpin) {
      $script:pgArc.BeginAnimation($DP, (New-Keys @(@(0,$script:pgArc.StrokeDashOffset), @(300,($u * 0.72),$spr))))
      $spin = New-Anim -90 270 900; $spin.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever
      $script:pgRot.BeginAnimation($AP, $spin); $script:pgSpin = $true
    }
  }
}
# hover the progress pill: it grows to show the name, % (or MB) and a bar, like the music player
# expanded layout follows the concentric rule (Dynamic Island guide): one padding P to the walls, the leading
# icon is a circle centred on the bottom-left corner's arc (diameter = 2 x (corner radius - P)), and the trailing
# text stays inside the inner concentric shape. Corner radius of a tall pill = 0.95 x notch height (see ActPill).
$xpP = $islH * 0.5; $xpR = $islH * 0.95; $xpRi = $xpR - $xpP
function Show-ProgressDetail {
  # its own ball is out beside the pill: suck it back in first (bridge, merge, ripple), then open the detail
  if ($script:lb.On -and -not $script:lb.Hide -and $script:leftKind -eq 'prog') {
    Set-LBall 0 $false; $script:pdWait = 0
    $script:pdT = New-Object Windows.Threading.DispatcherTimer; $script:pdT.Interval = [TimeSpan]::FromMilliseconds(40)
    $script:pdT.Add_Tick({ $script:pdWait += 40
      if (-not $script:lb.On -or $script:pdWait -ge 900) { $script:pdT.Stop(); $pause = New-Object Windows.Threading.DispatcherTimer; $pause.Interval = [TimeSpan]::FromMilliseconds(120)
        $pause.Add_Tick({ $this.Stop(); Show-ProgressDetailNow }); $pause.Start() } })   # 120 ms: let the ripple read before the pill grows
    $script:pdT.Start(); return
  }
  Show-ProgressDetailNow
}
function Show-ProgressDetailNow {
  $top = Get-ProgTop; if (-not $top) { return }; $script:pgTop = $top; $script:pxPulse = $false
  $h = $islH * 2.5
  Show-Activity 'prog-x' ($islWA * 1.75) $h {
    param($b)
    $top = $script:pgTop; $d = 2 * $xpRi; $cy = $h - $xpP - $xpRi   # icon centre = corner arc centre
    $o = New-Object Windows.Controls.Grid; $o.VerticalAlignment = 'Top'; $o.Height = $d
    $o.Margin = New-Object Windows.Thickness $xpP, ($cy - $d / 2), ($xpP + $islH * 0.1), 0
    foreach ($w in 'Auto', '*', 'Auto') { $cd = New-Object Windows.Controls.ColumnDefinition; $cd.Width = $(if ($w -eq '*') { New-Object Windows.GridLength 1, 'Star' } else { [Windows.GridLength]::Auto }); $o.ColumnDefinitions.Add($cd) }
    $i = New-Object Windows.Controls.Image; $i.Source = $top.P.Icon; $i.Width = $d; $i.Height = $d; $i.VerticalAlignment = 'Center'
    [Windows.Media.RenderOptions]::SetBitmapScalingMode($i, 'HighQuality')
    $mid = New-Object Windows.Controls.StackPanel; $mid.VerticalAlignment = 'Center'; $mid.Margin = New-Object Windows.Thickness ($islH * 0.3), 0, ($islH * 0.3), 0
    $nm = New-ActText '' '#FFFFFF'; $nm.TextTrimming = 'CharacterEllipsis'
    $bar = New-Object Windows.Controls.Grid; $bar.Height = $islH * 0.14; $bar.Margin = New-Object Windows.Thickness 0, ($islH * 0.16), 0, 0
    $tr = New-Object Windows.Controls.Border; $tr.Background = New-Brush '#3334C759'; $tr.CornerRadius = New-Object Windows.CornerRadius ($islH * 0.07)
    $fl = New-Object Windows.Controls.Border; $fl.Background = New-Brush '#34C759'; $fl.CornerRadius = New-Object Windows.CornerRadius ($islH * 0.07)
    $fl.RenderTransformOrigin = New-Object Windows.Point 0, 0.5; $fl.RenderTransform = New-Object Windows.Media.ScaleTransform 0, 1
    [void]$bar.Children.Add($tr); [void]$bar.Children.Add($fl); [void]$mid.Children.Add($nm); [void]$mid.Children.Add($bar)
    $pc = New-ActText '' '#34C759'; $pc.VerticalAlignment = 'Center'
    [Windows.Controls.Grid]::SetColumn($mid, 1); [Windows.Controls.Grid]::SetColumn($pc, 2)
    [void]$o.Children.Add($i); [void]$o.Children.Add($mid); [void]$o.Children.Add($pc); [void]$b.Children.Add($o)
    $script:pxIcon = $i; $script:pxPct = $pc; $script:pxName = $nm; $script:pxFill = $fl
  } 0
  Update-ProgressDetail
}
function Update-ProgressDetail {
  $top = $script:pgTop; if (-not $top -or -not $script:pxFill) { return }
  $p = $top.P; $script:pxIcon.Source = $p.Icon
  $nm = if ($p.Name) { $p.Name } else { 'Working' }; if ($top.Count -gt 1) { $nm = "$nm  +$($top.Count - 1)" }; $script:pxName.Text = $nm
  $SX = [Windows.Media.ScaleTransform]::ScaleXProperty; $fs = $script:pxFill.RenderTransform; $OP = [Windows.UIElement]::OpacityProperty
  if ($p.Pct -ge 0) {
    $script:pxPct.Text = "$([int]$p.Pct)%"
    if ($script:pxPulse) { $script:pxFill.BeginAnimation($OP, $null); $script:pxFill.Opacity = 1 }
    $fs.BeginAnimation($SX, (New-Keys @(@(0,$fs.ScaleX), @(450,([math]::Min([double]1, $p.Pct / 100)),(New-Object Spring)))))
  } else {
    # unknown total (downloads): size in MB and a soft pulse instead of a fake fill
    $script:pxPct.Text = $p.Label; $fs.BeginAnimation($SX, $null); $fs.ScaleX = 1
    if (-not $script:pxPulse) { $a = New-Anim 0.35 1 700; $a.AutoReverse = $true; $a.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever; $script:pxFill.BeginAnimation($OP, $a) }
  }
  $script:pxPulse = $p.Pct -lt 0
}
# finished: the ring closes, a tick pops in, then it merges away
function Show-ProgressDone($icon, [bool]$ok = $true) {
  $script:pdIcon = $icon; $script:pdOk = $ok
  if ($ok -and $script:activity.Kind -eq 'prog-x' -and $script:pxFill) {
    # the detail view is open: the bar runs to the end first, then the pill turns into the finished card
    $script:pxPct.Text = '100%'; $fs = $script:pxFill.RenderTransform
    $script:pxFill.BeginAnimation([Windows.UIElement]::OpacityProperty, $null); $script:pxFill.Opacity = 1
    $fs.BeginAnimation([Windows.Media.ScaleTransform]::ScaleXProperty, (New-Keys @(@(0,$fs.ScaleX), @(420,1,(New-Object SpringSettle)))))
    $script:pdName = $script:pxName.Text
    $t = New-Object Windows.Threading.DispatcherTimer; $t.Interval = [TimeSpan]::FromMilliseconds(520); $t.Add_Tick({ $this.Stop(); Show-ProgressDoneX }); $t.Start(); return
  }
  Show-Activity "prog-done-$ok" ($islWA * 1.27) $islH {
    param($b)
    $col = if ($script:pdOk) { '#34C759' } else { '#8E8E93' }
    $g = New-Object Windows.Controls.Grid; $g.Margin = New-Object Windows.Thickness ($islH * 0.45), 0, ($islH * 0.42), 0
    $i = New-Object Windows.Controls.Image; $i.Source = $script:pdIcon; $i.Width = $islH * 0.74; $i.Height = $islH * 0.74; $i.HorizontalAlignment = 'Left'; $i.VerticalAlignment = 'Center'
    # the lock screen's unlock tick (IslandDone): the circle draws itself, then the tick; same 24-unit drawing, scaled up
    $d = $islH * 0.78
    $rg = New-Object Windows.Controls.Viewbox; $rg.Width = $d; $rg.Height = $d; $rg.HorizontalAlignment = 'Right'; $rg.VerticalAlignment = 'Center'
    $cv = New-Object Windows.Controls.Canvas; $cv.Width = 24; $cv.Height = 24; $rg.Child = $cv
    $ring = New-Object Windows.Shapes.Ellipse; $ring.Width = 18; $ring.Height = 18; [Windows.Controls.Canvas]::SetLeft($ring, 3); [Windows.Controls.Canvas]::SetTop($ring, 3)
    $ring.Stroke = New-Brush $col; $ring.StrokeThickness = 1.8; $ring.StrokeDashArray = New-Object Windows.Media.DoubleCollection (,[double[]]@(32, 32)); $ring.StrokeDashOffset = 32
    $ring.RenderTransform = New-Object Windows.Media.RotateTransform -90, 9, 9
    $ck = New-Object Windows.Shapes.Path; $ck.Data = [Windows.Media.Geometry]::Parse($(if ($script:pdOk) { 'M7.5,12.5 L10.8,15.8 L16.8,9' } else { 'M9,9 L15,15 M15,9 L9,15' }))
    $ck.Stroke = New-Brush $col; $ck.StrokeThickness = 2; $ck.StrokeStartLineCap = 'Round'; $ck.StrokeEndLineCap = 'Round'; $ck.StrokeLineJoin = 'Round'
    $ck.StrokeDashArray = New-Object Windows.Media.DoubleCollection (,[double[]]@(8, 8)); $ck.StrokeDashOffset = 8
    $out = New-Object SpringSettle; $DASH = [Windows.Shapes.Shape]::StrokeDashOffsetProperty
    $ring.BeginAnimation($DASH, (New-Keys @(@(0,32), @(60,32), @(240,0,$out))))
    $ck.BeginAnimation($DASH, (New-Keys @(@(0,8), @(190,8), @(360,0,$out))))
    [void]$cv.Children.Add($ring); [void]$cv.Children.Add($ck)
    [void]$g.Children.Add($i); [void]$g.Children.Add($rg); [void]$b.Children.Add($g)
  } 1600
}
# finished, expanded: same card as the detail with the bar full, and a big green check button that springs in and holds
function Show-ProgressDoneX {
  $h = $islH * 2.5
  Show-Activity 'prog-x-done' ($islWA * 1.75) $h {
    param($b)
    $d = 2 * $xpRi; $cy = $h - $xpP - $xpRi; $bd = $islH * 1.15
    $o = New-Object Windows.Controls.Grid; $o.VerticalAlignment = 'Top'; $o.Height = $bd
    $o.Margin = New-Object Windows.Thickness $xpP, ($cy - $bd / 2), ($xpP - ($bd - $d) / 2), 0
    foreach ($w in 'Auto', '*', 'Auto') { $cd = New-Object Windows.Controls.ColumnDefinition; $cd.Width = $(if ($w -eq '*') { New-Object Windows.GridLength 1, 'Star' } else { [Windows.GridLength]::Auto }); $o.ColumnDefinitions.Add($cd) }
    $i = New-Object Windows.Controls.Image; $i.Source = $script:pdIcon; $i.Width = $d; $i.Height = $d; $i.VerticalAlignment = 'Center'
    [Windows.Media.RenderOptions]::SetBitmapScalingMode($i, 'HighQuality')
    $mid = New-Object Windows.Controls.StackPanel; $mid.VerticalAlignment = 'Center'; $mid.Margin = New-Object Windows.Thickness ($islH * 0.3), 0, ($islH * 0.35), 0
    $nm = New-ActText $(if ($script:pdName) { $script:pdName } else { 'Done' }) '#FFFFFF'; $nm.TextTrimming = 'CharacterEllipsis'
    $st = New-ActText 'Received' '#34C759'; $st.FontSize = $islH * 0.3; $st.FontWeight = 'Medium'
    $bar = New-Object Windows.Controls.Border; $bar.Height = $islH * 0.14; $bar.Margin = New-Object Windows.Thickness 0, ($islH * 0.14), 0, 0
    $bar.Background = New-Brush '#34C759'; $bar.CornerRadius = New-Object Windows.CornerRadius ($islH * 0.07)
    [void]$mid.Children.Add($nm); [void]$mid.Children.Add($st); [void]$mid.Children.Add($bar)
    # the button: green disc, white tick drawn on, one soft ring going out
    $btn = New-Object Windows.Controls.Grid; $btn.Width = $bd; $btn.Height = $bd; $btn.VerticalAlignment = 'Center'
    $ring = New-Object Windows.Shapes.Ellipse; $ring.Stroke = New-Brush '#34C759'; $ring.StrokeThickness = $islH * 0.06
    $ring.RenderTransformOrigin = New-Object Windows.Point 0.5, 0.5; $rs = New-Object Windows.Media.ScaleTransform; $ring.RenderTransform = $rs
    $disc = New-Object Windows.Shapes.Ellipse; $disc.Fill = New-Brush '#34C759'
    $disc.RenderTransformOrigin = New-Object Windows.Point 0.5, 0.5; $ds = New-Object Windows.Media.ScaleTransform 0, 0; $disc.RenderTransform = $ds
    $ck = New-Object Windows.Shapes.Path; $ck.Data = [Windows.Media.Geometry]::Parse("M $($bd*0.29),$($bd*0.52) L $($bd*0.44),$($bd*0.66) L $($bd*0.72),$($bd*0.36)")
    $ck.Stroke = [Windows.Media.Brushes]::White; $ck.StrokeThickness = $islH * 0.1; $ck.StrokeStartLineCap = 'Round'; $ck.StrokeEndLineCap = 'Round'; $ck.StrokeLineJoin = 'Round'
    $len = $bd * 0.66 / ($islH * 0.1); $ck.StrokeDashArray = New-Object Windows.Media.DoubleCollection (,[double[]]@($len, ($len * 3))); $ck.StrokeDashOffset = $len   # long gap: no stray round caps at either end
    [void]$btn.Children.Add($ring); [void]$btn.Children.Add($disc); [void]$btn.Children.Add($ck)
    $pop = New-Object SpringPop; $SX = [Windows.Media.ScaleTransform]::ScaleXProperty; $SY = [Windows.Media.ScaleTransform]::ScaleYProperty
    foreach ($p in $SX, $SY) { $ds.BeginAnimation($p, (New-Keys @(@(0,0), @(120,0), @(620,1,$pop)))); $rs.BeginAnimation($p, (New-Keys @(@(0,1), @(380,1), @(1100,1.55,(New-Object SpringSettle))))) }
    $ring.BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Keys @(@(0,0), @(380,0.9), @(1100,0))))
    $ck.BeginAnimation([Windows.Shapes.Shape]::StrokeDashOffsetProperty, (New-Keys @(@(0,$len), @(360,$len), @(760,0,(New-Object SpringSettle)))))
    $ck.BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Keys @(@(0,0), @(359,0), @(360,1))))   # round caps showed as dots before the stroke drew
    [Windows.Controls.Grid]::SetColumn($mid, 1); [Windows.Controls.Grid]::SetColumn($btn, 2)
    [void]$o.Children.Add($i); [void]$o.Children.Add($mid); [void]$o.Children.Add($btn); [void]$b.Children.Add($o)
  } 3000
}
function Get-ExeIcon([string]$procName) { Get-AppIcon "$procName.exe" }
$dlDir = Join-Path $env:USERPROFILE 'Downloads'
# browsers can save somewhere else (your Edge saves to D:\): read their own download folder settings, re-checked every minute
function Get-DownloadDirs {
  $d = @($dlDir)
  foreach ($pf in "$env:LOCALAPPDATA\Microsoft\Edge\User Data\Default\Preferences", "$env:LOCALAPPDATA\Google\Chrome\User Data\Default\Preferences") {
    try { if (Test-Path $pf) { $j = Get-Content $pf -Raw | ConvertFrom-Json; foreach ($x in $j.download.default_directory, $j.savefile.default_directory) { if ($x -and (Test-Path $x)) { $d += $x } } } } catch { Write-LogOnce "dl:$pf" "download folder: can't read ${pf}: $_" }
  }
  @($d | Sort-Object -Unique)
}
$script:dlDirs = Get-DownloadDirs; $script:dlDirsAt = Get-Date
$dlExt = '\.(crdownload|part|partial|download|opdownload)$'
[WinProgress]::StartQuickShareProbe()
try {
  $null = [Windows.ApplicationModel.Store.Preview.InstallControl.AppInstallManager, Windows.ApplicationModel.Store.Preview, ContentType = WindowsRuntime]
  $script:storeMgr = New-Object Windows.ApplicationModel.Store.Preview.InstallControl.AppInstallManager
  $sp0 = Get-AppxPackage Microsoft.WindowsStore | Select-Object -First 1
  $sl = Join-Path $sp0.InstallLocation 'Assets\AppTiles\StoreStoreLogo.scale-200.png'
  $script:storeIcon = if (Test-Path $sl) { $b = New-Object Windows.Media.Imaging.BitmapImage; $b.BeginInit(); $b.CacheOption = 'OnLoad'; $b.UriSource = $sl; $b.EndInit(); $b.Freeze(); $b } else { New-IconImage ([string][char]0xE719) '#0A84FF' }
} catch { $script:storeMgr = $null; Write-Log "store progress unavailable: $_" }
$pgPoll = New-Object Windows.Threading.DispatcherTimer; $pgPoll.Interval = [TimeSpan]::FromMilliseconds(700)
$pgPoll.Add_Tick({
  try {
    $now = @{}
    # 1) windows that show a % in their title
    foreach ($row in [WinProgress]::ProgressTitles()) {
      $pid2, $cls, $title = $row -split '\|', 3
      $pn = try { (Get-Process -Id ([int]$pid2) -ErrorAction Stop).ProcessName } catch { '' }
      if ($pn -notmatch '^(explorer|7zG|7zFM|WinRAR|Bandizip|PeaZip)$' -and $cls -ne 'OperationStatusWindow') { continue }
      $m = [regex]::Match($title, '(\d{1,3})\s?%'); if (-not $m.Success) { continue }
      $key = "win-$pid2-$cls"
      $icon = if ($pn -eq 'explorer') { if ($title -match 'xtract|ompress|zip') { $progZipImg } else { $progFolderImg } } else { $(if ($script:progActive[$key]) { $script:progActive[$key].Icon } else { Get-ExeIcon $pn }) }
      $now[$key] = @{ Icon = $icon; Pct = [int]$m.Groups[1].Value; Label = ''; Kind = 'file'; Name = ($title -replace '^\s*\d{1,3}\s?%\s*(complete)?\s*', '') }
    }
    # 2) Quick Share (probe runs for 3 min after one of its notifications)
    $qsState = [WinProgress]::QsState
    $qsInProgress = $qsState -eq [QuickShareState]::InProgress
    $qsOn = ($script:qsUntil -and (Get-Date) -lt $script:qsUntil) -or [WinProgress]::QsVisible()   # its window is up, or it just notified
    [WinProgress]::QsWatch = [bool]$qsOn
    $qsValue = if ($qsInProgress) { [string][WinProgress]::QsPercent } else { [string]$qsState }
    if ($qsValue -ne $script:qsLastPct) { $script:qsLastPct = $qsValue; Write-Log "quick share: $qsValue" }
    # receiving: Quick Share writes straight into Downloads, so a file growing there while Quick Share is active = its transfer
    if ($qsOn -and -not $qsInProgress) {   # the log already gives the real % when it can
      foreach ($fi in Get-ChildItem $dlDir -File -ErrorAction SilentlyContinue | Where-Object { $_.LastWriteTime -gt (Get-Date).AddSeconds(-4) -and $_.Name -notmatch $dlExt }) {
        $len = try { $h = [IO.File]::Open($fi.FullName, 'Open', 'Read', [IO.FileShare]'ReadWrite, Delete'); $x = $h.Length; $h.Close(); $x } catch { $fi.Length }
        $prevLen = $script:qsSizes[$fi.FullName]; $script:qsSizes[$fi.FullName] = $len
        if ($null -ne $prevLen -and $len -gt $prevLen) {
          if (-not $script:qsIcon) { $script:qsIcon = Get-ExeIcon 'nearby_share' }
          $now["qsr-$($fi.Name)"] = @{ Icon = $script:qsIcon; Pct = -1; Label = "$([math]::Round($len / 1MB)) MB"; Kind = 'qs'; Final = $fi.FullName; Name = $fi.Name }
        }
      }
    }
    if ($qsInProgress) {
      if (-not $script:qsIcon) { $script:qsIcon = Get-ExeIcon 'nearby_share' }
      $now['qs'] = @{ Icon = $script:qsIcon; Pct = [WinProgress]::QsPercent; Label = ''; Kind = 'qs'; Name = 'Quick Share' }
    }
    # 3) downloads: a partial file in Downloads that grows (browsers don't share the total, so: size in MB)
    if (((Get-Date) - $script:dlDirsAt).TotalSeconds -gt 60) { $script:dlDirs = Get-DownloadDirs; $script:dlDirsAt = Get-Date }
    foreach ($fi in Get-ChildItem $script:dlDirs -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -match $dlExt }) {
      # the folder listing shows a stale size while the browser is still writing: ask the file itself
      $len = try { $h = [IO.File]::Open($fi.FullName, 'Open', 'Read', [IO.FileShare]'ReadWrite, Delete'); $x = $h.Length; $h.Close(); $x } catch { $fi.Length }
      $key = "dl-$($fi.Name)"; $mb = [math]::Round($len / 1MB)
      $br = if ($fi.Name -match '\.part$') { 'firefox' } elseif (Get-Process chrome -ErrorAction SilentlyContinue) { 'chrome' } else { 'msedge' }
      $icon = if ($script:progActive[$key]) { $script:progActive[$key].Icon } else { Get-ExeIcon $br }
      $final = Join-Path $fi.DirectoryName ($fi.Name -replace $dlExt, '')
      # total from the browser's History DB: looked up once, retried every 3 s until the browser has written it
      $tot = $script:dlTotals[$key]
      if (-not $tot -and $br -ne 'firefox' -and (-not $script:dlTotAt[$key] -or ((Get-Date) - $script:dlTotAt[$key]).TotalSeconds -gt 3)) {
        $script:dlTotAt[$key] = Get-Date; $tot = [WinProgress]::DlTotal($fi.FullName, $final)
        if ($tot -gt 0) { $script:dlTotals[$key] = $tot; Write-Log "download total: $($fi.Name) $([math]::Round($tot / 1MB)) MB" }
      }
      $pct = if ($tot -gt 0) { [math]::Min(99, [int]($len * 100 / $tot)) } else { -1 }
      $lbl = if ($tot -gt 0) { "$mb / $([math]::Round($tot / 1MB)) MB" } else { "$mb MB" }
      $now[$key] = @{ Icon = $icon; Pct = $pct; Label = $lbl; Kind = 'dl'; Final = $final; Name = ($fi.Name -replace $dlExt, ''); Br = $br }
    }
    # 4) Microsoft Store downloads / updates (its install queue, read through WinRT)
    if ($script:storeMgr) {
      foreach ($it in @($script:storeMgr.AppInstallItems)) {
        $st = $it.GetCurrentStatus(); if ("$($st.InstallState)" -notin 'Downloading', 'Installing', 'AcquiringLicense', 'RestoringData', 'Starting') { continue }
        $tot = [double]$st.DownloadSizeInBytes; $got = [double]$st.BytesDownloaded
        $lbl = if ($tot -gt 1) { "$([math]::Round($got / 1MB)) / $([math]::Round($tot / 1MB)) MB" } else { '' }
        $nm = ($it.PackageFamilyName -replace '_.*$', '') -replace '^.*\.', ''
        $now["store-$($it.ProductId)"] = @{ Icon = $script:storeIcon; Pct = [math]::Min(99, [int]$st.PercentComplete); Label = $lbl; Kind = 'store'; Name = $nm }
      }
    }
    $old = $script:progActive; $script:progActive = $now
    $finished = @($old.Keys | Where-Object { -not $now.ContainsKey($_) })
    foreach ($k in $finished) {
      $o = $old[$k]
      $ok = if ($o.Kind -eq 'dl') { (Test-Path $o.Final) -or [bool](Get-ChildItem (Split-Path $o.Final) -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -notmatch $dlExt -and $_.LastWriteTime -gt (Get-Date).AddSeconds(-8) } | Select-Object -First 1) } else { $(if ($o.Kind -eq 'qs') { -not [WinProgress]::QsFailed } else { $o.Pct -ge 90 }) }
      Write-Log "progress done: $k ok=$ok"
      if (-not $win.IsVisible -and -not $script:fsHidden) { Show-ProgressDone $o.Icon $ok }
    }
    if ($now.Count -and $script:activity.Open -and $script:activity.Kind -eq 'prog') { $script:pgTop = Get-ProgTop; Update-ProgressRing }
    if ($now.Count -and $script:activity.Open -and $script:activity.Kind -eq 'prog-x') { $script:pgTop = Get-ProgTop; Update-ProgressDetail }
    if ($now.Count -and -not $old.Count) { Write-Log "progress: $(@($now.Keys) -join ', ')" }
    if (($now.Count -gt 0) -ne ($old.Count -gt 0)) {
      # started or all ended: the layout updates (a ball appears/leaves, or the progress pill closes)
      if (-not $now.Count -and -not $finished.Count -and $script:activity.Kind -in 'prog', 'prog-x') { Close-Activity } else { Refresh-Ongoing }
    }
  } catch { Write-Log "progress poll: $_" }
})
$pgPoll.Start()
# ----- timer: FakeLock's own countdown in the notch -----
# Right-click the notch to set it (scroll = minutes, Start), hover for pause / cancel. When it runs out the
# pill comes to the centre with "Done" and chimes until you stop it (or 60 s pass).
# alert when it runs out: your own timer-alert.wav next to lock.ps1 wins, else the built-in radar-style one
$tmAlert = $null; foreach ($af2 in (Join-Path $PSScriptRoot 'timer-alert.wav'), (Join-Path $PSScriptRoot 'agents\timer-alert.wav')) { if (Test-Path $af2) { $tmAlert = New-Object System.Media.SoundPlayer $af2; $tmAlert.Load(); break } }
$script:tm = $null; $tmOrange = '#FF9F0A'; $script:tmSetMin = 15; $script:tmWh = 0
function Format-Timer([double]$s) { $s = [math]::Max(0, [math]::Ceiling($s)); $h = [math]::Floor($s / 3600); $m = [math]::Floor(($s % 3600) / 60); $x = $s % 60
  if ($h) { '{0}:{1:00}:{2:00}' -f $h, $m, $x } else { '{0}:{1:00}' -f $m, $x } }
function Get-TimerLeft { $t = $script:tm; if (-not $t) { return 0 }; if ($t.Done) { return 0 }; if ($t.Paused) { $t.Left } else { ($t.End - (Get-Date)).TotalSeconds } }
function Start-NotchTimer([int]$secs) {
  $script:tm = @{ Name = 'Timer'; Total = [double]$secs; End = (Get-Date).AddSeconds($secs); Left = [double]$secs; Paused = $false; Done = $false }
  if ($tmTick) { $tmTick.Start() }
  Write-Log "timer: start $(Format-Timer $secs)"; Refresh-Ongoing   # newest: it takes the centre
}
function Switch-TimerPause { $t = $script:tm; if (-not $t) { return }; if ($t.Done) { Stop-NotchTimer; return }
  if ($t.Paused) { $t.End = (Get-Date).AddSeconds($t.Left); $t.Paused = $false } else { $t.Left = ($t.End - (Get-Date)).TotalSeconds; $t.Paused = $true }
  Update-TimerUi }
function Stop-NotchTimer { if (-not $script:tm) { return }; $script:tm = $null; if ($tmTick) { $tmTick.Stop() }; Write-Log 'timer: stopped'; if ($tmAlert) { $tmAlert.Stop() }
  if ($script:activity.Kind -in 'timer', 'timer-x') { Close-Activity } else { Refresh-Ongoing } }
function Update-TimerUi {
  $t = $script:tm; if (-not $t) { return }; $left = Get-TimerLeft; $txt = if ($t.Done) { 'Done' } else { Format-Timer $left }
  foreach ($u in $script:tmUi, $script:tmX) { if (-not $u) { continue }
    $u.T.Text = $txt; if (-not $t.Done) { $u.T.Opacity = $(if ($t.Paused) { 0.55 } else { 1 }) }
    if ($u.Arc) { $u.Arc.StrokeDashOffset = $(if ($t.Done) { 0 } else { $u.U * (1 - [math]::Max(0, [math]::Min(1, $left / $t.Total))) }) }
    if ($u.P) { $u.P.Text = [string][char]$(if ($t.Paused) { 0xE768 } else { 0xE769 }); $u.PB.Visibility = $(if ($t.Done) { 'Collapsed' } else { 'Visible' }) } }
}
function Show-Timer {
  if (-not $script:tm) { return }
  if ($script:activity.Open -and $script:activity.Kind -eq 'timer') { Update-TimerUi; return }
  Show-Activity 'timer' ($islWA * 1.27) $islH {
    param($b)
    $g = New-Object Windows.Controls.Grid; $g.Margin = New-Object Windows.Thickness ($islH * 0.45), 0, ($islH * 0.5), 0
    $d = $islH * 0.56; $th = $islH * 0.09; $u = [math]::PI * ($d - $th) / $th
    $rg = New-Object Windows.Controls.Grid; $rg.Width = $d; $rg.Height = $d; $rg.HorizontalAlignment = 'Left'
    $tr = New-Object Windows.Shapes.Ellipse; $tr.Stroke = New-Brush '#40FF9F0A'; $tr.StrokeThickness = $th
    $ar = New-Object Windows.Shapes.Ellipse; $ar.Stroke = New-Brush $tmOrange; $ar.StrokeThickness = $th; $ar.StrokeDashCap = 'Round'
    $ar.StrokeDashArray = New-Object Windows.Media.DoubleCollection (,[double[]]@($u, $u)); $ar.RenderTransformOrigin = New-Object Windows.Point 0.5, 0.5
    $ar.RenderTransform = New-Object Windows.Media.ScaleTransform -1, 1   # counter-clockwise: the ring drains like the iPhone's
    $ar.LayoutTransform = New-Object Windows.Media.RotateTransform -90
    [void]$rg.Children.Add($tr); [void]$rg.Children.Add($ar)
    $tx = New-ActText '' $tmOrange; $tx.HorizontalAlignment = 'Right'; $tx.VerticalAlignment = 'Center'
    [void]$g.Children.Add($rg); [void]$g.Children.Add($tx); [void]$b.Children.Add($g)
    $script:tmUi = @{ T = $tx; Arc = $ar; U = $u }
  } 0
  Update-TimerUi
}
# hover: pause / cancel on the left, "Timer" and the big count on the right (iPhone expanded timer)
function Show-TimerX {
  if (-not $script:tm) { return }
  Show-Activity 'timer-x' ($islWA * 1.75) ($islH * 1.9) {
    param($b)
    $g = New-Object Windows.Controls.Grid; $g.Margin = New-Object Windows.Thickness $xpP, 0, ($xpP + $islH * 0.1), 0
    $d = $islH * 1.0
    $mk = { param($glyph, $bg, $fg, $tip, $act)
      $bd = New-Object Windows.Controls.Border; $bd.Width = $d; $bd.Height = $d; $bd.CornerRadius = New-Object Windows.CornerRadius ($d / 2); $bd.Background = New-Brush $bg
      $bd.Cursor = 'Hand'; $bd.ToolTip = $tip; $bd.Margin = New-Object Windows.Thickness 0, 0, ($islH * 0.22), 0
      $t = New-Object Windows.Controls.TextBlock; $t.FontFamily = $actIconFont; $t.Text = $glyph; $t.FontSize = $d * 0.4; $t.Foreground = New-Brush $fg
      $t.HorizontalAlignment = 'Center'; $t.VerticalAlignment = 'Center'; $bd.Child = $t; $bd.Tag = $act
      $bd.Add_MouseLeftButtonUp({ $_.Handled = $true; & $this.Tag }); @{ B = $bd; T = $t } }
    $pp = & $mk ([string][char]0xE769) '#5CFF9F0A' $tmOrange 'Pause / resume' { Switch-TimerPause }
    $cx = & $mk ([string][char]0xE711) '#40FFFFFF' '#FFFFFF' 'Cancel' { Stop-NotchTimer }
    $l = New-Object Windows.Controls.StackPanel; $l.Orientation = 'Horizontal'; $l.HorizontalAlignment = 'Left'; $l.VerticalAlignment = 'Center'
    [void]$l.Children.Add($pp.B); [void]$l.Children.Add($cx.B)
    $r = New-Object Windows.Controls.StackPanel; $r.Orientation = 'Horizontal'; $r.HorizontalAlignment = 'Right'; $r.VerticalAlignment = 'Center'
    $lb = New-ActText 'Timer' $tmOrange; $lb.VerticalAlignment = 'Bottom'; $lb.Margin = New-Object Windows.Thickness 0, 0, ($islH * 0.18), ($islH * 0.12)
    $tx = New-ActText '' $tmOrange; $tx.FontSize = $islH * 0.9; $tx.FontWeight = 'Medium'; $tx.VerticalAlignment = 'Center'
    [void]$r.Children.Add($lb); [void]$r.Children.Add($tx)
    [void]$g.Children.Add($l); [void]$g.Children.Add($r); [void]$b.Children.Add($g)
    $script:tmX = @{ T = $tx; P = $pp.T; PB = $pp.B }
  } 0
  Update-TimerUi
}
# tick: a small pool of players so fast scrolling overlaps ticks (one SoundPlayer cuts the last one off, leaving silence)
$tickPool = @(); $tf = Join-Path $PSScriptRoot 'tick.wav'; $script:tickI = 0; $script:tickAt = [datetime]::MinValue
if (Test-Path $tf) { for ($i = 0; $i -lt 6; $i++) { $mp = New-Object Windows.Media.MediaPlayer; $mp.Open([Uri]$tf); $mp.Volume = 1; $tickPool += $mp } }
function Play-Tick { if (-not $tickPool.Count -or ((Get-Date) - $script:tickAt).TotalMilliseconds -lt 28) { return }; $script:tickAt = Get-Date
  $mp = $tickPool[$script:tickI++ % $tickPool.Count]; $mp.Stop(); $mp.Position = [TimeSpan]::Zero; $mp.Play() }
# set (iPhone "Start Timer"): a minute ruler slides under a fixed orange marker (labels every 5, ticks up to
# the value orange), "Start Timer" bottom-left, the big orange time bottom-right. Wheel or drag the ruler.
# The strip rides a damping-1 spring ($u.P position, $u.To target, $u.V speed in px/s); the number and orange ticks
# follow whatever minute is under the marker, so a fling counts through the minutes like the iPhone picker.
# The strip is drawn at Get-TimerDrawX: past 1 or 180 it rubber-bands (drag and fling alike), so a hard flick into
# an end bounces a little instead of running the ruler off screen.
function Get-TimerDrawX([double]$p) { $u = $script:tmSetUi; Get-Stretch $p ($u.W / 2 - 180 * $u.PX) ($u.W / 2 - $u.PX) ($u.W / 3) }
function Get-TimerMinAt([double]$x) { $u = $script:tmSetUi; [int][math]::Max(1, [math]::Min(180, [math]::Round(($u.W / 2 - $x) / $u.PX))) }
function Show-TimerMin([int]$m) {
  $u = $script:tmSetUi; if (-not $u -or $m -eq $u.Shown) { return }
  if ($null -ne $u.Shown) { Play-Tick }; $u.Shown = $m   # the iPhone picker's tick on every minute
  $u.T.Text = Format-Timer ($m * 60)
  for ($i = 0; $i -le 180; $i++) { $on = $i -le $m; if ($u.R[$i].Tag -ne $on) { $u.R[$i].Tag = $on; $u.R[$i].Fill = $(if ($on) { $u.On } else { $u.Off }) } }
}
function Set-TimerSetMin([int]$m, [switch]$Now) {
  $m = [math]::Max(1, [math]::Min(180, $m)); $u = $script:tmSetUi
  $script:tmSetMin = $m; if (-not $u) { return }
  $u.To = $u.W / 2 - $m * $u.PX
  if ($Now) { $u.P = $u.To; $u.X.X = $u.To; $u.V = 0.0; Show-TimerMin $m }
}
Add-Frame {
  $u = $script:tmSetUi; if (-not $u -or $script:tmDrag -or $null -eq $u.To) { return }
  $p = [double]$u.P
  if ([math]::Abs($u.To - $p) -lt 0.2 -and [math]::Abs($u.V) -lt 5) { if ($u.X.X -ne $u.To) { $u.P = $u.To; $u.X.X = $u.To; Show-TimerMin $script:tmSetMin }; $u.V = 0.0; [void](Get-FrameDt 'tm' -Reset); return }
  $r = Step-Spring $p $u.V $u.To 14 (Get-FrameDt 'tm'); $u.P = $r[0]; $u.V = $r[1]; $u.X.X = Get-TimerDrawX $r[0]
  Show-TimerMin (Get-TimerMinAt $r[0]) } {
  $u = $script:tmSetUi; $u -and -not $script:tmDrag -and $null -ne $u.To -and ([math]::Abs($u.To - $u.P) -ge 0.2 -or [math]::Abs($u.V) -ge 5 -or $u.X.X -ne $u.To) }
function Show-TimerSet {
  $w = $islWA * 1.75; $h = $islH * 3.55   # = top inset + ruler + marker + gap + time row + bottom inset
  Show-Activity 'timer-set' $w $h {
    param($b)
    $pad = $xpP * 1.25; $rw = $w - 2 * $pad; $px = $rw / 32; $rh = $islH * 0.95   # one even inset all round, like Apple's
    $st = New-Object Windows.Controls.StackPanel; $st.Margin = New-Object Windows.Thickness $pad, ($islH * 0.45), $pad, 0; $st.VerticalAlignment = 'Top'
    # ruler: clipped strip, edges fading out
    $rc = New-Object Windows.Controls.Canvas; $rc.Width = $rw; $rc.Height = $rh; $rc.ClipToBounds = $true; $rc.Background = [Windows.Media.Brushes]::Transparent; $rc.Cursor = 'SizeWE'
    $mk = New-Object Windows.Media.LinearGradientBrush; $mk.StartPoint = New-Object Windows.Point 0, 0; $mk.EndPoint = New-Object Windows.Point 1, 0
    foreach ($q in @(0, 0), @(0.18, 1), @(0.82, 1), @(1, 0)) { $mk.GradientStops.Add((New-Object Windows.Media.GradientStop ([Windows.Media.Color]::FromArgb([byte](255 * $q[1]), 0, 0, 0)), $q[0])) }
    $rc.OpacityMask = $mk
    $strip = New-Object Windows.Controls.Canvas; $tt = New-Object Windows.Media.TranslateTransform; $strip.RenderTransform = $tt; [void]$rc.Children.Add($strip)
    $on = New-Brush $tmOrange; $off = New-Brush '#59FF9F0A'; $rs = @()
    for ($i = 0; $i -le 180; $i++) { $maj = $i % 5 -eq 0
      $r = New-Object Windows.Shapes.Rectangle; $r.Width = [math]::Max(2, $islH * 0.055); $r.Height = $rh * $(if ($maj) { 0.62 } else { 0.56 }); $r.RadiusX = $r.Width / 2; $r.RadiusY = $r.Width / 2; $r.Fill = $off; $r.Tag = $false
      [Windows.Controls.Canvas]::SetLeft($r, $i * $px - $r.Width / 2); [Windows.Controls.Canvas]::SetTop($r, $rh * 0.92 - $r.Height); [void]$strip.Children.Add($r); $rs += $r
      if ($maj) { $l = New-ActText "$i" '#D9FF9F0A'; $l.FontSize = $islH * 0.24; $l.Measure((New-Object Windows.Size 200, 200))
        [Windows.Controls.Canvas]::SetLeft($l, $i * $px - $l.DesiredSize.Width / 2); [Windows.Controls.Canvas]::SetTop($l, 0); [void]$strip.Children.Add($l) } }
    # the fixed marker under the centre
    $mkr = New-Object Windows.Shapes.Polygon; $tw = $islH * 0.11; $mkr.Points = New-Object Windows.Media.PointCollection (,[Windows.Point[]]@((New-Object Windows.Point 0, $tw), (New-Object Windows.Point $tw, $tw), (New-Object Windows.Point ($tw / 2), 0)))
    $mkr.Fill = $on; $mkr.HorizontalAlignment = 'Center'; $mkr.Margin = New-Object Windows.Thickness 0, ($islH * 0.06), 0, 0
    # drag the ruler: the strip follows the finger (left = more), stretching past 1 and 180 (rubber band).
    # Let go: the finger's speed is handed to the spring, so a flick runs on and lands on a whole minute.
    $rc.Add_MouseLeftButtonDown({ $_.Handled = $true; $u = $script:tmSetUi; $u.V = 0.0; [void](Get-FrameDt 'tm' -Reset)   # catches a running fling
      $script:tmDrag = @{ F = $_.GetPosition($this).X; S = [double]$u.P; P = @(,@($script:frameSw.Elapsed.TotalSeconds, $_.GetPosition($this).X)) }; [void]$this.CaptureMouse() })
    $rc.Add_MouseMove({ if (-not $script:tmDrag) { return }; $u = $script:tmSetUi; $px = $_.GetPosition($this).X; $now = $script:frameSw.Elapsed.TotalSeconds
      $u.P = $script:tmDrag.S + $px - $script:tmDrag.F; $u.X.X = Get-TimerDrawX $u.P; $script:tmSetMin = Get-TimerMinAt $u.P; Show-TimerMin $script:tmSetMin
      $script:tmDrag.P = @($script:tmDrag.P | Where-Object { $now - $_[0] -lt 0.1 }) + @(,@($now, $px)) })   # the last 100 ms, for the release speed
    $rc.Add_MouseLeftButtonUp({ $_.Handled = $true; $this.ReleaseMouseCapture(); $g = $script:tmDrag; $script:tmDrag = $null; if (-not $g) { return }
      $u = $script:tmSetUi; $now = $script:frameSw.Elapsed.TotalSeconds; $p = @($g.P | Where-Object { $now - $_[0] -lt 0.1 })
      $v = if ($p.Count -ge 2 -and $p[-1][0] - $p[0][0] -gt 0.005) { ($p[-1][1] - $p[0][1]) / ($p[-1][0] - $p[0][0]) } else { 0.0 }   # px/s; held still = 0
      $u.V = $v; Set-TimerSetMin (Get-TimerMinAt ($u.P + $v * 0.2)) })   # where the flick would coast to (iOS scroll projection, rate 0.995)
    $row = New-Object Windows.Controls.Grid; $row.Margin = New-Object Windows.Thickness 0, ($islH * 0.2), 0, 0
    $sb = New-Object Windows.Controls.Border; $sb.CornerRadius = New-Object Windows.CornerRadius ($islH * 0.3); $sb.Background = New-Brush '#5CFF9F0A'
    $sb.Padding = New-Object Windows.Thickness ($islH * 0.38), ($islH * 0.16), ($islH * 0.38), ($islH * 0.16); $sb.HorizontalAlignment = 'Left'; $sb.VerticalAlignment = 'Center'; $sb.Cursor = 'Hand'
    $sl = New-ActText 'Start Timer' $tmOrange; $sl.FontSize = $islH * 0.3; $sb.Child = $sl
    $sb.Add_MouseLeftButtonUp({ $_.Handled = $true; Start-NotchTimer ($script:tmSetMin * 60); Show-TimerX })
    $tx = New-ActText '' $tmOrange; $tx.FontSize = $islH * 0.8; $tx.FontWeight = 'Normal'; $tx.HorizontalAlignment = 'Right'; $tx.VerticalAlignment = 'Center'
    [void]$row.Children.Add($sb); [void]$row.Children.Add($tx)
    [void]$st.Children.Add($rc); [void]$st.Children.Add($mkr); [void]$st.Children.Add($row); [void]$b.Children.Add($st)
    $script:tmSetUi = @{ T = $tx; X = $tt; R = $rs; PX = $px; W = $rw; On = $on; Off = $off }
  } 0
  Set-TimerSetMin $script:tmSetMin -Now
}
$actPill.Add_MouseRightButtonUp({ $_.Handled = $true
  if ($script:activity.Kind -eq 'ai-usage') { Close-Activity } elseif ($script:activity.Kind -like 'ai-*') {   # right-click an agent pill: its usage left
    $un = $script:activity.Kind -replace '^ai-(work|appr|done)-' -replace '^claudeapp$', 'claude'; if ($un -in $usageAgents) { Show-AgentUsage $un } else { Show-AgentUsage } }
  elseif ($script:tm) { Show-TimerX } else { Show-TimerSet } })
$tmTick = New-Object Windows.Threading.DispatcherTimer; $tmTick.Interval = [TimeSpan]::FromMilliseconds(250)
$tmTick.Add_Tick({
  if ($script:activity.Kind -ne 'timer') { $script:tmUi = $null }; if ($script:activity.Kind -ne 'timer-x') { $script:tmX = $null }
  $t = $script:tm
  if ($t -and -not $t.Paused -and -not $t.Done -and ($t.End - (Get-Date)).TotalSeconds -le 0) {
    # ran out: to the front of the queue, "Done" in the centre, chime until stopped
    $t.Done = $true; $t.DoneAt = Get-Date; $script:tmChimeAt = [datetime]::MinValue; Write-Log 'timer: done'
    if ($script:ongSince) { $script:ongSince['timer'] = Get-Date }; $script:pinned = $null
    if ($script:activity.Kind -notin 'timer', 'timer-x') { if ($script:activity.Open -and $script:activity.Kind -notin 'media', 'prog' -and $script:activity.Kind -notlike 'ai-work-*') { } else { Show-Timer } }
  }
  if ($t -and $t.Done) {
    if (((Get-Date) - $t.DoneAt).TotalSeconds -gt 60) { Stop-NotchTimer; return }
    if (((Get-Date) - $script:tmChimeAt).TotalSeconds -ge 2.4) { $script:tmChimeAt = Get-Date; if ($tmAlert) { $tmAlert.Play() } else { Play-Chime } }
    $o = 0.45 + 0.55 * [math]::Abs([math]::Cos(((Get-Date) - $t.DoneAt).TotalSeconds * 2.5)); foreach ($u in $script:tmUi, $script:tmX) { if ($u) { $u.T.Opacity = $o } }
  }
  if ($script:tmUi -or $script:tmX) { Update-TimerUi } })   # started in Start-NotchTimer, stopped in Stop-NotchTimer
# ----- lock screen live activities: dark glass cards under the clock (timer, music, AI agent, progress) -----
# Keyboard focus never leaves the password box; the buttons are Borders (not focusable) and hand focus back.
$lkS = $H / 1080; $script:lkSig = $null; $script:lkUi = @{}; $script:lkDim = 1; $script:lkMdAt = [datetime]::MinValue
function New-LkCard([double]$h) {
  $b = New-Object Windows.Controls.Border; $b.Width = 380 * $lkS; $b.MinHeight = $h; $b.CornerRadius = New-Object Windows.CornerRadius (22 * $lkS)
  $b.Padding = New-Object Windows.Thickness (16 * $lkS); $b
}
# solid card (Apple's timer / live activity on the lock screen): near-black, a hair of translucency, no edge
function Add-LkSolid($c) {
  $c.Background = New-Object Windows.Media.SolidColorBrush (New-Color '#0E0E10' 0xEB)
  $g = New-Object Windows.Controls.Grid; $g.Width = $c.Width; $g.Margin = New-Object Windows.Thickness 0, (10 * $lkS), 0, 0
  $g.RenderTransformOrigin = New-Object Windows.Point 0.5, 0; $g.RenderTransform = New-Object Windows.Media.ScaleTransform 1, 1
  [void]$g.Children.Add($c); $g
}
# frosted glass behind a card (iOS lock screen): the wallpaper right behind it, blurred, under a light tint
# and a thin bright edge. Same "copy what's behind and blur it" idea as the password box.
function Add-LkGlass($c) {
  $r = 22 * $lkS; $pad = 64
  $g = New-Object Windows.Controls.Grid; $g.Width = $c.Width; $g.Margin = New-Object Windows.Thickness 0, (10 * $lkS), 0, 0
  $g.RenderTransformOrigin = New-Object Windows.Point 0.5, 0; $g.RenderTransform = New-Object Windows.Media.ScaleTransform 1, 1
  $vb = New-Object Windows.Media.VisualBrush $bgHost; $vb.ViewboxUnits = 'Absolute'; $vb.Stretch = 'Fill'
  $bl = New-Object Windows.Shapes.Rectangle; $bl.Fill = $vb; $bl.Margin = New-Object Windows.Thickness (-$pad); $bl.Effect = New-Object Windows.Media.Effects.BlurEffect -Property @{ Radius = 4; RenderingBias = 'Performance' }
  # liquid glass: the refraction shader (winl.cs GlassFx) bends the blurred copy near the card's rounded edge.
  # It sits on a holder because the copy already carries the blur effect; no shader (old GPU) = plain frost.
  $hold = New-Object Windows.Controls.Grid; $hold.ClipToBounds = $true; $hold.Margin = $bl.Margin; $bl.Margin = New-Object Windows.Thickness 0; [void]$hold.Children.Add($bl)
  # Same look as the Liquid Glass password box: little blur, a strong bend, the middle darkened so the text reads.
  try { $fx = New-Object FakeLockFx.GlassFx; $fx.Dim = 0.5; $hold.Effect = $fx }
  catch { $bl.Effect.Radius = 22; Write-LogOnce 'glassfx' "lock card: glass shader off: $_" }
  $bl = $hold
  $tn = New-Object Windows.Controls.Border; $tn.CornerRadius = New-Object Windows.CornerRadius $r; $tn.BorderThickness = 1
  $tn.Background = New-Grad (New-Color '#FFFFFF' 0x14) (New-Color '#FFFFFF' 0x08)
  $tn.BorderBrush = New-Grad (New-Color '#FFFFFF' 0x40) (New-Color '#FFFFFF' 0x08)
  [void]$g.Children.Add($bl); [void]$g.Children.Add($tn); [void]$g.Children.Add($c)
  # LayoutUpdated has no sender: a closure carries the card, the brush and the wallpaper host
  $t = @{ G = $g; VB = $vb; K = ''; H = $bgHost; R = $r; FX = $hold.Effect; P = $pad }
  # re-aim the blurred copy at what's behind the card. Layout changes call it, and so does Set-LockCardPositions every
  # time it moves the card (a render move doesn't re-lay-out, so the copy would show the wrong patch of wallpaper)
  $upd = { $q = $t.G; if ($q.ActualWidth -eq 0 -or -not $q.IsVisible) { return }
    # always clipped to its rounded card (Set-LockCardPositions clears clips): the blur layer is bigger than the card
    try { $pt = $q.TransformToVisual($t.H).Transform((New-Object Windows.Point 0, 0)) } catch { return }
    $k = '{0:N1},{1:N1},{2:N0},{3:N0}' -f $pt.X, $pt.Y, $q.ActualWidth, $q.ActualHeight; if ($k -eq $t.K -and $q.Clip) { return }; $t.K = $k
    # the card may be scaled down in the stack: the copy covers its real on-screen size
    try { $sc = $q.TransformToVisual($t.H).Transform((New-Object Windows.Point $q.ActualWidth, 0)).X - $pt.X; $sc = $sc / $q.ActualWidth } catch { $sc = 1.0 }
    $t.VB.Viewbox = New-Object Windows.Rect ($pt.X - $t.P * $sc), ($pt.Y - $t.P * $sc), (($q.ActualWidth + 2 * $t.P) * $sc), (($q.ActualHeight + 2 * $t.P) * $sc)
    if ($t.FX) { $t.FX.SetGeo($q.ActualWidth + 2 * $t.P, $q.ActualHeight + 2 * $t.P, $t.P, $t.R)
      $bd = [math]::Min(44, $q.ActualHeight / 2 - 2); $t.FX.Opt = New-Object Windows.Media.Media3D.Point4D $bd, ($bd * 1.05), 0.7, 0.25 }   # the bend reaches almost to the middle, as on the box
    $q.Clip = New-Object Windows.Media.RectangleGeometry (New-Object Windows.Rect 0, 0, $q.ActualWidth, $q.ActualHeight), $t.R, $t.R }.GetNewClosure()
  $g.Add_LayoutUpdated($upd); $g.Tag = $upd
  $g
}
function New-LkText([string]$t, [double]$sz, [string]$color = '#FFFFFF', [string]$wt = 'SemiBold') {
  $x = New-Object Windows.Controls.TextBlock; $x.Text = $t; $x.FontSize = $sz * $lkS; $x.Foreground = New-Brush $color; $x.FontWeight = $wt
  $x.FontFamily = $actTextFont; $x.TextTrimming = 'CharacterEllipsis'; $x.VerticalAlignment = 'Center'; $x }
function New-LkButton([int]$glyph, [string]$bg, [string]$fg, [double]$d, [scriptblock]$act) {
  $b = New-Object Windows.Controls.Border; $b.Width = $d * $lkS; $b.Height = $d * $lkS; $b.CornerRadius = New-Object Windows.CornerRadius ($d * $lkS / 2)
  $b.Background = $(if ($bg) { New-Brush $bg } else { [Windows.Media.Brushes]::Transparent }); $b.Cursor = 'Hand'; $b.Margin = New-Object Windows.Thickness 0, 0, (8 * $lkS), 0
  $t = New-LkText ([string][char]$glyph) ($d * 0.42) $fg 'Normal'; $t.FontFamily = $actIconFont; $t.HorizontalAlignment = 'Center'; $b.Child = $t; $b.Tag = $act
  $b.Add_PreviewMouseLeftButtonDown({ $_.Handled = $true; try { & $this.Tag } catch { Write-Log "lock card: $_" }; [void]$pw.Focus() }); @{ B = $b; T = $t } }
function New-LkRow { $g = New-Object Windows.Controls.Grid; foreach ($w in 'Auto', '*', 'Auto') { $c = New-Object Windows.Controls.ColumnDefinition
  $c.Width = $(if ($w -eq '*') { New-Object Windows.GridLength 1, 'Star' } else { [Windows.GridLength]::Auto }); $g.ColumnDefinitions.Add($c) }; $g }
function Add-LkCell($g, $el, [int]$col) { [Windows.Controls.Grid]::SetColumn($el, $col); [void]$g.Children.Add($el) }
function Get-LkKeys {
  $k = @()
  if ($script:tm) { $k += 'timer' }
  if ($script:media.Playing -and $script:media.Title) { $script:lkMdAt = Get-Date }
  if ($script:media.Title -and ((Get-Date) - $script:lkMdAt).TotalMinutes -lt 5) { $k += 'media' }   # paused from the card: stays a while
  $wa = Get-WorkingAgent; if ($wa) { $k += "ai-$($wa.Name)" } elseif ($script:doneUntil -and (Get-Date) -lt $script:doneUntil -and $script:aiAn) { $k += "done-$($script:aiAn)" }
  if ($script:progActive -and $script:progActive.Count) { $k += 'prog' }
  # newest first, like the notch (Update-OngoingOrder keeps the start times)
  $sk = @{ timer = 'timer'; media = 'media'; prog = 'prog' }; [void](Update-OngoingOrder)
  $k = @($k | Sort-Object { $n = if ($_ -like 'ai-*') { 'ai' } else { $sk[$_] }; if ($n -and $script:ongSince -and $script:ongSince[$n]) { $script:ongSince[$n] } else { [datetime]::MinValue } } -Descending)
  # in front: an agent waiting for you, then the screen recording; behind: earbuds
  $front = @(); foreach ($kv in $script:agents.GetEnumerator()) { if ($kv.Value.State -in 'approval', 'input') { $front += "appr-$($kv.Key)" } }
  if ($script:rec) { $front += 'rec' }
  $back = @()
  if ($script:bdOn -and $script:bdAt -and ((Get-Date) - $script:bdAt).TotalMinutes -lt 5) { $back += 'buds' }
  @($front) + @($k) + @($back)
}
function New-LkTimer {
  $c = New-LkCard (64 * $lkS); $g = New-LkRow; $l = New-Object Windows.Controls.StackPanel; $l.Orientation = 'Horizontal'
  $pp = New-LkButton 0xE769 '#5CFF9F0A' $tmOrange 38 { Switch-TimerPause }
  $cx = New-LkButton 0xE711 '#40FFFFFF' '#FFFFFF' 38 { Stop-NotchTimer }
  [void]$l.Children.Add($pp.B); [void]$l.Children.Add($cx.B)
  $r = New-Object Windows.Controls.StackPanel; $r.Orientation = 'Horizontal'
  $lb = New-LkText $(if ($script:tm.Name) { $script:tm.Name } else { 'Timer' }) 13 $tmOrange; $lb.VerticalAlignment = 'Bottom'; $lb.Margin = New-Object Windows.Thickness 0, 0, (8 * $lkS), (6 * $lkS)
  $tx = New-LkText '' 34 $tmOrange 'Medium'
  [void]$r.Children.Add($lb); [void]$r.Children.Add($tx); Add-LkCell $g $l 0; Add-LkCell $g $r 2; $c.Child = $g
  $script:lkUi.timer = @{ T = $tx; P = $pp.T; PB = $pp.B }; $c
}
function New-LkMedia {
  # macOS lock-screen player: art, title / artist, live waveform; scrubbable progress; volume, prev, play, next, lyrics (no lyric line: full screen only)
  $c = New-LkCard (150 * $lkS); $sp = New-Object Windows.Controls.StackPanel
  $g = New-LkRow; $d = 48 * $lkS
  $cv = New-Object Windows.Controls.Border; $cv.Width = $d; $cv.Height = $d; $cv.CornerRadius = New-Object Windows.CornerRadius (10 * $lkS); $cv.ClipToBounds = $true; Set-Squircle $cv -Clip
  $im = New-Object Windows.Controls.Image; $im.Stretch = 'UniformToFill'; [Windows.Media.RenderOptions]::SetBitmapScalingMode($im, 'HighQuality')
  $cv.Background = New-Object Windows.Media.ImageBrush; $cv.Child = $im
  $cv.Cursor = 'Hand'; $cv.Add_PreviewMouseLeftButtonDown({ $_.Handled = $true; Set-MusicMode 1; [void]$pw.Focus() })   # cover: full-screen album view
  $mid = New-Object Windows.Controls.StackPanel; $mid.Margin = New-Object Windows.Thickness (12 * $lkS), 0, (8 * $lkS), 0; $mid.VerticalAlignment = 'Center'
  $ti = New-LkText '' 15 '#FFFFFF' 'Bold'; $ar = New-LkText '' 13 '#D9FFFFFF' 'Normal'; [void]$mid.Children.Add($ti); [void]$mid.Children.Add($ar)
  $wv = New-Object Windows.Controls.Border; $wv.VerticalAlignment = 'Center'; $wv.Margin = New-Object Windows.Thickness 0, 0, (4 * $lkS), 0
  Add-LkCell $g $cv 0; Add-LkCell $g $mid 1; Add-LkCell $g $wv 2; [void]$sp.Children.Add($g)
  # progress: elapsed - bar - remaining. The bar takes a press and a drag (seeks on release), with a taller hit area
  $body = New-Object Windows.Controls.StackPanel
  $pr = New-LkRow; $pr.Margin = New-Object Windows.Thickness 0, (10 * $lkS), 0, 0
  $e = New-LkText '' 11 '#D9FFFFFF' 'Normal'; $rm = New-LkText '' 11 '#D9FFFFFF' 'Normal'
  $hit = New-Object Windows.Controls.Border; $hit.Background = [Windows.Media.Brushes]::Transparent; $hit.Height = 18 * $lkS; $hit.Cursor = 'Hand'; $hit.Margin = New-Object Windows.Thickness (8 * $lkS), 0, (8 * $lkS), 0
  $bar = New-Object Windows.Controls.Grid; $bar.Height = 5 * $lkS; $bar.VerticalAlignment = 'Center'; $hit.Child = $bar
  $tr = New-Object Windows.Controls.Border; $tr.Background = New-Brush '#33FFFFFF'; $tr.CornerRadius = New-Object Windows.CornerRadius (2.5 * $lkS)
  $fl = New-Object Windows.Controls.Border; $fl.Background = New-Brush '#E6FFFFFF'; $fl.CornerRadius = $tr.CornerRadius
  $fl.RenderTransformOrigin = New-Object Windows.Point 0, 0.5; $fs = New-Object Windows.Media.ScaleTransform 0, 1; $fl.RenderTransform = $fs
  [void]$bar.Children.Add($tr); [void]$bar.Children.Add($fl)
  $hit.Add_PreviewMouseLeftButtonDown({ $_.Handled = $true; [void]$this.CaptureMouse(); $script:lkDrag = [math]::Max(0.0, [math]::Min(1.0, $_.GetPosition($this).X / $this.ActualWidth)); Update-LkCards })
  $hit.Add_MouseMove({ if ($null -ne $script:lkDrag -and $this.IsMouseCaptured) { $script:lkDrag = [math]::Max(0.0, [math]::Min(1.0, $_.GetPosition($this).X / $this.ActualWidth)); Update-LkCards } })
  $hit.Add_PreviewMouseLeftButtonUp({ $_.Handled = $true; $this.ReleaseMouseCapture(); $fr = $script:lkDrag; $script:lkDrag = $null
    if ($null -ne $fr -and [double]$script:media.End -gt 0) { Seek-Media ($fr * [double]$script:media.End) }; [void]$pw.Focus() })
  Add-LkCell $pr $e 0; Add-LkCell $pr $hit 1; Add-LkCell $pr $rm 2; [void]$body.Children.Add($pr)
  # controls: volume left, transport centred, audio output right
  $bt = New-Object Windows.Controls.Grid; $bt.Margin = New-Object Windows.Thickness 0, (6 * $lkS), 0, 0
  foreach ($w in 'Auto', '*', 'Auto', '*', 'Auto') { $cd = New-Object Windows.Controls.ColumnDefinition
    $cd.Width = $(if ($w -eq '*') { New-Object Windows.GridLength 1, 'Star' } else { [Windows.GridLength]::Auto }); $bt.ColumnDefinitions.Add($cd) }
  $vo = New-LkButton 0xE767 $null '#CCFFFFFF' 30 { Show-LkVolume $true }; $vo.B.Margin = New-Object Windows.Thickness 0
  $ot = New-LkButton 0xE8D6 $null '#CCFFFFFF' 30 { Set-MusicMode 2; [void]$pw.Focus() };   # lyrics show only full screen: opens the lyrics view (dim when lyrics are off, Update-LkCards) $ot.B.Margin = New-Object Windows.Thickness 0
  $ctl = New-Object Windows.Controls.StackPanel; $ctl.Orientation = 'Horizontal'
  $pv = New-LkButton 0xE892 $null '#FFFFFF' 36 { Invoke-Media 'prev' }
  $pl = New-LkButton 0xE769 $null '#FFFFFF' 40 { Invoke-Media 'toggle'; $script:media.Playing = -not $script:media.Playing }
  $nx = New-LkButton 0xE893 $null '#FFFFFF' 36 { Invoke-Media 'next' }
  foreach ($x in $pv, $pl, $nx) { $x.B.Margin = New-Object Windows.Thickness (6 * $lkS), 0, (6 * $lkS), 0; [void]$ctl.Children.Add($x.B) }
  Add-LkCell $bt $vo.B 0; Add-LkCell $bt $ctl 2; Add-LkCell $bt $ot.B 4
  # volume row: takes the controls' place when the volume icon is pressed (Show-LkVolume). Mute, slider, 0-100
  $vr = New-LkRow; $vr.Opacity = 0; $vr.Visibility = 'Collapsed'
  $mu = New-LkButton 0xE767 $null '#FFFFFF' 30 { $m = $false; $v = [single]0; if ([WinAudio]::TryGetVolume([ref]$v, [ref]$m)) { [void][WinAudio]::SetMuted(-not $m); Show-LkVolume $true } }
  $mu.B.Margin = New-Object Windows.Thickness 0
  $vh = New-Object Windows.Controls.Border; $vh.Background = [Windows.Media.Brushes]::Transparent; $vh.Height = 26 * $lkS; $vh.Cursor = 'Hand'; $vh.Margin = New-Object Windows.Thickness (8 * $lkS), 0, (10 * $lkS), 0
  $vb2 = New-Object Windows.Controls.Grid; $vb2.Height = 7 * $lkS; $vb2.VerticalAlignment = 'Center'; $vh.Child = $vb2
  $vt = New-Object Windows.Controls.Border; $vt.Background = New-Brush '#33FFFFFF'; $vt.CornerRadius = New-Object Windows.CornerRadius (3.5 * $lkS)
  $vf = New-Object Windows.Controls.Border; $vf.Background = New-Brush '#F2FFFFFF'; $vf.CornerRadius = $vt.CornerRadius
  $vf.RenderTransformOrigin = New-Object Windows.Point 0, 0.5; $vs = New-Object Windows.Media.ScaleTransform 0, 1; $vf.RenderTransform = $vs
  [void]$vb2.Children.Add($vt); [void]$vb2.Children.Add($vf)
  $setV = { param($el, $ev) $fr = [math]::Max(0.0, [math]::Min(1.0, $ev.GetPosition($el).X / $el.ActualWidth)); [void][WinAudio]::SetVolume([float]$fr); Show-LkVolume $true }
  $vh.Tag = $setV
  $vh.Add_PreviewMouseLeftButtonDown({ $_.Handled = $true; [void]$this.CaptureMouse(); & $this.Tag $this $_ })
  $vh.Add_MouseMove({ if ($this.IsMouseCaptured) { & $this.Tag $this $_ } })
  $vh.Add_PreviewMouseLeftButtonUp({ $_.Handled = $true; $this.ReleaseMouseCapture(); [void]$pw.Focus() })
  $vn = New-LkText '' 13 '#FFFFFF' 'SemiBold'; $vn.MinWidth = 26 * $lkS; $vn.TextAlignment = 'Right'
  Add-LkCell $vr $mu.B 0; Add-LkCell $vr $vh 1; Add-LkCell $vr $vn 2
  $bh = New-Object Windows.Controls.Grid; $bh.Margin = $bt.Margin; $bt.Margin = New-Object Windows.Thickness 0
  [void]$bh.Children.Add($bt); [void]$bh.Children.Add($vr); [void]$body.Children.Add($bh)
  [void]$sp.Children.Add($body)
  $c.Child = $sp; $script:lkUi.media = @{ CV = $cv; I = $im; Ti = $ti; Ar = $ar; P = $pl.T; E = $e; R = $rm; F = $fs; W = $wv; WP = $null; Vo = $vo; Ot = $ot; Ctl = $bt; VR = $vr; VM = $mu.T; VS = $vs; VN = $vn }; $c
}
# volume morph on the lock player: the control row cross-fades (with a little scale) into the volume row, which
# goes back after 4 s without a touch or on a press outside it. $on = $true also refreshes the readout and restarts the wait.
$script:lkVolT = New-Object Windows.Threading.DispatcherTimer; $script:lkVolT.Interval = [TimeSpan]::FromSeconds(4)
$script:lkVolT.Add_Tick({ $script:lkVolT.Stop(); Show-LkVolume $false })
# a press anywhere outside the volume row puts the controls back
$win.Add_PreviewMouseDown({ if (-not $script:lkVolT.IsEnabled -or -not $script:lkUi.media) { return }
  $o = $_.OriginalSource; if ($o -is [Windows.Media.Visual] -and $script:lkUi.media.VR.IsAncestorOf($o)) { return }; Show-LkVolume $false })
# ----- full-screen music on the lock screen: 0 = normal, 1 = big centred cover, 2 = cover left + synced lyrics right -----
$script:muMode = 0; $script:muActOff = $false; $script:muUi = $null
function Set-MusicActivityHidden([bool]$hidden) {
  $script:muActOff = $hidden
  if ($actWin) { $actWin.Opacity = if ($hidden) { 0 } else { 1 } }
}
function Build-Music {
  if ($script:muUi) { return }
  $mb = & $f MusicBody; $cd = $H * 0.30
  $pl = New-Object Windows.Controls.StackPanel; $pl.HorizontalAlignment = 'Center'; $pl.VerticalAlignment = 'Top'; $pl.Margin = New-Object Windows.Thickness 0, ($H * 0.265), 0, 0
  $pt = New-Object Windows.Media.TranslateTransform; $pl.RenderTransform = $pt
  # BitmapCache: the shadow (and each blurred lyric line) is drawn once, not again on every repaint of the layered
  # lock window; full-screen repaints with live effects were slow enough to let the notch pill show through (blink)
  $sh = New-Object Windows.Controls.Grid; $sh.Effect = New-Object Windows.Media.Effects.DropShadowEffect -Property @{ BlurRadius = 50; ShadowDepth = 12; Direction = 270; Opacity = 0.45 }
  $sh.CacheMode = New-Object Windows.Media.BitmapCache
  $cv = New-Object Windows.Controls.Border; $cv.Width = $cd; $cv.Height = $cd; $cv.CornerRadius = New-Object Windows.CornerRadius (14 * $lkS); $cv.Background = New-Brush '#33FFFFFF'
  $im = New-Object Windows.Controls.Image; $im.Stretch = 'UniformToFill'; [Windows.Media.RenderOptions]::SetBitmapScalingMode($im, 'HighQuality')
  $cv.Child = $im; $cv.Clip = New-Object Windows.Media.RectangleGeometry (New-Object Windows.Rect 0, 0, $cd, $cd), (14 * $lkS), (14 * $lkS)
  $cv.Cursor = 'Hand'; $cv.Add_PreviewMouseLeftButtonDown({ $_.Handled = $true; Set-MusicMode 0; [void]$pw.Focus() })   # cover again: back to the lock screen
  [void]$sh.Children.Add($cv); [void]$pl.Children.Add($sh)
  # a copy of the cover flies between the lock card's thumbnail and here (Set-MusicMode) in MusicFly, above the cards:
  # placed on this cover's spot, scaled about its centre, then moved
  $sh.HorizontalAlignment = 'Center'
  $fy = & $f MusicFly; $fy.Width = $cd; $fy.Height = $cd; $fy.Background = New-Brush '#33FFFFFF'
  $fy.Effect = New-Object Windows.Media.Effects.DropShadowEffect -Property @{ BlurRadius = 30; ShadowDepth = 8; Direction = 270; Opacity = 0.35 }
  $fi = New-Object Windows.Controls.Image; $fi.Stretch = 'UniformToFill'; [Windows.Media.RenderOptions]::SetBitmapScalingMode($fi, 'HighQuality'); $fy.Child = $fi
  $fy.Clip = New-Object Windows.Media.RectangleGeometry (New-Object Windows.Rect 0, 0, $cd, $cd), (14 * $lkS), (14 * $lkS)
  $cs = New-Object Windows.Media.ScaleTransform; $ct = New-Object Windows.Media.TranslateTransform; $tg = New-Object Windows.Media.TransformGroup
  $tg.Children.Add($cs); $tg.Children.Add($ct); $fy.RenderTransform = $tg
  # title, progress and controls: one group that slides out of the card into place below the cover
  $rs = New-Object Windows.Controls.StackPanel; $rt = New-Object Windows.Media.TranslateTransform; $rs.RenderTransform = $rt; [void]$pl.Children.Add($rs)
  $ti = New-LkText '' 20 '#FFFFFF' 'Bold'; $ti.HorizontalAlignment = 'Center'; $ti.MaxWidth = $cd; $ti.Margin = New-Object Windows.Thickness 0, (22 * $lkS), 0, 0
  $ar = New-LkText '' 16 '#A6FFFFFF' 'Normal'; $ar.HorizontalAlignment = 'Center'; $ar.MaxWidth = $cd
  [void]$rs.Children.Add($ti); [void]$rs.Children.Add($ar)
  $pr = New-LkRow; $pr.Width = $cd; $pr.Margin = New-Object Windows.Thickness 0, (16 * $lkS), 0, 0
  $e = New-LkText '' 11 '#99FFFFFF' 'Normal'; $rm = New-LkText '' 11 '#99FFFFFF' 'Normal'
  $hit = New-Object Windows.Controls.Border; $hit.Background = [Windows.Media.Brushes]::Transparent; $hit.Height = 20 * $lkS; $hit.Cursor = 'Hand'; $hit.Margin = New-Object Windows.Thickness (8 * $lkS), 0, (8 * $lkS), 0
  $bar = New-Object Windows.Controls.Grid; $bar.Height = 5 * $lkS; $bar.VerticalAlignment = 'Center'; $hit.Child = $bar
  $tr = New-Object Windows.Controls.Border; $tr.Background = New-Brush '#33FFFFFF'; $tr.CornerRadius = New-Object Windows.CornerRadius (2.5 * $lkS)
  $fl = New-Object Windows.Controls.Border; $fl.Background = New-Brush '#E6FFFFFF'; $fl.CornerRadius = $tr.CornerRadius
  $fl.RenderTransformOrigin = New-Object Windows.Point 0, 0.5; $fs = New-Object Windows.Media.ScaleTransform 0, 1; $fl.RenderTransform = $fs
  [void]$bar.Children.Add($tr); [void]$bar.Children.Add($fl)
  # press and drag to scrub, seeks on release (same as the card's bar, shares $script:lkDrag)
  $hit.Add_PreviewMouseLeftButtonDown({ $_.Handled = $true; [void]$this.CaptureMouse(); $script:lkDrag = [math]::Max(0.0, [math]::Min(1.0, $_.GetPosition($this).X / $this.ActualWidth)); Update-Music })
  $hit.Add_MouseMove({ if ($null -ne $script:lkDrag -and $this.IsMouseCaptured) { $script:lkDrag = [math]::Max(0.0, [math]::Min(1.0, $_.GetPosition($this).X / $this.ActualWidth)); Update-Music } })
  $hit.Add_PreviewMouseLeftButtonUp({ $_.Handled = $true; $this.ReleaseMouseCapture(); $fr = $script:lkDrag; $script:lkDrag = $null
    if ($null -ne $fr -and [double]$script:media.End -gt 0) { Seek-Media ($fr * [double]$script:media.End) }; [void]$pw.Focus() })
  Add-LkCell $pr $e 0; Add-LkCell $pr $hit 1; Add-LkCell $pr $rm 2; [void]$rs.Children.Add($pr)
  $ctl = New-Object Windows.Controls.StackPanel; $ctl.Orientation = 'Horizontal'; $ctl.HorizontalAlignment = 'Center'; $ctl.Margin = New-Object Windows.Thickness 0, (10 * $lkS), 0, 0
  $pv = New-LkButton 0xE892 $null '#FFFFFF' 46 { Invoke-Media 'prev' }
  $pp = New-LkButton 0xE769 $null '#FFFFFF' 54 { Invoke-Media 'toggle'; $script:media.Playing = -not $script:media.Playing }
  $nx = New-LkButton 0xE893 $null '#FFFFFF' 46 { Invoke-Media 'next' }
  $lyB = New-LkButton 0xE8D6 $null '#FFFFFF' 40 { Set-MusicMode $(if ($script:muMode -eq 2) { 1 } else { 2 }) }   # lyrics view on / off
  foreach ($x in $pv, $pp, $nx, $lyB) { $x.B.Margin = New-Object Windows.Thickness (12 * $lkS), 0, (12 * $lkS), 0; [void]$ctl.Children.Add($x.B) }
  [void]$rs.Children.Add($ctl); [void]$mb.Children.Add($pl)
  # lyrics: a clipped box on the right; the lines scroll so the current one sits 40% down
  $lw = $W * 0.38; $lh = $H * 0.5
  $lb = New-Object Windows.Controls.Canvas; $lb.Width = $lw; $lb.Height = $lh; $lb.HorizontalAlignment = 'Left'; $lb.VerticalAlignment = 'Top'
  $lb.Margin = New-Object Windows.Thickness ($W * 0.52), ($H * 0.265), 0, 0; $lb.ClipToBounds = $true; $lb.Opacity = 0; $lb.IsHitTestVisible = $false
  $ls = New-Object Windows.Controls.StackPanel; $ls.Width = $lw; $lt = New-Object Windows.Media.TranslateTransform; $ls.RenderTransform = $lt
  [void]$lb.Children.Add($ls); [void]$mb.Children.Add($lb)
  $script:muUi = @{ PL = $pl; PT = $pt; SH = $sh; FY = $fy; FI = $fi; CS = $cs; CT = $ct; CL = $fy.Clip; CD = $cd; RS = $rs; RT = $rt; I = $im; Ti = $ti; Ar = $ar; E = $e; R = $rm; F = $fs; P = $pp.T; LY = $lyB.T; LB = $lb; LS = $ls; LT = $lt; Lines = $null; Idx = -9; Cover = $null }
}
function Set-MusicMode([int]$n, [switch]$Snap) {
  if ($n -gt 0 -and -not $script:media.Title) { $n = 0 }
  if ($n -eq $script:muMode) { return }
  Build-Music; $u = $script:muUi; $old = $script:muMode; $script:muMode = $n; Write-Log "lock music view: $n"
  if ($n -eq 2 -and -not $script:lyOn) { Switch-Lyrics }
  # the notch pill window sits under the lock's notch; the full-screen view repaints the whole layered lock window,
  # and between repaints that pill flashed through over the lock icon. Fully see-through while a music view is up
  # (back only once the close has landed, Complete-MusicClose)
  if ($n -gt 0 -and -not $script:muActOff) { Set-MusicActivityHidden $true }
  $OP = [Windows.UIElement]::OpacityProperty; $XP = [Windows.Media.TranslateTransform]::XProperty; $YP = [Windows.Media.TranslateTransform]::YProperty
  $SX = [Windows.Media.ScaleTransform]::ScaleXProperty; $SY = [Windows.Media.ScaleTransform]::ScaleYProperty
  $RX = [Windows.Media.RectangleGeometry]::RadiusXProperty; $RY = [Windows.Media.RectangleGeometry]::RadiusYProperty
  $sp = New-Object Spring; $st = New-Object SpringSettle; $px = if ($n -eq 2) { -$W * 0.21 } else { 0 }
  $u.LB.BeginAnimation($OP, (New-Anim $u.LB.Opacity $(if ($n -eq 2) { 1 } else { 0 }) $(if ($n -eq 2) { 300 } else { 100 }) $(if ($n -eq 2) { 120 } else { 0 })))
  $u.LY.Opacity = $(if ($n -eq 2) { 1 } else { 0.45 })
  # lyrics view: the background blurs once the cover has moved left; back to album: sharp again straight away
  $bl = & $f MusicBlur; $bl.BeginAnimation($OP, $(if ($n -eq 2) { New-Anim $bl.Opacity 1 420 380 } else { New-Anim $bl.Opacity 0 260 }))
  if ($old -gt 0 -and $n -gt 0) { $u.PT.BeginAnimation($XP, (New-Keys @(@(0,$u.PT.X), @(560,$px,$sp)))); return }   # album <-> lyrics: the cover slides
  # lock card <-> full screen (as the reference video): the cover pops out of the card's thumbnail and grows into its
  # place while the rest of the player slides out of the card below it; closing shrinks it back onto the thumbnail
  $mu = & $f Music; $bk = & $f MusicBack; $m = $script:lkUi.media
  if ($n -gt 0) { $mu.Visibility = 'Visible'; Update-Music; $u.PT.BeginAnimation($XP, $null); $u.PT.X = $px; $mu.UpdateLayout() }
  if ($Snap) { Set-LkDim; $bk.BeginAnimation($OP, $null); $bk.Opacity = 0; Complete-MusicClose; return }   # lock going away: no flight
  # the thumbnail relative to the cover's resting place (layout offsets, so the flight's own transform is left out)
  $cd = $u.CD; $k = 1.0; $dx = 0.0; $dy = 0.0; $th = $cd
  $ox = $u.PT.X; $oy = 0.0; foreach ($el in (& $f MusicBody), $u.PL, $u.SH) { $o = [Windows.Media.VisualTreeHelper]::GetOffset($el); $ox += $o.X; $oy += $o.Y }
  [Windows.Controls.Canvas]::SetLeft($u.FY, $ox); [Windows.Controls.Canvas]::SetTop($u.FY, $oy); $u.FI.Source = $u.I.Source
  $u.FY.Visibility = 'Visible'; $u.SH.Opacity = 0   # the copy above the cards flies; the real cover shows once it has landed
  if ($m) { try {
    $r = $m.CV.TransformToVisual($mu).TransformBounds((New-Object Windows.Rect 0, 0, $m.CV.ActualWidth, $m.CV.ActualHeight))
    $cy = $r.Y - (& $f CardsMove).Y   # closing: the cards settle back to 0 while the cover flies
    if ($r.Width -gt 0) { $k = $r.Width / $cd; $th = $r.Height; $dx = $r.X + $r.Width / 2 - ($ox + $cd / 2); $dy = $cy + $r.Height / 2 - ($oy + $cd / 2) }
  } catch { Write-Log "music cover flight: $_" } }
  $rad = 14 * $lkS; $rad0 = 10 * $lkS / $k   # the thumbnail's own corner, seen through the scale
  $ty = $dy + ($th - $cd) / 2   # the player's top follows the cover's bottom edge
  if ($n -gt 0) {
    if ($m) { $m.CV.Opacity = 0 }; Set-LkDim 120   # the card gets out of the way at once: the cover grows out from under it
    $bk.BeginAnimation($OP, (New-Anim 0 1 220))
    foreach ($p in $SX, $SY) { $u.CS.BeginAnimation($p, (New-Keys @(@(0,$k), @(460,1,$st)))) }
    $u.CT.BeginAnimation($YP, (New-Keys @(@(0,$dy), @(460,0,$st))))
    $a = New-Keys @(@(0,$dx), @(460,0,$st)); $a.Add_Completed({ Complete-MusicOpen }); $u.CT.BeginAnimation($XP, $a)
    foreach ($p in $RX, $RY) { $u.CL.BeginAnimation($p, (New-Keys @(@(0,$rad0), @(460,$rad,$st)))) }
    $u.RT.BeginAnimation($XP, (New-Keys @(@(0,$dx), @(520,0,$st)))); $u.RT.BeginAnimation($YP, (New-Keys @(@(0,$ty), @(520,0,$st))))
    $u.RS.BeginAnimation($OP, (New-Keys @(@(0,0), @(80,0), @(300,1))))
  } else {
    if ($m) { $m.CV.Opacity = 0 }   # (a card rebuilt meanwhile comes with its thumbnail showing)
    $bk.BeginAnimation($OP, (New-Anim $bk.Opacity 0 300)); Set-LkDim 200 160   # the card fades back in under the cover as it lands
    $u.RS.BeginAnimation($OP, (New-Anim $u.RS.Opacity 0 120))
    $u.RT.BeginAnimation($XP, (New-Keys @(@(0,$u.RT.X), @(380,$dx,$st)))); $u.RT.BeginAnimation($YP, (New-Keys @(@(0,$u.RT.Y), @(380,$ty,$st))))
    foreach ($p in $SX, $SY) { $u.CS.BeginAnimation($p, (New-Keys @(@(0,$u.CS.ScaleX), @(380,$k,$st)))) }
    foreach ($p in $RX, $RY) { $u.CL.BeginAnimation($p, (New-Keys @(@(0,$u.CL.RadiusX), @(380,$rad0,$st)))) }
    $u.CT.BeginAnimation($YP, (New-Keys @(@(0,$u.CT.Y), @(380,$dy,$st))))
    $a = New-Keys @(@(0,$u.CT.X), @(380,$dx,$st)); $a.Add_Completed({ Complete-MusicClose }); $u.CT.BeginAnimation($XP, $a)
  }
}
# the flying copy has landed: the real cover takes over (unless it is already on its way back)
function Complete-MusicOpen { if ($script:muMode -gt 0) { $script:muUi.SH.Opacity = 1; $script:muUi.FY.Visibility = 'Collapsed' } }
# the cover has landed on the card: the card's own thumbnail takes over, the full-screen layer goes and resets
function Complete-MusicClose {
  if ($script:muMode -ne 0) { return }   # opened again meanwhile
  $u = $script:muUi; (& $f Music).Visibility = 'Collapsed'; $u.FY.Visibility = 'Collapsed'; $u.SH.Opacity = 1
  foreach ($t in @(@($u.CS, [Windows.Media.ScaleTransform]::ScaleXProperty, 1), @($u.CS, [Windows.Media.ScaleTransform]::ScaleYProperty, 1),
      @($u.CT, [Windows.Media.TranslateTransform]::XProperty, 0), @($u.CT, [Windows.Media.TranslateTransform]::YProperty, 0),
      @($u.RT, [Windows.Media.TranslateTransform]::XProperty, 0), @($u.RT, [Windows.Media.TranslateTransform]::YProperty, 0),
      @($u.PT, [Windows.Media.TranslateTransform]::XProperty, 0), @($u.CL, [Windows.Media.RectangleGeometry]::RadiusXProperty, (14 * $lkS)),
      @($u.CL, [Windows.Media.RectangleGeometry]::RadiusYProperty, (14 * $lkS)), @($u.RS, [Windows.UIElement]::OpacityProperty, 1))) {
    $t[0].BeginAnimation($t[1], $null); $t[0].SetValue($t[1], [double]$t[2]) }
  if ($script:lkUi.media) { $script:lkUi.media.CV.Opacity = 1 }
  if ($script:muActOff) { Set-MusicActivityHidden $false }
}
# the cover blurred once into a 160 px bitmap (zoomed a little so the blur doesn't fade the edges); the Image
# stretches it to full screen smoothly, so there's no per-frame full-screen blur
function Get-SmallCover($src) {
  try { $n = 160; $im = New-Object Windows.Controls.Image; $im.Source = $src; $im.Stretch = 'UniformToFill'; $im.Width = $n * 1.4; $im.Height = $n * 1.4
    $im.Effect = New-Object Windows.Media.Effects.BlurEffect -Property @{ Radius = 18; KernelType = 'Gaussian' }
    $cv = New-Object Windows.Controls.Canvas; $cv.Width = $n; $cv.Height = $n; [Windows.Controls.Canvas]::SetLeft($im, -$n * 0.2); [Windows.Controls.Canvas]::SetTop($im, -$n * 0.2); [void]$cv.Children.Add($im)
    $cv.Measure((New-Object Windows.Size $n, $n)); $cv.Arrange((New-Object Windows.Rect 0, 0, $n, $n)); $cv.UpdateLayout()
    $rt = New-Object Windows.Media.Imaging.RenderTargetBitmap $n, $n, 96, 96, 'Pbgra32'; $rt.Render($cv); $rt.Freeze(); $rt
  } catch { Write-LogOnce 'mubg' "music background: $_"; $src } }
# sharp cover for the full-screen views: Windows only hands over a ~300 px thumbnail, so while a music view is open
# the song is looked up on the iTunes Search API once and its 1200 px artwork used (only when the artist matches)
$script:hiKey = $null; $script:hiTask = $null; $script:hiCover = $null; $script:hiStep = 0
function Update-HiCover {
  $k = "$($script:media.Title)|$($script:media.Artist)"
  if ($k -ne $script:hiKey) { $script:hiKey = $k; $script:hiCover = $null; $script:hiTask = $null; $script:hiStep = 0
    if (-not $script:media.Title) { return }
    try { $q = [Uri]::EscapeDataString("$($script:media.Artist) $($script:media.Title)"); $script:hiTask = $script:lyHttp.GetStringAsync("https://itunes.apple.com/search?media=music&entity=song&limit=5&term=$q"); $script:hiStep = 1 } catch { Write-LogOnce 'hicov' "cover lookup: $_" }
    return }
  $t = $script:hiTask; if (-not $t -or -not $t.IsCompleted) { return }; $script:hiTask = $null
  if ($t.IsFaulted) { Write-Log "cover lookup failed: $($t.Exception.InnerException.Message)"; return }
  try {
    if ($script:hiStep -eq 1) { $a = "$($script:media.Artist)".ToLower()
      $r = @(($t.Result | ConvertFrom-Json).results | Where-Object { $_.artworkUrl100 -and $a -and ("$($_.artistName)".ToLower().Contains($a) -or $a.Contains("$($_.artistName)".ToLower())) }) | Select-Object -First 1
      if ($r) { $script:hiTask = $script:lyHttp.GetByteArrayAsync(($r.artworkUrl100 -replace '100x100bb', '1200x1200bb')); $script:hiStep = 2 } }
    elseif ($script:hiStep -eq 2) { $bi = New-Object Windows.Media.Imaging.BitmapImage; $bi.BeginInit(); $bi.CacheOption = 'OnLoad'
      $bi.StreamSource = New-Object IO.MemoryStream (, $t.Result); $bi.EndInit(); $bi.Freeze(); $script:hiCover = $bi; Write-Log "cover: 1200 px artwork for $($script:media.Title)" }
  } catch { Write-Log "cover lookup: $_" }
}
function Update-Music {
  $u = $script:muUi; if (-not $u) { return }
  Update-HiCover
  $src = if ($script:hiCover) { $script:hiCover } elseif ($script:media.Cover) { $script:media.Cover } else { $script:media.Icon }
  if ($u.Cover -ne $src) { $u.Cover = $src; $u.I.Source = $src; (& $f MusicBg).Source = $src; (& $f MusicBlur).Source = $(if ($src) { Get-SmallCover $src } else { $null }) }
  $u.Ti.Text = $script:media.Title; $u.Ar.Text = $script:media.Artist; $u.P.Text = [string][char]$(if ($script:media.Playing) { 0xE769 } else { 0xE768 })
  $p = Get-MediaPos; $e = [double]$script:media.End; $dr = $null -ne $script:lkDrag -and $e -gt 0; if ($dr) { $p = $script:lkDrag * $e }; $tx = Format-Secs $p
  if ($dr -or $u.E.Text -ne $tx) { $u.E.Text = $tx; $u.R.Text = '-' + (Format-Secs ([math]::Max(0, $e - $p))); $u.F.ScaleX = $(if ($e -gt 0) { $p / $e } else { 0 }) }   # repaint once a second, not every tick
  if ($script:muMode -ne 2) { return }
  # lyrics: rebuilt when the song's lines change; the current line crisp and bright, the rest dim and softly blurred
  $ll = $script:lyLines
  if (-not [object]::ReferenceEquals($ll, $u.Lines)) { $u.Lines = $ll; $u.Idx = -9; $u.LS.Children.Clear(); $u.LT.Y = 0
    $src2 = if ($ll) { @($ll | ForEach-Object { if ($_.L) { $_.L } else { [string][char]0x266A } }) } else { @($(if ($script:lyOn) { 'No lyrics for this song' } else { 'Lyrics are off' })) }
    foreach ($t in $src2) { $x = New-Object Windows.Controls.TextBlock; $x.Text = $t; $x.FontSize = 30 * $lkS; $x.FontWeight = 'Bold'; $x.FontFamily = $actTextFont
      $x.Foreground = [Windows.Media.Brushes]::White; $x.TextWrapping = 'Wrap'; $x.Margin = New-Object Windows.Thickness 0, 0, 0, (20 * $lkS); $x.Opacity = 0.35
      $x.CacheMode = New-Object Windows.Media.BitmapCache; [void]$u.LS.Children.Add($x) }
    $u.LS.UpdateLayout() }
  $i = $(if ($ll) { Get-LyIdx } else { 0 }); if ($i -eq $u.Idx) { return }; $u.Idx = $i
  $n = $u.LS.Children.Count
  for ($k = 0; $k -lt $n; $k++) { $x = $u.LS.Children[$k]; $dd = [math]::Abs($k - $i)
    if ($k -eq $i) { $x.Effect = $null; $x.BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Anim $x.Opacity 1 260)) }
    elseif ($dd -le 8) { $x.Effect = New-Object Windows.Media.Effects.BlurEffect -Property @{ Radius = [math]::Min(5, 1.5 + $dd * 0.6) }; $x.BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Anim $x.Opacity 0.38 260)) }
    else { $x.Effect = $null; $x.BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Anim $x.Opacity 0.2 260)) } }
  $c = $u.LS.Children[[math]::Max(0, [math]::Min($n - 1, $i))]
  $y = try { $c.TranslatePoint((New-Object Windows.Point 0, 0), $u.LS).Y } catch { 0 }
  $sp = New-Object Spring; $u.LT.BeginAnimation([Windows.Media.TranslateTransform]::YProperty, (New-Keys @(@(0,$u.LT.Y), @(620,($u.LB.Height * 0.4 - $y),$sp))))
}
function New-LkAgent([string]$k) {
  # iOS-style live activity (delivery / ride / flight cards): a small header (logo, app, status chip), one big
  # number you read at a glance, what it's doing, and a rail along the bottom (sweeping while it works, full when done)
  $done = $k -like 'done-*'; $n = $k -replace '^(ai|done)-', ''
  $acc = if ($done) { '#34C759' } else { $tmOrange }
  $c = New-LkCard (140 * $lkS); $sp = New-Object Windows.Controls.StackPanel
  # header
  $h = New-LkRow
  $lg = New-AgentLogo $n; $lg.Width = 18 * $lkS; $lg.Height = 18 * $lkS; $lg.Margin = New-Object Windows.Thickness 0, 0, (8 * $lkS), 0
  $who = if ($n -like 'claude*') { 'Claude Code' } else { (Get-Culture).TextInfo.ToTitleCase($n) }
  $nm = New-LkText $who 13 '#D9FFFFFF'
  $chip = New-Object Windows.Controls.Border; $chip.CornerRadius = New-Object Windows.CornerRadius (10 * $lkS); Set-Squircle $chip
  $chip.Padding = New-Object Windows.Thickness (9 * $lkS), (2 * $lkS), (9 * $lkS), (3 * $lkS); $chip.Background = New-Object Windows.Media.SolidColorBrush (New-Color $acc 0x30)
  $chip.Child = New-LkText $(if ($done) { 'Done' } else { 'Working' }) 12 $acc
  Add-LkCell $h $lg 0; Add-LkCell $h $nm 1; Add-LkCell $h $chip 2; [void]$sp.Children.Add($h)
  # big line: elapsed time (or "Finished") in the accent colour, context used on the right when Claude reports it
  $big = New-LkRow; $big.Margin = New-Object Windows.Thickness 0, (10 * $lkS), 0, 0
  $left = New-Object Windows.Controls.StackPanel
  $wa = Get-WorkingAgent
  $bt = New-LkText $(if ($done) { 'Finished' } elseif ($wa) { Format-Elapsed $wa.Since } else { '0:00' }) 30 $acc
  $cap = New-LkText $(if ($done) { 'at ' + (Get-Date).ToString('HH:mm') } else { 'working for' }) 12 '#D9FFFFFF' 'Medium'
  [void]$left.Children.Add($bt); [void]$left.Children.Add($cap); Add-LkCell $big $left 0
  $ctx = $null
  try { $uf = Join-Path $agentDir 'claude-usage.json'
    if ($n -like 'claude*' -and (Test-Path $uf)) { $u = Get-Content $uf -Raw | ConvertFrom-Json; if ($u.context_window -and $u.context_window.used_percentage) { $ctx = [int][double]$u.context_window.used_percentage } } } catch { Write-LogOnce 'ctx' "claude-usage.json unreadable: $_" }
  if ($null -ne $ctx) {
    $right = New-Object Windows.Controls.StackPanel; $right.HorizontalAlignment = 'Right'; $right.VerticalAlignment = 'Bottom'
    $cv = New-LkText "$ctx%" 20 '#FFFFFF'; $cv.HorizontalAlignment = 'Right'; $cc = New-LkText 'context' 12 '#D9FFFFFF' 'Medium'; $cc.HorizontalAlignment = 'Right'
    [void]$right.Children.Add($cv); [void]$right.Children.Add($cc); Add-LkCell $big $right 2 }
  [void]$sp.Children.Add($big)
  # what it's doing (one line)
  $tx = New-LkText $(if ($done) { 'Ready for your next message' } else { Get-AgentDoing $n }) 14 '#E6FFFFFF' 'Normal'
  $tx.Margin = New-Object Windows.Thickness 0, (8 * $lkS), 0, 0; [void]$sp.Children.Add($tx)
  # rail
  $rw = $c.Width - 32 * $lkS
  $rail = New-Object Windows.Controls.Grid; $rail.Height = 4 * $lkS; $rail.Margin = New-Object Windows.Thickness 0, (12 * $lkS), 0, 0; $rail.ClipToBounds = $true
  $tr = New-Object Windows.Controls.Border; $tr.CornerRadius = New-Object Windows.CornerRadius (2 * $lkS); $tr.Background = New-Object Windows.Media.SolidColorBrush (New-Color $acc 0x33)
  [void]$rail.Children.Add($tr)
  $seg = New-Object Windows.Controls.Border; $seg.CornerRadius = $tr.CornerRadius; $seg.HorizontalAlignment = 'Left'
  if ($done) { $seg.Width = $rw; $seg.Background = New-Brush $acc }
  else {   # a bright segment sweeps along the rail: busy, no fake percentage
    $seg.Width = $rw * 0.3
    $gb = New-Object Windows.Media.LinearGradientBrush; $gb.StartPoint = '0,0'; $gb.EndPoint = '1,0'
    foreach ($st in @(@(0x00, 0), @(0xFF, 0.5), @(0x00, 1))) { $gb.GradientStops.Add((New-Object Windows.Media.GradientStop (New-Color $acc $st[0]), $st[1])) }
    $seg.Background = $gb; $mv = New-Object Windows.Media.TranslateTransform; $seg.RenderTransform = $mv
    $sw = New-Object Windows.Media.Animation.SineEase; $sw.EasingMode = 'EaseInOut'
    $a = New-Anim (-$rw * 0.3) $rw 1600 0 $sw; $a.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever
    $mv.BeginAnimation([Windows.Media.TranslateTransform]::XProperty, $a) }
  [void]$rail.Children.Add($seg); [void]$sp.Children.Add($rail)
  $c.Child = $sp
  if (-not $done) { $script:lkUi.ai = @{ N = $n; T = $tx; E = $bt } }
  $c
}
# New-LkInfo: the same layout as the Claude card (header with a status chip, one big glanceable line with a
# caption, one line of detail, a rail), for the recording, approval, charging and earbuds cards
function New-LkInfo($logo, [string]$title, [string]$chip, [string]$acc, [string]$big, [string]$cap, [string]$line, [string]$rail, [double]$pct = 1, $btn = $null) {
  $c = New-LkCard (120 * $lkS); $sp = New-Object Windows.Controls.StackPanel
  $h = New-LkRow
  $logo.Margin = New-Object Windows.Thickness 0, 0, (8 * $lkS), 0; $logo.VerticalAlignment = 'Center'
  $chipB = New-Object Windows.Controls.Border; $chipB.CornerRadius = New-Object Windows.CornerRadius (10 * $lkS); Set-Squircle $chipB
  $chipB.Padding = New-Object Windows.Thickness (9 * $lkS), (2 * $lkS), (9 * $lkS), (3 * $lkS); $chipB.Background = New-Object Windows.Media.SolidColorBrush (New-Color $acc 0x30)
  $chipB.Child = New-LkText $chip 12 $acc
  Add-LkCell $h $logo 0; Add-LkCell $h (New-LkText $title 13 '#D9FFFFFF') 1; Add-LkCell $h $chipB 2; [void]$sp.Children.Add($h)
  $bg = New-LkRow; $bg.Margin = New-Object Windows.Thickness 0, (10 * $lkS), 0, 0
  $left = New-Object Windows.Controls.StackPanel
  $bt = New-LkText $big 30 $acc; $ct = New-LkText $cap 12 '#D9FFFFFF' 'Medium'
  [void]$left.Children.Add($bt); [void]$left.Children.Add($ct); Add-LkCell $bg $left 0
  if ($btn) { $btn.Margin = New-Object Windows.Thickness 0; $btn.VerticalAlignment = 'Center'; Add-LkCell $bg $btn 2 }
  [void]$sp.Children.Add($bg)
  $lt = $null; if ($line) { $lt = New-LkText $line 14 '#E6FFFFFF' 'Normal'; $lt.Margin = New-Object Windows.Thickness 0, (8 * $lkS), 0, 0; [void]$sp.Children.Add($lt) }
  $fs = $null
  if ($rail -ne 'none') {
    $rw = $c.Width - 32 * $lkS
    $rl = New-Object Windows.Controls.Grid; $rl.Height = 4 * $lkS; $rl.Margin = New-Object Windows.Thickness 0, (12 * $lkS), 0, 0; $rl.ClipToBounds = $true
    $tr = New-Object Windows.Controls.Border; $tr.CornerRadius = New-Object Windows.CornerRadius (2 * $lkS); $tr.Background = New-Object Windows.Media.SolidColorBrush (New-Color $acc 0x33); [void]$rl.Children.Add($tr)
    $sg = New-Object Windows.Controls.Border; $sg.CornerRadius = $tr.CornerRadius; $sg.HorizontalAlignment = 'Left'
    if ($rail -eq 'sweep') {
      $sg.Width = $rw * 0.3
      $gb = New-Object Windows.Media.LinearGradientBrush; $gb.StartPoint = '0,0'; $gb.EndPoint = '1,0'
      foreach ($st in @(@(0x00, 0), @(0xFF, 0.5), @(0x00, 1))) { $gb.GradientStops.Add((New-Object Windows.Media.GradientStop (New-Color $acc $st[0]), $st[1])) }
      $sg.Background = $gb; $mv = New-Object Windows.Media.TranslateTransform; $sg.RenderTransform = $mv
      $sw = New-Object Windows.Media.Animation.SineEase; $sw.EasingMode = 'EaseInOut'
      $a = New-Anim (-$rw * 0.3) $rw 1600 0 $sw; $a.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever
      $mv.BeginAnimation([Windows.Media.TranslateTransform]::XProperty, $a)
    } else {   # 'pct': fills to $pct
      $sg.Width = $rw; $sg.Background = New-Brush $acc; $sg.RenderTransformOrigin = New-Object Windows.Point 0, 0.5
      $fs = New-Object Windows.Media.ScaleTransform ([math]::Max(0, [math]::Min(1, $pct))), 1; $sg.RenderTransform = $fs }
    [void]$rl.Children.Add($sg); [void]$sp.Children.Add($rl)
  }
  $c.Child = $sp
  @{ C = $c; Big = $bt; Cap = $ct; Line = $lt; Fill = $fs }
}
function New-LkGlyph([int]$g, [string]$col) { $t = New-LkText ([string][char]$g) 16 $col 'Normal'; $t.FontFamily = $actIconFont; $t }
function New-LkRec {
  $dot = New-Object Windows.Shapes.Ellipse; $dot.Width = 12 * $lkS; $dot.Height = 12 * $lkS; $dot.Fill = New-Brush '#FF453A'
  $soft = New-Object Windows.Media.Animation.SineEase; $soft.EasingMode = 'EaseInOut'
  $pa = New-Anim 1 0.35 700 0 $soft; $pa.AutoReverse = $true; $pa.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever; $dot.BeginAnimation([Windows.UIElement]::OpacityProperty, $pa)
  $stop = New-LkButton 0xE71A '#FF453A' '#FFFFFF' 40 { Stop-Rec }
  $i = New-LkInfo $dot 'Screen Recording' 'REC' '#FF453A' '0:00' 'recording for' 'Saved to your Videos folder when you stop' 'sweep' 1 $stop.B
  $script:lkUi.rec = $i; $i.C
}
function New-LkAppr([string]$n) {
  $inp = $script:agents[$n] -and $script:agents[$n].State -eq 'input'
  $acc = if ($inp) { '#0A84FF' } else { $tmOrange }
  $lg = New-AgentLogo $n; $lg.Width = 18 * $lkS; $lg.Height = 18 * $lkS
  $who = if ($n -like 'claude*') { 'Claude Code' } else { (Get-Culture).TextInfo.ToTitleCase($n) }
  $i = New-LkInfo $lg $who $(if ($inp) { 'Needs input' } else { 'Needs approval' }) $acc 'Waiting for you' ('since ' + (Get-Date).ToString('HH:mm')) $(if ($inp) { 'Claude asked a question: answer it to carry on' } else { 'Allow or deny the action to carry on' }) 'none'
  $i.C
}
function New-LkBuds {
  $b = $script:bdBat; $has = $null -ne $b -and "$b" -ne ''
  $i = New-LkInfo (New-LkGlyph 0xE7F6 '#0A84FF') $(if ($script:bdName) { $script:bdName } else { 'Earbuds' }) 'Connected' '#0A84FF' $(if ($has) { "$b%" } else { 'Connected' }) $(if ($has) { 'battery' } else { 'battery not reported' }) $null $(if ($has) { 'pct' } else { 'none' }) $(if ($has) { [double]$b / 100 } else { 1 })
  $i.C
}
function New-LkProg {
  $c = New-LkCard (64 * $lkS); $g = New-LkRow
  $im = New-Object Windows.Controls.Image; $im.Width = 36 * $lkS; $im.Height = 36 * $lkS; $im.Margin = New-Object Windows.Thickness 0, 0, (12 * $lkS), 0
  $mid = New-Object Windows.Controls.StackPanel; $mid.VerticalAlignment = 'Center'; $nm = New-LkText '' 14
  $bar = New-Object Windows.Controls.Grid; $bar.Height = 5 * $lkS; $bar.Margin = New-Object Windows.Thickness 0, (7 * $lkS), (10 * $lkS), 0
  $tr = New-Object Windows.Controls.Border; $tr.Background = New-Brush '#3334C759'; $tr.CornerRadius = New-Object Windows.CornerRadius (2.5 * $lkS)
  $fl = New-Object Windows.Controls.Border; $fl.Background = New-Brush '#34C759'; $fl.CornerRadius = $tr.CornerRadius
  $fl.RenderTransformOrigin = New-Object Windows.Point 0, 0.5; $fs = New-Object Windows.Media.ScaleTransform 0, 1; $fl.RenderTransform = $fs
  [void]$bar.Children.Add($tr); [void]$bar.Children.Add($fl); [void]$mid.Children.Add($nm); [void]$mid.Children.Add($bar)
  $pc = New-LkText '' 15 '#34C759' 'Medium'
  Add-LkCell $g $im 0; Add-LkCell $g $mid 1; Add-LkCell $g $pc 2; $c.Child = $g
  $script:lkUi.prog = @{ I = $im; N = $nm; F = $fs; P = $pc }; $c
}
function Update-LkCards {
  $u = $script:lkUi
  if ($u.timer -and $script:tm) { $u.timer.T.Text = $(if ($script:tm.Done) { 'Done' } else { Format-Timer (Get-TimerLeft) }); $u.timer.T.Opacity = $(if ($script:tm.Paused) { 0.55 } else { 1 }); $u.timer.PB.Visibility = $(if ($script:tm.Done) { 'Collapsed' } else { 'Visible' })
    $u.timer.P.Text = [string][char]$(if ($script:tm.Paused) { 0xE768 } else { 0xE769 }) }
  if ($u.media) { $m = $u.media; $src = if ($script:media.Cover) { $script:media.Cover } else { $script:media.Icon }; if ($m.I.Source -ne $src) { $m.I.Source = $src }
    $m.Ot.T.Opacity = $(if ($script:lyOn) { 1 } else { 0.4 })
    $m.Ti.Text = $script:media.Title; $m.Ar.Text = $script:media.Artist; $m.P.Text = [string][char]$(if ($script:media.Playing) { 0xE769 } else { 0xE768 })
    # waveform: rebuilt only when play state flips (New-MediaWave starts or freezes its bars from media playing state)
    if ($m.WP -ne [bool]$script:media.Playing) { $m.WP = [bool]$script:media.Playing; $m.W.Child = New-MediaWave (18 * $lkS) }
    $p = Get-MediaPos; $e = [double]$script:media.End; if ($null -ne $script:lkDrag -and $e -gt 0) { $p = $script:lkDrag * $e }
    $m.E.Text = Format-Secs $p; $m.R.Text = '-' + (Format-Secs ([math]::Max(0, $e - $p))); $m.F.ScaleX = $(if ($e -gt 0) { $p / $e } else { 0 }) }
  if ($u.ai) { $wa = Get-WorkingAgent; if ($wa) { $u.ai.E.Text = Format-Elapsed $wa.Since; $u.ai.T.Text = Get-AgentDoing $u.ai.N } }
  if ($u.rec -and $script:rec -and $script:recStart) { $u.rec.Big.Text = Format-Elapsed $script:recStart }
  if ($u.prog) { $t = Get-ProgTop; if ($t) { $u.prog.I.Source = $t.P.Icon; $u.prog.N.Text = $(if ($t.P.Name) { $t.P.Name } else { 'Working' })
    if ($t.P.Pct -ge 0) { $u.prog.P.Text = "$([int]$t.P.Pct)%"; $u.prog.F.ScaleX = [math]::Min(1, $t.P.Pct / 100) } else { $u.prog.P.Text = $t.P.Label; $u.prog.F.ScaleX = 1 } } }
}
function New-LkFor([string]$k) {
  $c = switch -Wildcard ($k) { 'timer' { New-LkTimer } 'media' { New-LkMedia } 'prog' { New-LkProg } 'rec' { New-LkRec } 'appr-*' { New-LkAppr ($k -replace '^appr-', '') }
    'buds' { New-LkBuds } default { New-LkAgent $k } }
  Add-LkGlass $c   # every card is liquid glass
}
# ----- lock-screen cards, driven by the mouse wheel like iPhone notifications -----
# One number, $script:lkV, says where you are: 0 = folded into a stack, $lkE = laid out as a list, beyond that
# the list scrolls. Every frame the shown value eases toward the wheel's target and every card is placed from it,
# so the cards move together, exactly as far as you scroll, and fold back the same way.
# 4 or more cards start folded; 3 or fewer start laid out (scroll back to fold them).
$lkE = 260   # wheel distance (px) from fully folded to fully laid out (a notch = 60)
function Sync-LkCards([switch]$Intro) {
  $st = & $f Cards; $keys = @(Get-LkKeys)
  $sig = ($keys -join ',')
  if ($sig -eq $script:lkSig -and -not $Intro) { Update-LkCards; return }
  $script:lkSig = $sig; $script:lkUi = @{}; $st.Children.Clear(); $st.Margin = New-Object Windows.Thickness 0, 0, 0, (22 * $lkS)
  $script:lkCards = @(); $script:lkBox = $null
  if (-not $keys.Count) { Set-LkClock 0; return }
  # the box reaches from the top of the date down to just above the photo; it's clipped there
  $tp = & $f Top; $tm = & $f TopMove; $bt = & $f Bottom; $tt = & $f TimeText
  $topY = $tp.TranslatePoint((New-Object Windows.Point 0, 0), $win.Content).Y - $tm.Y
  $clockB = $tt.TranslatePoint((New-Object Windows.Point 0, $tt.ActualHeight), $win.Content).Y - $tm.Y
  $boxB = $H - $H * 0.09 - ($bt.ActualHeight - $st.ActualHeight) - 22 * $lkS
  $hc = [math]::Max(200.0 * $lkS, [double]$boxB - $topY + 6 * $lkS)
  $box = New-Object Windows.Controls.Grid; $box.Width = 400 * $lkS; $box.Height = $hc; $box.ClipToBounds = $true
  [void]$st.Children.Add($box); $script:lkBox = $box
  $script:lkHc = $hc; $script:lkZ = $clockB - $topY + 18 * $lkS   # clock zone: the cards may take it as the clock slides away
  $i = 0
  foreach ($k in $keys) {
    $c = New-LkFor $k; $c.Margin = New-Object Windows.Thickness 0; $c.VerticalAlignment = 'Top'; $c.HorizontalAlignment = 'Center'
    $sc = New-Object Windows.Media.ScaleTransform 1, 1; $mv = New-Object Windows.Media.TranslateTransform 0, $hc
    $tg = New-Object Windows.Media.TransformGroup; $tg.Children.Add($sc); $tg.Children.Add($mv)
    $c.RenderTransformOrigin = New-Object Windows.Point 0.5, 0; $c.RenderTransform = $tg
    [Windows.Controls.Panel]::SetZIndex($c, 100 - $i); [void]$box.Children.Add($c)
    $script:lkCards += @{ C = $c; S = $sc; M = $mv; K = $k }; $i++
  }
  # scrolled past the stack: everything tucks away and only this line stays (iPhone: "• 2 Notifications")
  $hl = New-Object Windows.Controls.StackPanel; $hl.Orientation = 'Horizontal'; $hl.HorizontalAlignment = 'Center'; $hl.VerticalAlignment = 'Bottom'
  $hl.Margin = New-Object Windows.Thickness 0, 0, 0, (10 * $lkS); $hl.Opacity = 0; $hl.IsHitTestVisible = $false
  $dt = New-Object Windows.Shapes.Ellipse; $dt.Width = 6 * $lkS; $dt.Height = 6 * $lkS; $dt.Fill = [Windows.Media.Brushes]::White; $dt.VerticalAlignment = 'Center'; $dt.Margin = New-Object Windows.Thickness 0, 0, (7 * $lkS), 0
  $ht = New-LkText "$($keys.Count) Live $(if ($keys.Count -eq 1) { 'Activity' } else { 'Activities' })" 14 '#FFFFFF' 'Medium'
  $ht.Effect = New-Object Windows.Media.Effects.DropShadowEffect -Property @{ BlurRadius = 8; ShadowDepth = 0; Opacity = 0.35 }
  [void]$hl.Children.Add($dt); [void]$hl.Children.Add($ht); [Windows.Controls.Panel]::SetZIndex($hl, 200); [void]$box.Children.Add($hl); $script:lkHid = $hl
  $box.UpdateLayout(); foreach ($cd in $script:lkCards) { $cd.H = $cd.C.ActualHeight }
  $n = $keys.Count; $gap = 10 * $lkS; $tot = 0; foreach ($cd in $script:lkCards) { $tot += $cd.H }; $tot += $gap * ($n - 1)
  $script:lkTot = $tot; $script:lkOver = [math]::Max(0.0, [double]$tot - $hc + 6 * $lkS)   # what only scrolling the list can show
  # start: folded with 4+, laid out with 3 or fewer; keep where you were when only the content changed
  $start = if ($n -ge 4) { 0 } else { $n - 1 }
  if ($null -eq $script:lkV -or $Intro -or (($n -ge 4) -ne $script:lkWasStack)) { $script:lkV = $start; $script:lkT = $start; $script:lkVel = 0.0; $script:lkRaw = $null; $script:lkShown = -1 }
  $script:lkWasStack = $n -ge 4; $script:lkOver = 0.0; $script:lkT = [math]::Min([double]$script:lkT, [double]($n - 1)); $script:lkV = [math]::Min([double]$script:lkV, [double]($n - 1)); $script:lkHidSeen = $null
  $script:lkShown = -1; Set-LockCardPositions
  $box.Opacity = 0; $box.BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Anim 0 1 220 $(if ($Intro) { 180 } else { 0 })))
  Update-LkCards
}
# Set-LockCardPositions: $script:lkV counts cards. 0 = all folded in the stack at the bottom (newest in front, two more
# peeking below it); each wheel notch brings exactly one more card up out of the stack, so you can stop at 2.
# Revealed cards sit above the stack, newest at the top. Cards keep their own shape: the ones behind are only
# smaller and cut to the strip that peeks out (nothing squashed, nothing showing through the front card).
# Past the last card the wheel scrolls the list.
function Set-LockCardPositions {
  $cs = $script:lkCards; if (-not $cs -or -not $cs.Count) { return }
  $v = [double]$script:lkV; if ([math]::Abs($v - $script:lkShown) -lt 0.002) { return }; $script:lkShown = $v
  $n = $cs.Count; $gap = 10.0 * $lkS; $pk = 10.0 * $lkS; $B = $script:lkHc - 4.0 * $lkS
  $hid = [math]::Max(0.0, [math]::Min(1.0, -$v))   # below 0: the whole stack tucks away
  $r = [math]::Max(0.0, [math]::Min([double]($n - 1), $v)); $scroll = [math]::Max(0.0, $v - ($n - 1)) * 140.0 * $lkS
  $fi = [int][math]::Floor($r); if ($fi -gt $n - 1) { $fi = $n - 1 }; $a = $r - $fi
  # the stack's front bottom leaves room for the cards peeking below it (fewer behind = less room)
  $behind = [math]::Min(2.0, [math]::Max(0.0, ($n - 1) - $r)); $fb = $B - $pk * $behind
  $ys = @{}
  for ($k = $n - 1; $k -gt $fi; $k--) {   # still in the stack: depth eases from behind to the front as the card above leaves
    $d = $k - $fi - $a; $dc = [math]::Min(2.0, $d); $sc = 1.0 - 0.06 * $dc
    $y = $fb + $pk * $dc - $cs[$k].H * $sc
    $cs[$k].S.ScaleX = $sc; $cs[$k].S.ScaleY = $sc; $cs[$k].M.Y = $y; $ys[$k] = $y
    $cs[$k].C.Opacity = $(if ($d -le 2.0) { 1.0 } else { [math]::Max(0.0, 3.0 - $d) })
    # behind the front card: show only the strip below its bottom (rounded corners included)
    if ($d -gt 0.001) { $vis = [math]::Min($cs[$k].H, ($pk * $dc + 24.0 * $lkS) / $sc + ($cs[$k].H - ($pk * $dc + 24.0 * $lkS) / $sc) * [math]::Max(0.0, 1.0 - $d))
      $cs[$k].C.Clip = New-Object Windows.Media.RectangleGeometry (New-Object Windows.Rect 0, ($cs[$k].H - $vis), $cs[$k].C.ActualWidth, $vis) }
    else { $cs[$k].C.Clip = $null }
    $cs[$k].C.IsHitTestVisible = $d -lt 0.1
  }
  # the card leaving the stack: from the front of the stack up to its place above the new front
  $cf = $cs[$fi]; $frontY = $fb - $cf.H
  $nextTop = if ($fi -lt $n - 1) { $ys[$fi + 1] } else { $B + $gap }
  $slot = $nextTop - $gap - $cf.H
  $yf = $frontY + ($slot - $frontY) * $a
  $cf.S.ScaleX = 1.0; $cf.S.ScaleY = 1.0; $cf.C.Opacity = 1.0; $cf.C.Clip = $null; $cf.C.IsHitTestVisible = $true
  $cf.M.Y = $yf + $scroll
  # revealed cards: stacked above it, newest at the top
  $y = $yf
  for ($k = $fi - 1; $k -ge 0; $k--) { $y = $y - $gap - $cs[$k].H; $c = $cs[$k]
    $c.S.ScaleX = 1.0; $c.S.ScaleY = 1.0; $c.C.Opacity = 1.0; $c.C.Clip = $null; $c.C.IsHitTestVisible = $true; $c.M.Y = $y + $scroll }
  for ($k = $n - 1; $k -gt $fi; $k--) { $cs[$k].M.Y = $cs[$k].M.Y + $scroll }
  if ($hid -gt 0) {   # sink and fade the stack; the count line takes its place
    foreach ($c in $cs) { $c.M.Y = $c.M.Y + 70.0 * $lkS * $hid; $c.C.Opacity = $c.C.Opacity * (1.0 - $hid); if ($hid -gt 0.5) { $c.C.IsHitTestVisible = $false } } }
  if ($script:lkHid) { $script:lkHid.Opacity = [math]::Max(0.0, ($hid - 0.3) / 0.7) }
  foreach ($c in $cs) { if ($c.C.Tag -is [scriptblock] -and -not $c.C.Clip) { & $c.C.Tag } }   # frosted cards out of the stack: re-aim the blur, clip it to the card again
  # the clock gives way only as far as the cards need its room
  $top = $y; $room = $script:lkHc - $script:lkZ
  Set-LkClock ([math]::Min([double]$script:lkZ, [math]::Max(0.0, ($B - $top) - $room)))
  $script:lkOver = [math]::Max(0.0, 4.0 * $lkS - $top) / (140.0 * $lkS)   # cards above the box top: the wheel can scroll down to them
}
# the clock gives way to the list: up by $shift px, fading as it goes
function Set-LkClock([double]$shift) {
  if ([math]::Abs($shift - [double]$script:lkShift) -lt 0.3) { return }; $script:lkShift = $shift
  $tm = & $f TopMove; $tp = & $f Top
  $tm.BeginAnimation([Windows.Media.TranslateTransform]::YProperty, $null); $tm.Y = -$shift
  $tp.BeginAnimation([Windows.UIElement]::OpacityProperty, $null); $tp.Opacity = [math]::Max(0.0, 1.0 - $shift / [math]::Max(1.0, [double]$script:lkZ * 0.8))
}
# every frame: a damping-1 spring carries the shown position to the wheel's target, keeping its speed across
# notches (a fast spin runs on, a slow one steps). Past either end the wheel only stretches (rubber band); once
# the wheel rests, the target goes back to the end and the spring's speed makes the bounce.
$script:lkVel = 0.0
Add-Frame {
  if (-not $script:lkCards -or -not $win.IsVisible -or $script:unlocking) { return }
  if ($null -ne $script:lkRaw -and $script:frameSw.ElapsedMilliseconds - $script:lkWheelAt -gt 140) {
    $script:lkRaw = $null; $script:lkT = [math]::Max(-1.0, [math]::Min([double]($script:lkCards.Count - 1) + [double]$script:lkOver, [double]$script:lkT)) }
  $d = $script:lkT - $script:lkV
  if ([math]::Abs($d) -lt 0.003 -and [math]::Abs($script:lkVel) -lt 0.02) { $script:lkVel = 0.0; [void](Get-FrameDt 'lk' -Reset); if ($d -ne 0) { $script:lkV = $script:lkT; Set-LockCardPositions }; return }
  $script:lkV, $script:lkVel = Step-Spring $script:lkV $script:lkVel $script:lkT 18 (Get-FrameDt 'lk'); Set-LockCardPositions } {
  $script:lkCards -and $win.IsVisible -and -not $script:unlocking -and ($null -ne $script:lkRaw -or $script:lkT -ne $script:lkV -or [math]::Abs($script:lkVel) -ge 0.02) }
# the wheel: down unfolds and then scrolls the list, up scrolls back and folds (like swiping on the iPhone)
$win.Add_PreviewMouseWheel({ if (-not $win.IsVisible -or $script:unlocking -or -not $script:lkCards -or $script:lkCards.Count -lt 1) { return }
  $_.Handled = $true
  # one notch = one card (then one step of list scrolling past the last card); past an end the push is
  # kept in $lkRaw and shown stretched, at most 0.6 card
  $hi = [double]($script:lkCards.Count - 1) + [double]$script:lkOver
  $raw = $(if ($null -ne $script:lkRaw) { [double]$script:lkRaw } else { [double]$script:lkT }) - $_.Delta / 120.0
  $raw = [math]::Max(-4.0, [math]::Min($hi + 3.0, $raw)); $script:lkWheelAt = $script:frameSw.ElapsedMilliseconds
  if (-not $script:motion -or ($raw -ge -1.0 -and $raw -le $hi)) { $script:lkRaw = $null; $script:lkT = [math]::Max(-1.0, [math]::Min($hi, $raw)) }   # no motion: no stretch
  else { $script:lkRaw = $raw; $script:lkT = Get-Stretch $raw -1.0 $hi 0.6 }; Start-Frames })
$lkTick = New-Object Windows.Threading.DispatcherTimer; $lkTick.Interval = [TimeSpan]::FromMilliseconds(250)
$lkTick.Add_Tick({
  if (-not $win.IsVisible -or $script:unlocking) { if ($script:muMode) { Set-MusicMode 0 -Snap }; if ($script:lkSig) { $script:lkSig = $null }; $script:lkV = $null; $script:lkVel = 0.0; $script:lkRaw = $null; $script:lkShift = 0; $script:lkCards = $null; $lkTick.Stop(); return }
  try { Sync-LkCards -Intro:(-not $script:lkSig)
    # the music stops = back to the lock screen
    $hasMd = [bool]$script:lkUi.media; if (-not $hasMd -and $script:muMode) { Set-MusicMode 0 }
    if ($script:muMode) { Update-Music }
    Set-LkDim
  } catch { Write-Log "lock cards: $_" }
})
# typing or a Face ID scan: the cards step back so the photo, name and box lead
# only the early-space clean scan (and a full-screen music view) hides the cards; scanning, matched and typing leave them fully visible
function Set-LkDim([int]$ms = 320, [int]$delay = 0) {
  $dim = if ($script:clean -or $script:muMode) { 0 } else { 1 }
  if ($dim -ne $script:lkDim) { $script:lkDim = $dim; $st = & $f Cards; $ease = New-Object SpringSettle
    $st.BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Anim $st.Opacity $dim $ms $delay $ease)); $st.IsHitTestVisible = $dim -gt 0
    (& $f CardsMove).BeginAnimation([Windows.Media.TranslateTransform]::YProperty, (New-Anim (& $f CardsMove).Y $(if ($dim -lt 1) { -8 * $lkS } else { 0 }) $ms $delay $ease)) }
}
if ($win.IsVisible) { $lkTick.Start() }
# ----- swipe to choose which ongoing activity sits in the centre -----
function Select-Ongoing([string]$k, [int]$dir = 1) {
  $order = @(Update-OngoingOrder); if ($order.Count -lt 2 -or -not ($order -contains $k) -or $order[0] -eq $k) { return }
  $script:pinned = $k; $script:swipeDir = $dir; Write-Log "swipe: $k to the centre"
  if ($script:activity.Open -and -not ($script:activity.Kind -in 'media', 'prog', 'timer' -or $script:activity.Kind -like 'ai-work-*')) { return }   # a flash is up: applies when it ends
  Refresh-Ongoing -Swipe
}
function Step-Ongoing([int]$dir) {
  $order = @(Update-OngoingOrder); if ($order.Count -lt 2) { return }
  # step round the unpinned order, so with 3+ activities every one gets its turn (pinning alone bounced between two)
  $pin = $script:pinned; $script:pinned = $null; $base = @(Update-OngoingOrder | Where-Object { $_ -ne 'rec' }); $script:pinned = $pin
  if ($base.Count -lt 2) { return }
  $i = [array]::IndexOf($base, $order[0]); Select-Ongoing $base[(($i + $dir) % $base.Count + $base.Count) % $base.Count] $dir
}
$script:wheelAt = Get-Date
$onWheel = { param($sender, $e)
  if ($script:activity.Kind -eq 'timer-set') {   # setting a timer: each notch of the wheel is a minute
    $script:tmWh += $e.Delta; $n = [math]::Truncate($script:tmWh / 120); if ($n) { $script:tmWh -= $n * 120; Set-TimerSetMin ($script:tmSetMin - $n) }; return }   # wheel down = more, like dragging left
  $mdHoverT.Stop(); if ($script:media.Hover) { $mdHoverT.Start() }   # swiping doesn't open the player; resting again does
  if (((Get-Date) - $script:wheelAt).TotalMilliseconds -lt 280) { return }; $script:wheelAt = Get-Date
  # scrolling on "Done": it pops out as the tick ball and the ongoing activity takes the centre
  if ($script:activity.Kind -like 'ai-done-*' -and $script:doneUntil) { $o = @(Update-OngoingOrder) | Where-Object { $_ -ne 'rec' } | Select-Object -First 1
    if ($o) { $script:swipeDir = $(if ($e.Delta -lt 0) { 1 } else { -1 })
      if ($o -eq 'ai') { Show-AgentWorking (Get-WorkingAgent) } elseif ($o -eq 'prog') { Show-Progress } elseif ($o -eq 'timer') { Show-Timer } else { Show-Media $script:media.Icon } }
    return }
  Step-Ongoing $(if ($e.Delta -lt 0) { 1 } else { -1 }) }
$actWin.Add_MouseWheel($onWheel); $recWin.Add_MouseWheel($onWheel)
foreach ($n in 'ActBall', 'ActBallL', 'ActBallL2', 'NBall') { (& $af $n).Cursor = 'Hand'; (& $af $n).IsHitTestVisible = $true }
(& $af ActBall).Add_MouseLeftButtonUp({ Select-Ongoing 'rec' -1 })
# tap a side ball: that activity opens straight into its expanded view (iPhone: the pill's content fades,
# the ball is drawn back into the pill, then the pill springs open into the one you tapped)
(& $af ActBallL).Add_MouseLeftButtonUp({ $_.Handled = $true; if ($script:leftKind) { Expand-Ongoing $script:leftKind 'L' } })
(& $af ActBallL2).Add_MouseLeftButtonUp({ $_.Handled = $true; if ($script:l2Kind) { Expand-Ongoing $script:l2Kind 'L2' } })
function Expand-Ongoing([string]$k, [string]$ball) {
  if ($script:expT -and $script:expT.IsEnabled) { return }   # already opening one
  $script:pinned = $k; $script:swipeDir = -1; Write-Log "ball tap: $k expands"
  $out = New-Object SpringSettle
  $actBody.BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Anim $actBody.Opacity 0 120 0 $out))   # 1. the pill's content fades
  # 2. every side ball merges into the pill (left: liquid bridge + ripple, right: sinks in), so it opens as one island
  if ($script:lb.On) { Set-LBall 0 $false }; $script:activity.Left = $false
  Set-LBall2 $null $null 0
  $script:expK = $k; $script:expWait = 0
  $script:expT = New-Object Windows.Threading.DispatcherTimer; $script:expT.Interval = [TimeSpan]::FromMilliseconds(40)
  $script:expT.Add_Tick({ $script:expWait += 40
    $merged = if ($script:lb.On) { $false } else { $true }
    if (-not ($merged -or $script:expWait -ge 280) -or $script:expWait -lt 240) { return }   # iPhone: the island opens ~0.25 s after the tap
    $script:expT.Stop()
    $pause = New-Object Windows.Threading.DispatcherTimer; $pause.Interval = [TimeSpan]::FromMilliseconds(20)
    $pause.Add_Tick({ $this.Stop(); $k = $script:expK                                                           # 3. springs open into it
      if (-not (@(Update-OngoingOrder) -contains $k)) { Refresh-Ongoing; return }   # it ended meanwhile
      # Show-Activity crossfades the new content in. AI has no big view: its pill takes the centre
      # (called directly: Refresh-Ongoing does nothing while the player or big timer is open)
      switch ($k) { 'media' { Show-MediaPlayer } 'timer' { Show-TimerX } 'prog' { Show-ProgressDetailNow }
        'ai' { $wa = Get-WorkingAgent; if ($wa) { Show-AgentWorking $wa } }
        default { $actBody.BeginAnimation([Windows.UIElement]::OpacityProperty, $null); $actBody.Opacity = 1; Refresh-Ongoing -Swipe } } })
    $pause.Start() })
  $script:expT.Start()
}
(& $af NBall).Add_MouseLeftButtonDown({ if ($_.ClickCount -eq 2 -and $script:nTick) { $_.Handled = $true; Dismiss-AgentDone } })   # double-click the tick ball: dismissed
(& $af NBall).Add_MouseLeftButtonUp({ if ($script:nPersist) { $o = @(Update-OngoingOrder); if ($o.Count -gt 1) { Select-Ongoing $o[1] 1 } } })
# ----- WacOS-style activities: icon on the left, text or a bar on the right, a little wider than the notch -----
# one row: icon pops in with a spring, right side fades in; refs kept in $script:activity.Icon / $script:activity.Right
function New-ActRow($b, [string]$glyph, [string]$color, $right) {
  $g = New-Object Windows.Controls.Grid; $g.Margin = New-Object Windows.Thickness ($islH * 0.5), 0, ($islH * 0.5), 0
  $i = New-Object Windows.Controls.TextBlock; $i.FontFamily = $actIconFont; $i.Text = $glyph; $i.FontSize = $islH * 0.44
  $i.Foreground = New-Brush $color; $i.HorizontalAlignment = 'Left'; $i.VerticalAlignment = 'Center'
  $i.RenderTransformOrigin = New-Object Windows.Point 0.5, 0.5; $sc = New-Object Windows.Media.ScaleTransform; $i.RenderTransform = $sc
  $right.HorizontalAlignment = 'Right'; $right.VerticalAlignment = 'Center'
  if ($script:activity.Big) {   # tall HUD pill: icon and label sized to its height, same inset both ends
    $g.Margin = New-Object Windows.Thickness ($cardH * 0.36), 0, ($cardH * 0.36), 0; $i.FontSize = $cardH * 0.42
    if ($right -is [Windows.Controls.TextBlock]) { $right.FontSize = $cardH * 0.3; $right.TextTrimming = 'CharacterEllipsis'; $right.MaxWidth = $script:activity.BigW - $cardH * 1.3 }
    else {   # label + dots / keypad: shrink to fit beside the icon instead of running over it
      $vb = New-Object Windows.Controls.Viewbox; $vb.StretchDirection = 'DownOnly'; $vb.MaxWidth = $script:activity.BigW - $cardH * 1.35; $vb.Height = $cardH * 0.5
      $vb.HorizontalAlignment = 'Right'; $vb.VerticalAlignment = 'Center'; $vb.Child = $right; $right = $vb } }
  [void]$g.Children.Add($i); [void]$g.Children.Add($right); [void]$b.Children.Add($g)
  $sp = New-Object Spring
  foreach ($p in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) { $sc.BeginAnimation($p, (New-Keys @(@(0,0.4), @(120,0.4), @(560,1,$sp)))) }
  $script:activity.Icon = $i; $script:activity.Right = $right
}
function New-ActText([string]$t, [string]$color) {
  $x = New-Object Windows.Controls.TextBlock; $x.Text = $t; $x.FontFamily = $actTextFont; $x.FontSize = $islH * 0.42; $x.FontWeight = 'SemiBold'   # ~13 px on a 30 px island (macOS body text)
  $x.Foreground = New-Brush $color; $x
}
function Show-Copied([string]$kind) { if (-not (On 'clipboard')) { return };
  $spec = switch ($kind) {
    'screenshot' { @([char]0xE722, '#FFFFFF', 'Screenshot copied', 1.3) }
    'file'       { @([char]0xE8D5, '#34C759', 'Copied', 1.22) }
    default      { @([char]0xE73E, '#34C759', 'Copied', 1.22) }
  }
  $script:cpSpec = $spec
  Show-Activity "copy-$kind" ($islWA * $spec[3]) $islH { param($b) New-ActRow $b $script:cpSpec[0] $script:cpSpec[1] (New-ActText $script:cpSpec[2] '#FFFFFF') } 1700
}
function Show-Caps([bool]$on) { if (-not (On 'keyboard')) { return };
  $script:capsOn = $on
  $c = if ($on) { '#34C759' } else { '#8E8E93' }; $script:capsC = $c
  Show-Activity $(if ($on) { 'caps-on' } else { 'caps-off' }) ($islWA * 1.3) $islH {
    param($b) New-ActRow $b ([string][char]0xE765) $script:capsC (New-ActText $(if ($script:capsOn) { 'Caps Lock' } else { 'Caps Lock off' }) $script:capsC) } 1500
}
# Num Lock: says what the number pad types now, and draws a mini keypad that shows it:
# on = green 7 8 9 / 4 5 6 / 1 2 3, off = amber arrows in the 8 4 6 2 spots (the keys you'd actually get)
function Show-NumLock([bool]$on) { if (-not (On 'keyboard')) { return }
  $script:numOn = $on
  Show-Activity $(if ($on) { 'num-on' } else { 'num-off' }) ($islWA * 1.45) $islH {
    param($b); $on = $script:numOn; $c = if ($on) { '#34C759' } else { '#FF9F0A' }
    $sp = New-Object Windows.Controls.StackPanel; $sp.Orientation = 'Horizontal'; $sp.VerticalAlignment = 'Center'
    $t = New-ActText $(if ($on) { 'Numbers' } else { 'Arrows' }) $c; $t.Margin = New-Object Windows.Thickness 0, 0, ($islH * 0.3), 0; $t.VerticalAlignment = 'Center'; [void]$sp.Children.Add($t)
    $pad = New-Object Windows.Controls.Primitives.UniformGrid; $pad.Rows = 3; $pad.Columns = 3; $pad.Width = $pad.Height = $islH * 0.72; $pad.VerticalAlignment = 'Center'
    $arrows = @{ 1 = [string][char]0x2191; 3 = [string][char]0x2190; 5 = [string][char]0x2192; 7 = [string][char]0x2193 }   # cell index -> arrow (8 up, 4 left, 6 right, 2 down)
    $digits = '7', '8', '9', '4', '5', '6', '1', '2', '3'
    for ($i = 0; $i -lt 9; $i++) {
      $k = New-Object Windows.Controls.TextBlock; $k.FontFamily = $actTextFont; $k.FontWeight = 'Bold'; $k.FontSize = $islH * 0.19
      $k.HorizontalAlignment = 'Center'; $k.VerticalAlignment = 'Center'
      if ($on) { $k.Text = $digits[$i]; $k.Foreground = New-Brush $c }
      elseif ($arrows[$i]) { $k.Text = $arrows[$i]; $k.Foreground = New-Brush $c }
      else { $k.Text = [string][char]0x00B7; $k.Foreground = New-Brush '#55FFFFFF' }
      # keys pop in one after another, like the pad being typed on
      $k.Opacity = 0; $k.BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Keys @(@(0,0), @((150 + 35 * $i),0), @((260 + 35 * $i),1))))
      [void]$pad.Children.Add($k)
    }
    [void]$sp.Children.Add($pad)
    New-ActRow $b $(if ($on) { [string][char]0xE8EF } else { [string][char]0xE7C2 }) $c $sp   # calculator / move
  } 1700
}
# ----- drag files onto the notch: it opens into a drop zone, a drop sends them with Quick Share -----
$qsExe = Join-Path $env:ProgramFiles 'Google\NearbyShare\nearby_share.exe'   # takes file paths on its command line
function Show-DropZone {
  if ($script:activity.Kind -eq 'drop') { return }
  Write-Log 'drop: zone open'
  if (-not $script:qsIcon) { $script:qsIcon = try { [WinWindow]::BigIcon($qsExe) } catch { $null } }   # from the exe: Quick Share may not be running
  Show-Activity 'drop' ($islWA * 1.5) ($islH * 3.1) {
    param($b)
    $p = $islH * 0.4
    $z = New-Object Windows.Controls.Grid; $z.Margin = New-Object Windows.Thickness $p, ($islH * 0.75), $p, $p
    $r = New-Object Windows.Shapes.Rectangle; $r.Stroke = New-Brush '#80FFFFFF'; $r.StrokeThickness = 1.5; $r.RadiusX = $islH * 0.5; $r.RadiusY = $islH * 0.5
    $r.StrokeDashArray = New-Object Windows.Media.DoubleCollection (,[double[]]@(4, 3))
    # marching dashes: the zone reads as live
    $ma = New-Anim 0 -14 900; $ma.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever; $r.BeginAnimation([Windows.Shapes.Shape]::StrokeDashOffsetProperty, $ma)
    $st = New-Object Windows.Controls.StackPanel; $st.HorizontalAlignment = 'Center'; $st.VerticalAlignment = 'Center'
    $i = New-Object Windows.Controls.Image; $i.Source = $script:qsIcon; $i.Width = $islH * 0.8; $i.Height = $islH * 0.8
    [Windows.Media.RenderOptions]::SetBitmapScalingMode($i, 'HighQuality')
    $i.RenderTransformOrigin = New-Object Windows.Point 0.5, 0.5; $sc = New-Object Windows.Media.ScaleTransform; $i.RenderTransform = $sc
    $sp = New-Object Spring
    foreach ($pp in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) { $sc.BeginAnimation($pp, (New-Keys @(@(0,0.4), @(120,0.4), @(560,1,$sp)))) }
    $t = New-ActText 'Drop to Quick Share' '#FFFFFF'; $t.FontSize = $islH * 0.3; $t.HorizontalAlignment = 'Center'; $t.Margin = New-Object Windows.Thickness 0, ($islH * 0.15), 0, 0
    [void]$st.Children.Add($i); [void]$st.Children.Add($t); [void]$z.Children.Add($r); [void]$z.Children.Add($st); [void]$b.Children.Add($z)
    $script:dzRect = $r; $script:dzScale = $sc
  } 0
}
function Send-QuickShare([string[]]$files) {
  Write-Log "drop: quick share $($files.Count) file(s)"
  $script:dzN = $files.Count
  Show-Activity 'drop-send' ($islWA * 1.3) $islH {
    param($b)
    $i = New-Object Windows.Controls.Image; $i.Source = $script:qsIcon; $i.Width = $islH * 0.62; $i.Height = $islH * 0.62
    [Windows.Media.RenderOptions]::SetBitmapScalingMode($i, 'HighQuality')
    $txt = if ($script:dzN -gt 1) { "Sharing $($script:dzN) files" } else { 'Sharing' }
    New-ActRow $b '' '#FFFFFF' (New-ActText $txt '#FFFFFF')
    $script:activity.Icon.Visibility = 'Collapsed'; $i.HorizontalAlignment = 'Left'; $i.VerticalAlignment = 'Center'
    $i.Margin = New-Object Windows.Thickness ($islH * 0.45), 0, 0, 0; $i.RenderTransformOrigin = New-Object Windows.Point 0.5, 0.5
    $sc = New-Object Windows.Media.ScaleTransform; $i.RenderTransform = $sc; $sp = New-Object Spring
    foreach ($pp in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) { $sc.BeginAnimation($pp, (New-Keys @(@(0,1.5), @(500,1,$sp)))) }
    [void]$b.Children.Add($i)
  } 1600
  if ($env:FAKELOCK_DROPTEST -or $env:FAKELOCK_DROPREAL) { return }   # self-tests: animation only, no real send
  try { Start-Process $qsExe -ArgumentList (@($files | ForEach-Object { "`"$_`"" }) -join ' ') } catch { Write-Log "drop: quick share failed: $_" }
}
$dzLeave = New-Object Windows.Threading.DispatcherTimer; $dzLeave.Interval = [TimeSpan]::FromMilliseconds(220)
$dzLeave.Add_Tick({ $dzLeave.Stop(); if ($script:activity.Kind -eq 'drop') { Close-Activity } })
$qsHas = Test-Path $qsExe
$dzFiles = { param($e) $qsHas -and (On 'notch') -and $e.Data.GetDataPresent([Windows.DataFormats]::FileDrop) }
$actWin.AllowDrop = $true
$actWin.Add_DragEnter({ param($s, $e) $dzLeave.Stop()
  if (& $dzFiles $e) { $e.Effects = 'Copy'; Show-DropZone } else { $e.Effects = 'None' }; $e.Handled = $true })
$actWin.Add_DragOver({ param($s, $e) $dzLeave.Stop(); $e.Effects = $(if (& $dzFiles $e) { 'Copy' } else { 'None' }); $e.Handled = $true })
$actWin.Add_DragLeave({ param($s, $e) $dzLeave.Start() })   # also fires crossing child elements: wait to see if it comes back
$actWin.Add_Drop({ param($s, $e) $dzLeave.Stop(); $e.Handled = $true
  if (& $dzFiles $e) { Send-QuickShare ([string[]]$e.Data.GetData([Windows.DataFormats]::FileDrop)) } else { Close-Activity } })
# volume / brightness: icon left, a bar on the right that springs to the level and stretches a little at 0 or 100
# Show-Volume muted level: the volume pill (speaker-off glyph when muted or at 0)
function Show-Volume([bool]$mu, [double]$v) { Show-Level 'volume' $(if ($mu -or $v -le 0) { [string][char]0xE74F } else { [string][char]0xE767 }) $(if ($mu) { 0 } else { $v }) }
function Show-Level([string]$kind, [string]$glyph, [double]$v) { if (-not (On 'volume')) { return };
  if ($win.IsVisible) { return }
  $v = [math]::Max([double]0, [math]::Min([double]1, $v)); $barW = if ($isIsland) { $islH * 1.6 * 3.4 * 0.62 } else { $islWA * 0.6 }   # notch keeps its slim bar; ~62% of the MacBook-style HUD pill Show-Activity sizes it to
  $script:lvGlyph = $glyph; $script:lvBarW = $barW
  $fresh = -not ($script:activity.Open -and $script:activity.Kind -eq $kind)
  Show-Activity $kind ($islWA * 1.27) $islH {
    param($b)
    $bar = New-Object Windows.Controls.Grid; $bar.Width = $script:lvBarW; $bar.Height = $islH * 0.14
    $bar.RenderTransformOrigin = New-Object Windows.Point 0, 0.5; $bar.RenderTransform = New-Object Windows.Media.ScaleTransform
    $tr = New-Object Windows.Controls.Border; $tr.Background = New-Brush '#3DFFFFFF'; $tr.CornerRadius = New-Object Windows.CornerRadius ($islH * 0.07)
    $fl = New-Object Windows.Controls.Border; $fl.Background = [Windows.Media.Brushes]::White; $fl.CornerRadius = New-Object Windows.CornerRadius ($islH * 0.07)
    $fl.RenderTransformOrigin = New-Object Windows.Point 0, 0.5; $fl.RenderTransform = New-Object Windows.Media.ScaleTransform 0, 1   # fill = full bar scaled from the left
    [void]$bar.Children.Add($tr); [void]$bar.Children.Add($fl); $script:lvFill = $fl; $script:lvBar = $bar
    New-ActRow $b $script:lvGlyph '#FFFFFF' $bar } 1500
  try {
  $script:activity.Icon.Text = $glyph; if ($isIsland) { $script:activity.Icon.FontSize = $islH * 0.6 }   # bigger icon for the taller island HUD
  $sp = New-Object Spring
  $fs = $script:lvFill.RenderTransform
  $qk = New-Object SpringSettle
  $fs.BeginAnimation([Windows.Media.ScaleTransform]::ScaleXProperty, (New-Keys @(@(0,$fs.ScaleX), @($(if ($fresh) { 380 } else { 110 }),$v,$(if ($fresh) { $sp } else { $qk })))))
  if (-not $fresh -and ($v -le 0 -or $v -ge 1)) {
    # pushing past the end: the bar stretches toward the push and springs back (rubber band)
    $st = $script:lvBar.RenderTransform; $script:lvBar.RenderTransformOrigin = New-Object Windows.Point $(if ($v -ge 1) { 0 } else { 1 }), 0.5
    $st.BeginAnimation([Windows.Media.ScaleTransform]::ScaleXProperty, (New-Keys @(@(0,1), @(90,1.05), @(420,1,$sp))))
    $st.BeginAnimation([Windows.Media.ScaleTransform]::ScaleYProperty, (New-Keys @(@(0,1), @(90,0.8), @(420,1,$sp))))
  }
  } catch { Write-Log "level bar: $_" }
}
# clipboard: Windows tells our activity window on every change; read it a moment later (apps write in steps)
# (the window is already shown for the idle notch, so this runs now instead of on SourceInitialized)
& {
  $h = (New-Object Windows.Interop.WindowInteropHelper $actWin).Handle
  if ([WinWindow]::ClipListen($h)) {
    $src = [Windows.Interop.HwndSource]::FromHwnd($h)
    $src.AddHook([Windows.Interop.HwndSourceHook]{ param($hw, $msg, $wp, $lp, [ref]$hd)
      if ($msg -eq 0x031D) { $script:clipAt = Get-Date }; [IntPtr]::Zero })
  }
}
# Test-Clip: runs ~250 ms after a clipboard change. Works out what was copied (file, screenshot,
# image, text) and from which app, then shows the matching "Copied" pill.
function Test-Clip {
  if ($script:quiet -or -not $script:clipAt -or ((Get-Date) - $script:clipAt).TotalMilliseconds -lt 250) { return }
  $script:clipAt = $null
  if (((Get-Date) - $script:startedAt).TotalSeconds -lt 5) { return }
  try {
    $owner = [WinWindow]::ClipOwner()
    $kind = if ([Windows.Clipboard]::ContainsFileDropList()) { 'file' }
            elseif ([Windows.Clipboard]::ContainsImage() -and $owner -match 'WacOSScreenshot|ScreenClipping|SnippingTool|ShareX|Greenshot|explorer') { 'screenshot' }
            elseif ([Windows.Clipboard]::ContainsImage() -or [Windows.Clipboard]::ContainsText()) { 'text' } else { $null }
    if ($kind) { Write-Log "copied: $kind ($owner)"; Show-Copied $kind }
  } catch { Write-Log "clipboard read: $_" }
}
$script:startedAt = Get-Date
[WinDisplay]::WatchBrightness()
# volume: Windows' change event, checked every frame-ish (16 ms) so the bar follows the real level with no lag
$script:volWatch = [WinAudio]::WatchVolume(); Write-Log "volume event: $($script:volWatch)"
$volTimer = New-Object Windows.Threading.DispatcherTimer; $volTimer.Interval = [TimeSpan]::FromMilliseconds(16)
# 16 ms only right after a change (slider drags); 60 ms while quiet, so idle costs ~4x less
$script:volQuiet = 0
$volTimer.Add_Tick({
  if (-not [WinAudio]::VolChanged) { if (++$script:volQuiet -eq 60) { $volTimer.Interval = [TimeSpan]::FromMilliseconds(60) }; return }
  if ($script:volQuiet -ge 60) { $volTimer.Interval = [TimeSpan]::FromMilliseconds(16) }; $script:volQuiet = 0
  [WinAudio]::VolChanged = $false
  if ($script:fsHidden) { return }
  $mu = [WinAudio]::VolMuted; $v = [double][WinAudio]::VolLevel
  # the lock player's own volume row shows the level: no notch pill (its window would take the slider's mouse capture)
  if ($script:lkVolT -and $script:lkVolT.IsEnabled) { $script:lastMute = $mu; return }
  if ($null -ne $script:lastMute -and $mu -ne $script:lastMute) { $script:lastMute = $mu; Show-Silent $mu; return }
  $script:lastMute = $mu
  Show-Volume $mu $v
})
if ($script:volWatch) { $volTimer.Start() }
try { $mu0 = $false; $v0 = [single]0; if ([WinAudio]::TryGetVolume([ref]$v0, [ref]$mu0)) { $script:lastMute = $mu0 } else { Write-Log 'volume: first read failed' } } catch { Write-Log "volume: first read failed: $_" }
# WinRT async helper (shared by now playing, Bluetooth and notifications): start a call, poll its Task later
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$script:asTaskM = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
function Start-WinRT($op, [type]$t) { $script:asTaskM.MakeGenericMethod($t).Invoke($null, @($op)) }
# ----- now playing: app icon on the left, dancing bars on the right (WacOS style), on play / track change -----
function Get-AppIcon([string]$aumid) {
  try {
    Add-Type -AssemblyName System.Drawing
    $name = [IO.Path]::GetFileNameWithoutExtension(($aumid -split '!')[0])
    $proc = Get-Process -Name $name -ErrorAction SilentlyContinue | Where-Object { $_.Path } | Select-Object -First 1
    if ($proc) {
      $big = try { [WinWindow]::BigIcon($proc.Path) } catch { $null }; if ($big) { return $big }
      $ico = [Drawing.Icon]::ExtractAssociatedIcon($proc.Path)
      $bs = [Windows.Interop.Imaging]::CreateBitmapSourceFromHIcon($ico.Handle, [Windows.Int32Rect]::Empty, [Windows.Media.Imaging.BitmapSizeOptions]::FromEmptyOptions())
      $bs.Freeze(); return $bs
    }
  } catch { Write-LogOnce "icon:$aumid" "app icon for ${aumid}: $_" }
  $null
}
# hover the now-playing pill: it grows into a small player (title, artist, previous / play-pause / next)
function Invoke-Media([string]$what) {
  try {
    $ses = $script:media.Ses; if (-not $ses) { return }
    switch ($what) { 'toggle' { [void]$ses.TryTogglePlayPauseAsync() } 'next' { [void]$ses.TrySkipNextAsync() } 'prev' { [void]$ses.TrySkipPreviousAsync() } }
    Write-Log "media: $what"
  } catch { Write-Log "media control: $_" }
}
function New-MediaButton([string]$glyph, [string]$what, [double]$size) {
  $t = New-Object Windows.Controls.TextBlock; $t.FontFamily = $actIconFont; $t.Text = $glyph; $t.FontSize = $size
  $t.Foreground = [Windows.Media.Brushes]::White; $t.Cursor = 'Hand'; $t.Tag = $what; $t.Margin = New-Object Windows.Thickness ($islH * 0.35), 0, ($islH * 0.35), 0
  $t.RenderTransformOrigin = New-Object Windows.Point 0.5, 0.5; $t.RenderTransform = New-Object Windows.Media.ScaleTransform
  $t.Background = [Windows.Media.Brushes]::Transparent
  $t.Add_MouseEnter({ $sp = New-Object Spring; foreach ($pp in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) { $this.RenderTransform.BeginAnimation($pp, (New-Keys @(@(0,$this.RenderTransform.ScaleX), @(260,1.18,$sp)))) } })
  $t.Add_MouseLeave({ $sp = New-Object Spring; foreach ($pp in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) { $this.RenderTransform.BeginAnimation($pp, (New-Keys @(@(0,$this.RenderTransform.ScaleX), @(260,1,$sp)))) } })
  $t.Add_MouseLeftButtonUp({
    $sp = New-Object Spring; foreach ($pp in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) { $this.RenderTransform.BeginAnimation($pp, (New-Keys @(@(0,0.8), @(320,1.18,$sp)))) }
    Invoke-Media $this.Tag
    if ($this.Tag -eq 'toggle') { $script:media.Playing = -not $script:media.Playing; $this.Text = $(if ($script:media.Playing) { [string][char]0xE769 } else { [string][char]0xE768 }) }
  })
  $t
}
# album cover (or the app icon) in a rounded square
function New-CoverBox([double]$size, [double]$radius, $mediaState = $script:media) {
  $bx = New-Object Windows.Controls.Border; $bx.Width = $size; $bx.Height = $size; $bx.CornerRadius = New-Object Windows.CornerRadius $radius
  $src = if ($mediaState.Cover) { $mediaState.Cover } else { $mediaState.Icon }
  if ($src) { $ib = New-Object Windows.Media.ImageBrush $src; $ib.Stretch = $(if ($mediaState.Cover) { 'UniformToFill' } else { 'Uniform' }); $bx.Background = $ib }
  else { $bx.Background = New-Brush '#2C2C30'; $g = New-Object Windows.Controls.TextBlock; $g.FontFamily = $actIconFont; $g.Text = [string][char]0xE8D6; $g.FontSize = $size * 0.45
    $g.Foreground = New-Brush '#99FFFFFF'; $g.HorizontalAlignment = 'Center'; $g.VerticalAlignment = 'Center'; $bx.Child = $g }
  [Windows.Media.RenderOptions]::SetBitmapScalingMode($bx, 'HighQuality'); Set-Squircle $bx; $bx
}
# live playback position (s): the last timeline reading moved on by the time since, while playing
function Get-MediaPos { if (-not $script:media.End) { return 0 }; $p = $script:media.Pos + $(if ($script:media.Playing -and $script:media.PosAt) { ((Get-Date) - $script:media.PosAt).TotalSeconds } else { 0 }); [math]::Min($script:media.End, [math]::Max(0, $p)) }
function Format-Secs([double]$s) { '{0}:{1:00}' -f [math]::Floor($s / 60), [math]::Floor($s % 60) }
# expanded player (Apple Music style): cover, title / artist and a live waveform; elapsed, progress bar, remaining;
# previous, play/pause, next and the output button. Concentric: padding $xpP, the cover's corners follow the pill's.
function Show-MediaPlayer { if (-not (On 'media')) { return };
  $lyH = if ($script:lyOn) { $islH * 2.5 } else { 0 }
  Show-Activity 'media-x' ($islWA * 2.05) ($islH * 4.3 + $lyH) {
    param($b)
    $outer = New-Object Windows.Controls.Grid; $outer.Margin = New-Object Windows.Thickness $xpP, ($islH * 0.62), $xpP, ($xpP * 0.8)
    foreach ($hgt in ($islH * 1.4), ($islH * 0.95), ($islH * 1.0), $lyH) { $rd = New-Object Windows.Controls.RowDefinition; $rd.Height = New-Object Windows.GridLength $hgt; $outer.RowDefinitions.Add($rd) }
    # row 0: cover, title / artist, waveform
    $top = New-Object Windows.Controls.Grid
    foreach ($w in 'Auto', '*', 'Auto') { $cd = New-Object Windows.Controls.ColumnDefinition; $cd.Width = $(if ($w -eq '*') { New-Object Windows.GridLength 1, 'Star' } else { [Windows.GridLength]::Auto }); $top.ColumnDefinitions.Add($cd) }
    $cv = New-CoverBox ($islH * 1.4) ($xpRi * 0.75); $cv.VerticalAlignment = 'Center'
    $cv.Cursor = 'Hand'; $cv.ToolTip = 'Open player'; $cv.Add_MouseLeftButtonUp({ Open-MediaApp })
    $cv.RenderTransformOrigin = New-Object Windows.Point 0.5, 0.5; $cs = New-Object Windows.Media.ScaleTransform; $cv.RenderTransform = $cs
    foreach ($p in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) { $cs.BeginAnimation($p, (New-Keys @(@(0,0.7), @(80,0.7), @(560,1,(New-Object Spring))))) }
    $tx = New-Object Windows.Controls.StackPanel; $tx.VerticalAlignment = 'Center'; $tx.Margin = New-Object Windows.Thickness ($islH * 0.4), 0, ($islH * 0.3), 0
    $t1 = New-ActText $(if ($script:media.Title) { $script:media.Title } else { 'Now playing' }) '#FFFFFF'; $t1.TextTrimming = 'CharacterEllipsis'; $t1.FontSize = $islH * 0.46
    $t2 = New-ActText $(if ($script:media.Artist) { $script:media.Artist } else { '' }) '#8CFFFFFF'; $t2.FontSize = $islH * 0.42; $t2.FontWeight = 'Medium'; $t2.TextTrimming = 'CharacterEllipsis'
    [void]$tx.Children.Add($t1); [void]$tx.Children.Add($t2)
    $eq = New-MediaWave ($islH * 0.36); $eq.VerticalAlignment = 'Top'; $eq.Margin = New-Object Windows.Thickness 0, ($islH * 0.2), 0, 0
    [Windows.Controls.Grid]::SetColumn($tx, 1); [Windows.Controls.Grid]::SetColumn($eq, 2)
    [void]$top.Children.Add($cv); [void]$top.Children.Add($tx); [void]$top.Children.Add($eq)
    # row 1: elapsed, bar, remaining
    $pr = New-Object Windows.Controls.Grid; $pr.VerticalAlignment = 'Center'
    foreach ($w in 'Auto', '*', 'Auto') { $cd = New-Object Windows.Controls.ColumnDefinition; $cd.Width = $(if ($w -eq '*') { New-Object Windows.GridLength 1, 'Star' } else { [Windows.GridLength]::Auto }); $pr.ColumnDefinitions.Add($cd) }
    $te = New-ActText '0:00' '#80FFFFFF'; $te.FontSize = $islH * 0.3; $te.FontWeight = 'Medium'; $te.VerticalAlignment = 'Center'
    $tr = New-ActText '-0:00' '#80FFFFFF'; $tr.FontSize = $islH * 0.3; $tr.FontWeight = 'Medium'; $tr.VerticalAlignment = 'Center'
    $track = New-Object Windows.Controls.Border; $track.Height = $islH * 0.17; $track.CornerRadius = New-Object Windows.CornerRadius ($islH * 0.085); $track.Background = New-Brush '#33FFFFFF'
    $track.Margin = New-Object Windows.Thickness ($islH * 0.35), 0, ($islH * 0.35), 0; $track.VerticalAlignment = 'Center'; $track.ClipToBounds = $true
    $fill = New-Object Windows.Controls.Border; $fill.Background = New-Brush '#C8FFFFFF'; $fill.CornerRadius = $track.CornerRadius; $fill.HorizontalAlignment = 'Stretch'
    $fill.RenderTransformOrigin = New-Object Windows.Point 0, 0.5; $fs = New-Object Windows.Media.ScaleTransform 0, 1; $fill.RenderTransform = $fs; $track.Child = $fill
    # seek: drag along the bar (or click a spot); the wheel over it nudges 5 s. A tall invisible strip makes it easy
    # to grab, and the bar thickens while you hold it (like the iPhone's player)
    $hit = New-Object Windows.Controls.Grid; $hit.Background = [Windows.Media.Brushes]::Transparent; $hit.Height = $islH * 0.75; $hit.Cursor = 'Hand'
    [void]$hit.Children.Add($track); [Windows.Controls.Grid]::SetColumn($hit, 1); [Windows.Controls.Grid]::SetColumn($tr, 2)
    $hit.Add_MouseLeftButtonDown({ $_.Handled = $true; [void]$this.CaptureMouse(); Set-SeekDrag $this $_ $true })
    $hit.Add_MouseMove({ if ($script:mpDrag -ne $null -and $this.IsMouseCaptured) { Set-SeekDrag $this $_ $false } })
    $hit.Add_MouseLeftButtonUp({ $_.Handled = $true; if ($this.IsMouseCaptured) { $this.ReleaseMouseCapture() }; End-SeekDrag })
    $hit.Add_MouseWheel({ $_.Handled = $true; $e = [double]$script:media.End; if ($e -le 0) { return }
      Seek-Media ([math]::Max(0.0, [math]::Min($e, (Get-MediaPos) + $(if ($_.Delta -gt 0) { 5.0 } else { -5.0 })))) })
    [void]$pr.Children.Add($te); [void]$pr.Children.Add($hit); [void]$pr.Children.Add($tr)
    $script:mpUi = @{ E = $te; R = $tr; F = $fs; T = $track }; Update-MediaPos
    # row 2: previous, play/pause, next (centred) and output (right)
    $cr = New-Object Windows.Controls.Grid
    $ctl = New-Object Windows.Controls.StackPanel; $ctl.Orientation = 'Horizontal'; $ctl.HorizontalAlignment = 'Center'; $ctl.VerticalAlignment = 'Center'
    [void]$ctl.Children.Add((New-MediaButton ([string][char]0xE892) 'prev' ($islH * 0.5)))
    [void]$ctl.Children.Add((New-MediaButton $(if ($script:media.Playing) { [string][char]0xE769 } else { [string][char]0xE768 }) 'toggle' ($islH * 0.66)))
    [void]$ctl.Children.Add((New-MediaButton ([string][char]0xE893) 'next' ($islH * 0.5)))
    $outB = New-Object Windows.Controls.TextBlock; $outB.FontFamily = $actIconFont; $outB.Text = [string][char]0xE7F5; $outB.FontSize = $islH * 0.46
    $outB.Foreground = New-Brush '#B3FFFFFF'; $outB.HorizontalAlignment = 'Right'; $outB.VerticalAlignment = 'Center'; $outB.ToolTip = 'Sound output'; $outB.Cursor = 'Hand'
    $outB.Add_MouseLeftButtonUp({ Start-Process 'ms-settings:sound' })
    # lyrics button (left): lights up while on, and the pill grows a lyrics row
    $lyB = New-Object Windows.Controls.TextBlock; $lyB.FontFamily = $actIconFont; $lyB.Text = [string][char]0xE8D2; $lyB.FontSize = $islH * 0.46
    $lyB.Foreground = New-Brush $(if ($script:lyOn) { '#FFFFFF' } else { '#66FFFFFF' }); $lyB.HorizontalAlignment = 'Left'; $lyB.VerticalAlignment = 'Center'
    $lyB.ToolTip = 'Lyrics'; $lyB.Cursor = 'Hand'; $lyB.Background = [Windows.Media.Brushes]::Transparent
    $lyB.Add_MouseLeftButtonUp({ Switch-Lyrics })
    [void]$cr.Children.Add($ctl); [void]$cr.Children.Add($outB); [void]$cr.Children.Add($lyB)
    $rows = @($top, $pr, $cr); $script:lyX = $null
    if ($lyH) {   # row 3: current line big (up to two lines), the next one dim below
      $lp = New-Object Windows.Controls.StackPanel; $lp.VerticalAlignment = 'Top'; $lp.Margin = New-Object Windows.Thickness ($islH * 0.1), ($islH * 0.35), ($islH * 0.1), 0; $lp.ClipToBounds = $true
      $lc = New-ActText '' '#FFFFFF'; $lc.FontSize = $islH * 0.56; $lc.FontWeight = 'Bold'; $lc.TextWrapping = 'Wrap'; $lc.MaxHeight = $islH * 0.56 * 2.7; $lc.TextTrimming = 'CharacterEllipsis'
      $ln = New-ActText '' '#7AFFFFFF';   # next lyric line, dimmed: 4.9:1 on the black island (was #59, 3.0:1)
      $ln.FontSize = $islH * 0.44; $ln.TextTrimming = 'CharacterEllipsis'; $ln.Margin = New-Object Windows.Thickness 0, ($islH * 0.15), 0, 0
      $ly = New-Object Windows.Media.TranslateTransform; $lc.RenderTransform = $ly
      [void]$lp.Children.Add($lc); [void]$lp.Children.Add($ln); $rows += $lp
      $script:lyX = @{ C = $lc; N = $ln; Y = $ly; P = $lp }; $script:lyIdx = -2
    }
    # rows rise in one after another
    $k = 0
    foreach ($el in $rows) {
      [Windows.Controls.Grid]::SetRow($el, $k); $tt = New-Object Windows.Media.TranslateTransform; $el.RenderTransform = $tt
      $tt.BeginAnimation([Windows.Media.TranslateTransform]::YProperty, (New-Keys @(@(0,($islH * 0.35)), @((60 + 50 * $k),($islH * 0.35)), @((520 + 50 * $k),0,(New-Object Spring)))))
      $el.BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Keys @(@(0,0), @((60 + 50 * $k),0), @((300 + 50 * $k),1)))); [void]$outer.Children.Add($el); $k++
    }
    [void]$b.Children.Add($outer)
  } 0
}
# waveform: five rounded bars moving at different speeds (compact pill and player)
function New-MediaWave([double]$h) {
  $eq = New-Object Windows.Controls.StackPanel; $eq.Orientation = 'Horizontal'; $eq.Height = $h
  $soft = New-Object Windows.Media.Animation.SineEase; $soft.EasingMode = 'EaseInOut'; $k = 0
  foreach ($ms in 420, 300, 520, 360, 460) {
    $r = New-Object Windows.Controls.Border; $r.Width = $h * 0.16; $r.Margin = New-Object Windows.Thickness ($h * 0.07), 0, ($h * 0.07), 0
    $r.CornerRadius = New-Object Windows.CornerRadius ($h * 0.08); $r.Background = New-Brush '#D0D0D8'; $r.VerticalAlignment = 'Center'
    $a = New-Anim ($h * 0.22) $h $ms ($k * 60) $soft; $a.AutoReverse = $true; $a.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever
    if (-not $script:media.Playing) { $r.Height = $h * 0.22 } else { $r.BeginAnimation([Windows.FrameworkElement]::HeightProperty, $a) }; [void]$eq.Children.Add($r); $k++
  }
  $eq
}
function Seek-Media([double]$sec) {
  try { $ses = $script:media.Ses; if (-not $ses) { return }
    [void]$ses.TryChangePlaybackPositionAsync([long]($sec * 10000000))   # 100-ns ticks
    $script:media.Pos = $sec; $script:media.PosAt = Get-Date; Update-MediaPos; Write-Log ("media: seek {0:N0} s" -f $sec)
  } catch { Write-Log "media seek: $_" }
}
function Set-SeekDrag($el, $ev, [bool]$start) {
  $w = $el.ActualWidth - $islH * 0.7; if ($w -le 0) { return }
  $x = $ev.GetPosition($el).X - $islH * 0.35; $script:mpDrag = [math]::Max(0.0, [math]::Min(1.0, $x / $w))
  if ($start -and $script:mpUi.T) { $sp = New-Object Spring
    $script:mpUi.T.BeginAnimation([Windows.FrameworkElement]::HeightProperty, (New-Keys @(@(0,$script:mpUi.T.ActualHeight), @(260,($islH * 0.3),$sp)))) }
  Update-MediaPos
}
function End-SeekDrag {
  if ($null -eq $script:mpDrag) { return }; $fr = $script:mpDrag; $script:mpDrag = $null
  if ($script:mpUi -and $script:mpUi.T) { $sp = New-Object Spring
    $script:mpUi.T.BeginAnimation([Windows.FrameworkElement]::HeightProperty, (New-Keys @(@(0,$script:mpUi.T.ActualHeight), @(320,($islH * 0.17),$sp)))) }
  if ([double]$script:media.End -gt 0) { Seek-Media ($fr * [double]$script:media.End) }
}
function Update-MediaPos {
  $u = $script:mpUi; if (-not $u) { return }
  $p = Get-MediaPos; $e = [double]$script:media.End
  if ($null -ne $script:mpDrag -and $e -gt 0) { $p = $script:mpDrag * $e }   # dragging: show where you'll land
  $u.E.Text = Format-Secs $p; $u.R.Text = '-' + (Format-Secs ([math]::Max(0, $e - $p))); $u.F.ScaleX = $(if ($e -gt 0) { $p / $e } else { 0 })
}
$mpTick = New-Object Windows.Threading.DispatcherTimer; $mpTick.Interval = [TimeSpan]::FromMilliseconds(100)
# runs only with a song on screen or a lyrics download pending; Show-Activity and the lyrics fetch start it again
$mpTick.Add_Tick({ if ($script:activity.Kind -eq 'media-x') { Update-MediaPos } else { $script:mpUi = $null }; Update-Lyrics
  if ($script:activity.Kind -notin 'media', 'media-x' -and -not $script:lyTask) { $mpTick.Stop() } }); $mpTick.Start()
# hover in -> player; hover out (a moment later) -> back to the compact now-playing pill
$mdHoverT = New-Object Windows.Threading.DispatcherTimer; $mdHoverT.Interval = [TimeSpan]::FromMilliseconds(1000)
$mdHoverT.Add_Tick({ $mdHoverT.Stop(); if (-not $script:media.Hover) { return }; if ($script:activity.Kind -eq 'media') { Show-MediaPlayer } elseif ($script:activity.Kind -eq 'prog') { Show-ProgressDetail } elseif ($script:activity.Kind -eq 'timer') { Show-TimerX } elseif ($script:activity.Kind -like 'kbl-[1-6]') { Show-KbPanel } })
$actPill.Add_MouseEnter({ $script:media.Hover = $true; if ($script:activity.Kind -in 'media', 'prog', 'timer' -or $script:activity.Kind -like 'kbl-[1-6]') { $mdHoverT.Stop(); $mdHoverT.Start() } })   # rest 1 s to open the player
# click: jump to the app behind the activity (agent > its app, download > its browser, Quick Share > Quick Share)
$agentApps = @{ claude = 'claude', 'WindowsTerminal', 'Code', 'Cursor'; claudeapp = , 'claude'; gemini = 'WindowsTerminal', 'Code'; copilot = 'WindowsTerminal', 'Code'; antigravity = 'Antigravity', 'antigravity' }
function Open-ActivitySource {
  $k = $script:activity.Kind
  if ($k -like 'ai-*') {
    $n = if ($k -like 'ai-work-*' -and $script:aiWa) { $script:aiWa.Name } else { $script:aiAn }
    if ($agentApps[$n]) { [void][WinWindow]::FocusApp([string[]]$agentApps[$n]) }; return $true
  }
  if ($k -in 'prog', 'prog-x') {
    $top = Get-ProgTop; if (-not $top) { return $false }
    if ($top.P.Kind -eq 'dl') { [void][WinWindow]::FocusApp([string[]]@($top.P.Br)); return $true }
    if ($top.P.Kind -eq 'qs') { if (-not [WinWindow]::FocusApp([string[]]@('nearby_share')) -and (Test-Path $qsExe)) { Start-Process $qsExe }; return $true }
  }
  $false
}
# one click on "Done" waits out a possible double-click before it opens
$doneClickT = New-Object Windows.Threading.DispatcherTimer; $doneClickT.Interval = [TimeSpan]::FromMilliseconds(400)
$doneClickT.Add_Tick({ $doneClickT.Stop(); if ($script:activity.Kind -like 'ai-done-*' -and (Test-AgentDone)) { Show-AgentDoneX } })
$actPill.Add_MouseLeftButtonDown({ if ($_.ClickCount -ne 2) { return }
  if ($script:activity.Kind -in 'media', 'media-x') { Open-MediaApp }   # double-click the music pill: the player app
  elseif ($script:activity.Kind -like 'ai-done-*' -and (Test-AgentDone)) { $script:skipUp = $true; Dismiss-AgentDone } })   # double-click "Done": dismissed
$actPill.Add_MouseLeftButtonUp({ $mdHoverT.Stop()
  if ($script:skipUp) { $script:skipUp = $false; return }   # the second click of a dismissing double-click
  if ($script:activity.Kind -like 'ai-done-*' -and (Test-AgentDone)) { $doneClickT.Stop(); $doneClickT.Start(); return }
  if (Open-ActivitySource) { return }
  if ($script:activity.Kind -eq 'media') { Show-MediaPlayer } elseif ($script:activity.Kind -eq 'prog') { Show-ProgressDetail } elseif ($script:activity.Kind -eq 'timer') { Show-TimerX } elseif ($script:activity.Kind -like 'kbl-[1-6]') { Show-KbPanel } })   # or click it: opens at once
# empty notch only: press puffs it out (wider than tall), release springs back with a rubbery overshoot (iOS jelly)
function Test-IdlePill { -not $script:activity.Open -and -not $script:activity.Ball -and -not $script:nOn -and -not $win.IsVisible }
$script:jelly = $false
$actPill.Add_PreviewMouseLeftButtonDown({ if (-not (Test-IdlePill)) { return }; $script:jelly = $true; $o = New-Object Windows.Media.Animation.CubicEase; $o.EasingMode = 'EaseOut'
  $actPill.BeginAnimation([Windows.FrameworkElement]::WidthProperty, (New-Keys @(@(0,$actPill.ActualWidth), @(180,($islW * 1.12),$o))))
  $actPill.BeginAnimation([Windows.FrameworkElement]::HeightProperty, (New-Keys @(@(0,$actPill.ActualHeight), @(180,($islH * 1.05),$o)))) })
$releaseJelly = { if (-not $script:jelly) { return }; $script:jelly = $false
  if (-not (Test-IdlePill)) { return }   # an activity took over mid-press: its own animations already own the size
  foreach ($p in @(@([Windows.FrameworkElement]::WidthProperty, $actPill.ActualWidth, $islW), @([Windows.FrameworkElement]::HeightProperty, $actPill.ActualHeight, $islH))) {
    $a = New-Keys @(@(0,$p[1]), @(560,$p[2],(New-Object Spring))); $a.FillBehavior = 'Stop'; $actPill.BeginAnimation($p[0], $a) } }   # Stop: base size stays islW/islH, so later direct sets still work
$actPill.Add_PreviewMouseLeftButtonUp($releaseJelly)
$actPill.Add_MouseLeave($releaseJelly)
$actPill.Add_MouseLeave({
  $script:media.Hover = $false; $mdHoverT.Stop()
  if ($script:activity.Kind -eq 'prog-x') {
    $script:pxLeaveT = New-Object Windows.Threading.DispatcherTimer; $script:pxLeaveT.Interval = [TimeSpan]::FromMilliseconds(450)
    $script:pxLeaveT.Add_Tick({ $script:pxLeaveT.Stop(); if ($script:media.Hover -or $script:activity.Kind -ne 'prog-x') { return }
      if ($script:progActive.Count) { Show-Progress } else { Close-Activity } }); $script:pxLeaveT.Start(); return
  }
  if ($script:activity.Kind -in 'timer-x', 'timer-set') {
    $script:tmLeaveT = New-Object Windows.Threading.DispatcherTimer; $script:tmLeaveT.Interval = [TimeSpan]::FromMilliseconds(450)
    $script:tmLeaveT.Add_Tick({ $script:tmLeaveT.Stop(); if ($script:media.Hover -or $script:activity.Kind -notin 'timer-x', 'timer-set') { return }
      if ($script:tm) { Show-Timer } else { Close-Activity } }); $script:tmLeaveT.Start(); return
  }
  if ($script:activity.Kind -eq 'ai-fin-x') {   # back to the small "Done" (still waiting) once the pointer leaves
    $script:dnLeaveT = New-Object Windows.Threading.DispatcherTimer; $script:dnLeaveT.Interval = [TimeSpan]::FromMilliseconds(600)
    $script:dnLeaveT.Add_Tick({ $script:dnLeaveT.Stop(); if ($script:media.Hover -or $script:activity.Kind -ne 'ai-fin-x') { return }
      if (Test-AgentDone) { Show-AgentDone $script:aiAn -Resume } else { Close-Activity } }); $script:dnLeaveT.Start(); return
  }
  if ($script:activity.Kind -in 'kbl-x', 'ai-usage') {
    $script:kbLeaveT = New-Object Windows.Threading.DispatcherTimer; $script:kbLeaveT.Interval = [TimeSpan]::FromMilliseconds(900)
    $script:kbLeaveT.Add_Tick({ $script:kbLeaveT.Stop(); if (-not $script:media.Hover -and $script:activity.Kind -in 'kbl-x', 'ai-usage') { Close-Activity } }); $script:kbLeaveT.Start(); return
  }
  if ($script:activity.Kind -ne 'media-x') { return }
  $script:media.LeaveT = New-Object Windows.Threading.DispatcherTimer; $script:media.LeaveT.Interval = [TimeSpan]::FromMilliseconds(450)
  $script:media.LeaveT.Add_Tick({ $script:media.LeaveT.Stop(); if ($script:media.Hover -or $script:activity.Kind -ne 'media-x') { return }
    if ($script:media.Playing -and $script:media.Icon) { Show-Media $script:media.Icon } else { Close-Activity } }); $script:media.LeaveT.Start()
})
# ---- lyrics: timed lines from LRCLIB (lrclib.net, fetched only while lyrics are switched on), cached in .\lyrics.
# The player gets a lyrics button and the current / next line; the compact pill rolls the current line in.
Add-Type -AssemblyName System.Net.Http
$lyDir = Join-Path $PSScriptRoot 'lyrics'; $lyFlag = Join-Path $lyDir 'on'
$script:lyOn = Test-Path $lyFlag; $script:lyLines = $null; $script:lyKey = $null; $script:lyQ = $null; $script:lyTask = $null; $script:lyIdx = -2
$script:lyHttp = New-Object Net.Http.HttpClient; $script:lyHttp.Timeout = [TimeSpan]::FromSeconds(10)
[void]$script:lyHttp.DefaultRequestHeaders.UserAgent.TryParseAdd('FakeLock/1.0')
function ConvertFrom-Lrc([string]$lrc) {
  $out = New-Object Collections.ArrayList; $ci = [Globalization.CultureInfo]::InvariantCulture
  foreach ($ln in ($lrc -split "`n")) {
    $ms = [regex]::Matches($ln, '\[(\d+):(\d+(?:\.\d+)?)\]'); if (-not $ms.Count) { continue }
    $tx = ($ln -replace '\[[^\]]*\]', '').Trim()
    foreach ($m in $ms) { [void]$out.Add([pscustomobject]@{ T = [int]$m.Groups[1].Value * 60 + [double]::Parse($m.Groups[2].Value, $ci); L = $tx }) }
  }
  if (-not $out.Count) { return $null }
  , @($out | Sort-Object T)
}
# Better Lyrics answers in TTML: one <p begin=".." >line</p> per line (word timing as inner spans); turned into LRC for the cache
function ConvertFrom-Ttml([string]$x) {
  $sb = New-Object Text.StringBuilder; $ci = [Globalization.CultureInfo]::InvariantCulture
  foreach ($m in [regex]::Matches($x, '<p\b[^>]*\bbegin="([^"]+)"[^>]*>(.*?)</p>', 'Singleline')) {
    $s = 0.0; foreach ($part in $m.Groups[1].Value.Split(':')) { $s = $s * 60 + [double]::Parse($part, $ci) }
    $tx = [Net.WebUtility]::HtmlDecode(($m.Groups[2].Value -replace '<span[^>]*ttm:role="x-bg"[^>]*>.*?</span>', '' -replace '<[^>]+>', '')).Trim()
    [void]$sb.AppendFormat($ci, "[{0:00}:{1:00.00}]{2}`n", [math]::Floor($s / 60), ($s % 60), $tx)
  }
  $sb.ToString()
}
# file name from the song; the 'v4' key prefix is bumped when sources change, so older cached misses are asked again
function Get-LyFile([string]$k) { $md = [Security.Cryptography.MD5]::Create(); Join-Path $lyDir ([BitConverter]::ToString($md.ComputeHash([Text.Encoding]::UTF8.GetBytes("v4|$k"))).Replace('-', '') + '.lrc') }
function ConvertTo-UriComponent($s) { [uri]::EscapeDataString([string]$s) }
$lyCjk = '[぀-ヿ㐀-鿿가-힯]'
# lyrics in the song's own language: a Chinese / Japanese / Korean title or artist needs lyrics in that script (LRCLIB often has only an English translation)
function Test-LyLang([string]$lrc) { $q = $script:lyQ; if (-not ("$($q.T)$($q.A)" -match $lyCjk)) { return $true }
  # most lines in that script: a translation with a Chinese credit line is not enough
  $ls = @(($lrc -split "`n") | ForEach-Object { ($_ -replace '\[[^\]]*\]', '').Trim() } | Where-Object { $_ })
  $ls.Count -and @($ls | Where-Object { $_ -match $lyCjk }).Count / $ls.Count -ge 0.5 }
# Get-Simp: lower-case, Traditional -> Simplified Chinese (NetEase titles are simplified); VB's StrConv loads on first use
function Get-Simp([string]$s) { try { if (-not $script:vbLoaded) { Add-Type -AssemblyName Microsoft.VisualBasic; $script:vbLoaded = $true }; [Microsoft.VisualBasic.Strings]::StrConv($s, [Microsoft.VisualBasic.VbStrConv]::SimplifiedChinese, 2052).ToLowerInvariant() } catch { "$s".ToLowerInvariant() } }
# NetEase: drop the credit lines ("作词 : ...") at the top
function ConvertFrom-NeteaseLyrics([string]$lrc) { (($lrc -split "`n") | Where-Object { $_ -notmatch '^\s*\[[\d:.]+\]\s*[^:：\[\]]{1,16}\s[:：]\s' }) -join "`n" }
# step 0: Better Lyrics (what ytm-rs uses; 401 = not found); 1-2: NetEase search, then its lyric;
# 3: LRCLIB exact (needs album + length); 4: LRCLIB title + artist; 5: LRCLIB title alone, length within 4 s
function Send-LyQuery([int]$step) {
  $q = $script:lyQ; if (-not $q) { return }
  if ($step -eq 3 -and -not ($q.B -and $script:media.End -gt 0)) { $step = 4 }
  $script:lyStep = $step; $script:lyTaskKey = $script:lyKey
  $u = switch ($step) {
    0 { "https://lyrics-api.boidu.dev/getLyrics?s=$(ConvertTo-UriComponent $q.T)&a=$(ConvertTo-UriComponent $q.A)" + $(if ($script:media.End -gt 0) { "&d=$([math]::Round($script:media.End))" } else { '' }) }
    1 { "https://music.163.com/api/search/get?s=$(ConvertTo-UriComponent (Get-Simp "$($q.T) $($q.A)"))&type=1&limit=10" }
    2 { "https://music.163.com/api/song/lyric?id=$($script:lyNe)&lv=1" }
    3 { "https://lrclib.net/api/get?track_name=$(ConvertTo-UriComponent $q.T)&artist_name=$(ConvertTo-UriComponent $q.A)&album_name=$(ConvertTo-UriComponent $q.B)&duration=$([math]::Round($script:media.End))" }
    4 { "https://lrclib.net/api/search?track_name=$(ConvertTo-UriComponent $q.T)&artist_name=$(ConvertTo-UriComponent $q.A)" }
    default { "https://lrclib.net/api/search?track_name=$(ConvertTo-UriComponent $q.T)" } }
  try { $script:lyTask = $script:lyHttp.GetStringAsync($u); $mpTick.Start() } catch { $script:lyTask = $null }
}
# a new song: cached lyrics load at once, otherwise ask LRCLIB (only while lyrics are on)
function Start-Lyrics([string]$title, [string]$artist, [string]$album) {
  $script:lyLines = $null; $script:lyIdx = -2; $script:lyTask = $null; $script:lyQ = $null
  if (-not $title) { return }
  # search on the bare song name: YouTube titles carry "-電影〈...〉主題曲", "(Official Video)" and the like
  $clean = ($title -split '\s*[-–—|〈《「【(（\[]')[0].Trim(); if (-not $clean) { $clean = $title }
  $script:lyKey = "$title|$artist"; $script:lyQ = @{ T = $clean; A = $artist; B = $album }
  $f = Get-LyFile $script:lyKey
  if (Test-Path $f) { $script:lyLines = ConvertFrom-Lrc ([IO.File]::ReadAllText($f)) }
  elseif ($script:lyOn) { Send-LyQuery 0 }
}
function Update-LyFetch {
  $t = $script:lyTask; if (-not $t -or -not $t.IsCompleted) { return }; $script:lyTask = $null
  if ($script:lyTaskKey -ne $script:lyKey) { return }   # the song changed meanwhile
  $lrc = $null; $netFail = $false
  if ($t.IsFaulted) { $netFail = $script:lyStep -ge 3 -and -not ("$($t.Exception.InnerException.Message)" -match '404') }   # Better Lyrics errors: just move on to LRCLIB
  elseif ($script:lyStep -eq 0) { try { $tt = ($t.Result | ConvertFrom-Json).ttml; if ($tt) { $lrc = ConvertFrom-Ttml $tt } } catch { Write-Log "lyrics: Better Lyrics reply unreadable: $_" } }
  elseif ($script:lyStep -eq 1) {   # NetEase search: the hit closest in length (within 4 s), else the first
    $script:lyNe = $null
    try { $ss = @(($t.Result | ConvertFrom-Json).result.songs)
      $want = Get-Simp $script:lyQ.T; $ss = @($ss | Where-Object { (Get-Simp $_.name) -like "$want*" })   # same song name (NetEase is simplified)
      $hit = $ss | Where-Object { $script:media.End -gt 0 -and [math]::Abs($_.duration / 1000 - $script:media.End) -lt 4 } | Select-Object -First 1
      if (-not $hit -and -not ($script:media.End -gt 0)) { $hit = $ss | Select-Object -First 1 }; if ($hit) { $script:lyNe = $hit.id } } catch { Write-Log "lyrics: NetEase search reply unreadable: $_" }   # length known: only a hit that matches it
    if ($script:lyNe) { Send-LyQuery 2 } else { Send-LyQuery 3 }; return }
  elseif ($script:lyStep -eq 2) { try { $lrc = ConvertFrom-NeteaseLyrics ([string]($t.Result | ConvertFrom-Json).lrc.lyric) } catch { Write-Log "lyrics: NetEase lyric reply unreadable: $_" } }
  else { try { $j = $t.Result | ConvertFrom-Json
      $c = @($j) | Where-Object { $_.syncedLyrics -and (Test-LyLang $_.syncedLyrics) -and ($script:lyStep -lt 5 -or -not $script:media.End -or [math]::Abs([double]$_.duration - $script:media.End) -lt 4) } | Select-Object -First 1
      if ($c) { $lrc = [string]$c.syncedLyrics } } catch { Write-Log "lyrics: LRCLIB reply unreadable: $_" } }
  if ($lrc -and -not ((ConvertFrom-Lrc $lrc) -and (Test-LyLang $lrc))) { $lrc = $null }
  if (-not $lrc -and $script:lyStep -lt 5 -and -not $netFail) { Send-LyQuery ($script:lyStep + 1); return }
  if (-not $netFail) {   # cache hits and misses (an empty file = no lyrics); a network error is retried next time
    try { if (-not (Test-Path $lyDir)) { [void](New-Item -ItemType Directory $lyDir) }; [IO.File]::WriteAllText((Get-LyFile $script:lyKey), $(if ($lrc) { $lrc } else { '' }), [Text.Encoding]::UTF8) } catch { Write-Log "lyrics: cache write failed: $_" } }
  $script:lyLines = if ($lrc) { ConvertFrom-Lrc $lrc } else { $null }; $script:lyIdx = -2
  Write-Log "lyrics: $(if ($script:lyLines) { "$($script:lyLines.Count) lines" } elseif ($netFail) { 'network error' } else { 'none' }) for $($script:lyKey)"
  Redo-Media
}
function Get-LyIdx { $l = $script:lyLines; if (-not $l) { return -1 }; $p = (Get-MediaPos) + 0.25; $i = -1
  for ($k = 0; $k -lt $l.Count; $k++) { if ($l[$k].T -le $p) { $i = $k } else { break } }; $i }
function Get-LyText([int]$i) { if (-not $script:lyLines -or $i -lt 0 -or $i -ge $script:lyLines.Count) { return [string][char]0x266A }
  $t = $script:lyLines[$i].L; if ($t) { $t } else { [string][char]0x266A } }
# cover clicked in the player: bring the music app's window to the front
function Open-MediaApp {
  $n = [IO.Path]::GetFileNameWithoutExtension(("$($script:media.App)" -split '!')[0])
  $p = Get-Process -Name $n -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero } | Select-Object -First 1
  if ($p -and [WinWindow]::FocusApp(@($n))) { Close-Activity } else { Write-Log "media: no window for $($script:media.App)" }
}
# the player's lyrics button: remembered across restarts by the lyrics\on file
function Switch-Lyrics {
  $script:lyOn = -not $script:lyOn
  try { if ($script:lyOn) { if (-not (Test-Path $lyDir)) { [void](New-Item -ItemType Directory $lyDir) }; [IO.File]::WriteAllText($lyFlag, '1') } else { Remove-Item $lyFlag -ErrorAction SilentlyContinue } } catch { Write-Log "lyrics: could not save the on/off switch: $_" }
  Write-Log "lyrics: $(if ($script:lyOn) { 'on' } else { 'off' })"
  if ($script:lyOn -and -not $script:lyLines -and -not $script:lyTask -and $script:lyQ) { Start-Lyrics $script:lyQ.T $script:lyQ.A $script:lyQ.B }
  if ($script:activity.Kind -eq 'media-x') { $script:activity.Kind = 'media-r'; Show-MediaPlayer }
}
# rebuild an open music pill (cover or lyrics arrived): a different kind makes Show-Activity crossfade in the new content
function Redo-Media { if ($script:activity.Kind -eq 'media') { $script:activity.Kind = 'media-r'; Show-Media $script:media.Icon }
  elseif ($script:activity.Kind -eq 'media-x') { $script:activity.Kind = 'media-r'; Show-MediaPlayer } }
# one clipped lyric strip: each new line springs up from below, a line too long scrolls left, the far end fades out
function New-LyLine([double]$w, [double]$fs, [string]$color) {
  $c = New-Object Windows.Controls.Canvas; $c.Width = $w; $c.Height = $fs * 1.6; $c.ClipToBounds = $true; $c.VerticalAlignment = 'Center'
  $m = New-Object Windows.Media.LinearGradientBrush; $m.MappingMode = 'Absolute'; $m.StartPoint = New-Object Windows.Point 0, 0; $m.EndPoint = New-Object Windows.Point $w, 0   # absolute: the clipped overflow must not stretch the fade
  # the left edge fades (stop 0 -> 0) only once a long line scrolls
  foreach ($s in @(0, 1), @(0.06, 1), @(0.78, 1), @(1, 0)) { $m.GradientStops.Add((New-Object Windows.Media.GradientStop ([Windows.Media.Color]::FromArgb([byte](255 * $s[1]), 0, 0, 0)), $s[0])) }
  $c.OpacityMask = $m
  $t = New-ActText '' $color; $t.Tag = $m; $t.FontSize = $fs; $t.FontWeight = 'SemiBold'; [Windows.Media.TextOptions]::SetTextHintingMode($t, 'Animated')
  $tg = New-Object Windows.Media.TranslateTransform; $t.RenderTransform = $tg; [void]$c.Children.Add($t)
  @{ C = $c; T = $t; X = $tg; W = $w }
}
function Set-LyLine($u, [string]$txt, [bool]$roll) {
  $YP = [Windows.Media.TranslateTransform]::YProperty; $XP = [Windows.Media.TranslateTransform]::XProperty; $OP = [Windows.UIElement]::OpacityProperty
  $ease = New-Object Windows.Media.Animation.SineEase; $ease.EasingMode = 'EaseInOut'
  if ($roll -and $u.T.Text) {   # the old line keeps going up and fades while the new one comes up under it: one continuous roll
    $gh = New-ActText $u.T.Text '#FFFFFF'; $gh.FontSize = $u.T.FontSize; $gh.FontWeight = $u.T.FontWeight
    [Windows.Controls.Canvas]::SetTop($gh, [Windows.Controls.Canvas]::GetTop($u.T))
    $gt = New-Object Windows.Media.TranslateTransform $u.X.X, 0; $gh.RenderTransform = $gt; [void]$u.C.Children.Add($gh)
    $gt.BeginAnimation($YP, (New-Anim 0 (-$u.C.Height * 0.9) 460 0 $ease)); $gh.BeginAnimation($OP, (New-Anim 1 0 380 0 $ease))
    $script:lyGhost = @{ C = $u.C; G = $gh }; $rt = New-Object Windows.Threading.DispatcherTimer; $rt.Interval = [TimeSpan]::FromMilliseconds(500)
    $rt.Tag = $script:lyGhost; $rt.Add_Tick({ $this.Stop(); [void]$this.Tag.C.Children.Remove($this.Tag.G) }); $rt.Start() }
  $u.T.Text = $txt; $u.T.Measure((New-Object Windows.Size ([double]::PositiveInfinity), ([double]::PositiveInfinity)))
  [Windows.Controls.Canvas]::SetTop($u.T, ($u.C.Height - $u.T.DesiredSize.Height) / 2)
  if ($roll) { $u.X.BeginAnimation($YP, (New-Anim ($u.C.Height * 0.9) 0 460 0 $ease))
    $u.T.BeginAnimation($OP, (New-Anim 0 1 380 0 $ease)) }
  if ($u.Fit) {   # compact pill: grows / shrinks to the line, between the plain music pill and the cap
    $w = [math]::Max($islWA * 1.27, [math]::Min($islWA * 1.6, $u.T.DesiredSize.Width + $u.W0))
    $u.W = $w - $u.W0; $u.C.Width = $u.W
    if ([math]::Abs($w - $script:activity.W) -gt 1) { $script:activity.W = $w; Set-ActGroup $w
      $actPill.BeginAnimation([Windows.FrameworkElement]::WidthProperty, (New-Keys @(@(0, $actPill.ActualWidth), @(520, $w, (New-Object Spring))))) } }
  $u.T.Tag.EndPoint = New-Object Windows.Point $u.W, 0; $fits = $u.T.DesiredSize.Width -le $u.W
  $u.C.OpacityMask = $(if ($fits) { $null } else { $u.T.Tag })   # fade only when the line runs past the edge
  $over = $u.T.DesiredSize.Width - $u.W * 0.78  # past the fade: scroll so the end of the line comes into view
  if ($fits) { $over = 0 }
  $s0 = $u.T.Tag.GradientStops[0]; $CP = [Windows.Media.GradientStop]::ColorProperty
  $s0.BeginAnimation($CP, $null); $s0.Color = [Windows.Media.Color]::FromArgb(255, 0, 0, 0)
  if ($over -gt 0) { $u.X.BeginAnimation($XP, (New-Keys @(@(0, 0), @(1100, 0), @((1100 + $over * 16), (-$over)))))   # linear: constant speed
    $ca = New-Object Windows.Media.Animation.ColorAnimation ([Windows.Media.Color]::FromArgb(0, 0, 0, 0)), ([Windows.Duration][TimeSpan]::FromMilliseconds(250)); $ca.BeginTime = [TimeSpan]::FromMilliseconds(1100)
    $s0.BeginAnimation($CP, $ca) } else { $u.X.BeginAnimation($XP, $null); $u.X.X = 0 }
}
function Update-Lyrics {
  Update-LyFetch
  if ($script:activity.Kind -ne 'media') { $script:lyUi = $null }; if ($script:activity.Kind -ne 'media-x') { $script:lyX = $null }
  if (-not ($script:lyUi -or $script:lyX)) { return }
  $i = Get-LyIdx; if ($i -eq $script:lyIdx) { return }
  $roll = $script:lyIdx -ne -2; $script:lyIdx = $i
  if ($script:lyUi) { Set-LyLine $script:lyUi (Get-LyText $i) $roll }
  if ($script:lyX) { $x = $script:lyX
    if (-not $script:lyLines) { $x.C.Text = $(if ($script:lyTask) { 'Looking for lyrics' + [char]0x2026 } else { 'No lyrics for this song' }); $x.N.Text = ''; return }
    $x.C.Text = Get-LyText $i; $x.N.Text = $(if ($i + 1 -lt $script:lyLines.Count) { Get-LyText ($i + 1) } else { '' })
    if ($roll) { $se = New-Object Windows.Media.Animation.SineEase; $se.EasingMode = 'EaseInOut'
      $x.Y.BeginAnimation([Windows.Media.TranslateTransform]::YProperty, (New-Anim ($islH * 0.5) 0 460 0 $se))
      $x.P.BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Anim 0.15 1 400 0 $se)) } }
}
# Show-Media [img]: the "now playing" pill, showing the song cover (or the player app's icon); with lyrics on, wider, the current line rolling in.
function Show-Media($img) { if (-not (On 'media') -or $script:media.Hid) { return };
  $script:media.Img = $img; if ($img) { $script:media.Icon = $img }
  $lyW = 0; $lyW0 = $islH * 2.7  # pill width not for text: margins, cover + gap, waveform + gap
  if ($script:lyOn -and $script:lyLines) {   # open at the width the current line needs (Set-LyLine keeps it fitted after)
    $mt = New-ActText (Get-LyText (Get-LyIdx)) '#FFFFFF'; $mt.FontSize = $islH * 0.4; $mt.Measure((New-Object Windows.Size ([double]::PositiveInfinity), ([double]::PositiveInfinity)))
    $lyW = [math]::Max($islWA * 1.27, [math]::Min($islWA * 1.6, $mt.DesiredSize.Width + $lyW0)); $script:activity.W = $lyW }
  $data = @{
    Media = $script:media
    LyricsOn = [bool]$script:lyOn
    LyricsAvailable = [bool]$script:lyLines
    Playing = [bool]$script:media.Playing
    Recording = [bool]$script:rec
    Pinned = $script:pinned
  }
  Show-Activity 'media' $(if ($lyW) { $lyW } else { $cmpW }) $islH {
    param($b, $data)
    $g = New-Object Windows.Controls.Grid; $g.Margin = New-Object Windows.Thickness ($islH * 0.3), 0, ($islH * 0.45), 0
    if ($data.Media.Cover) { $i = New-CoverBox ($islH * 0.66) ($islH * 0.16) $data.Media }   # the song's cover, small and rounded
    elseif ($data.Media.Img) {
      $i = New-Object Windows.Controls.Image; $i.Source = $data.Media.Img; $i.Width = $islH * 0.58; $i.Height = $islH * 0.58
      [Windows.Media.RenderOptions]::SetBitmapScalingMode($i, 'HighQuality')
    } else { $i = New-Object Windows.Controls.TextBlock; $i.FontFamily = $actIconFont; $i.Text = [string][char]0xE8D6; $i.FontSize = $islH * 0.44; $i.Foreground = [Windows.Media.Brushes]::White }
    $i.HorizontalAlignment = 'Left'; $i.VerticalAlignment = 'Center'
    $i.RenderTransformOrigin = New-Object Windows.Point 0.5, 0.5; $sc = New-Object Windows.Media.ScaleTransform; $i.RenderTransform = $sc
    $sp = New-Object Spring
    foreach ($p in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) { $sc.BeginAnimation($p, (New-Keys @(@(0,0.4), @(120,0.4), @(560,1,$sp)))) }
    $script:lyUi = $null; $eq = New-MediaWave ($islH * 0.42); $eq.HorizontalAlignment = 'Right'; $eq.VerticalAlignment = 'Center'
    [void]$g.Children.Add($i); [void]$g.Children.Add($eq)
    if ($lyW -and $data.LyricsOn -and $data.LyricsAvailable) {   # the line sits between cover and waveform; its far end fades as it reaches the waveform
      $u = New-LyLine ($lyW - $lyW0) ($islH * 0.4) '#FFFFFF'; $u.C.HorizontalAlignment = 'Left'; $u.C.Margin = New-Object Windows.Thickness ($islH * 0.91), 0, 0, 0
      $u.Fit = $true; $u.W0 = $lyW0; [void]$g.Children.Add($u.C)
      $script:lyUi = $u; $script:lyIdx = Get-LyIdx; Set-LyLine $u (Get-LyText $script:lyIdx) $true }
    [void]$b.Children.Add($g)
  } $(if ($data.Playing -and (-not $data.Recording -or $data.Pinned -eq 'media')) { 0 } else { 3000 }) $data
}
try {
  $null = [Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control, ContentType = WindowsRuntime]
  $script:media.MgrTask = Start-WinRT ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
} catch { Write-Log "now playing unavailable: $_" }
$mdPoll = New-Object Windows.Threading.DispatcherTimer; $mdPoll.Interval = [TimeSpan]::FromMilliseconds(1500)
$mdPoll.Add_Tick({
  try {
    if (-not $script:media.Mgr) { if ($script:media.MgrTask -and $script:media.MgrTask.IsCompleted) { $script:media.Mgr = $script:media.MgrTask.Result }; return }
    if ($script:media.ThumbTask -and $script:media.ThumbTask.IsCompleted) {   # the song's cover arrived
      $tk = $script:media.ThumbTask; $script:media.ThumbTask = $null
      try { $bi = New-Object Windows.Media.Imaging.BitmapImage; $bi.BeginInit(); $bi.CacheOption = 'OnLoad'; $bi.DecodePixelWidth = 256
        # reflection: PowerShell sees the WinRT stream as a bare __ComObject, so the normal overload call fails
        $rs = [System.IO.WindowsRuntimeStreamExtensions].GetMethod('AsStreamForRead', [type[]]@([Windows.Storage.Streams.IInputStream])).Invoke($null, @($tk.Result))
        $ms = New-Object IO.MemoryStream; $rs.CopyTo($ms); $ms.Position = 0
        $bi.StreamSource = $ms; $bi.EndInit(); $bi.Freeze(); $script:media.Cover = $bi } catch { $script:media.Cover = $null }
      if ($script:media.Cover) { $script:media.Icon = $script:media.Cover; Redo-Media }   # pill shows the album art, not the app icon
    }
    if ($script:media.PropTask) {
      if (-not $script:media.PropTask.IsCompleted) { return }
      $pr = $script:media.PropTask.Result; $script:media.PropTask = $null
      $key = "$($script:media.App)|$($pr.Title)|$($pr.Artist)"
      $script:media.Title = $pr.Title; $script:media.Artist = $pr.Artist
      if ($key -ne $script:media.Key) {
        $script:media.Cover = $null
        if ($pr.Thumbnail) { try { $script:media.ThumbTask = Start-WinRT ($pr.Thumbnail.OpenReadAsync()) ([Windows.Storage.Streams.IRandomAccessStreamWithContentType]) } catch { Write-Log "cover art: $_" } }
        $first = $null -eq $script:media.Key; $script:media.Key = $key
        Start-Lyrics $pr.Title $pr.Artist $pr.AlbumTitle
        if (-not $first -and $pr.Title) { Write-Log "now playing: $($pr.Title)"; Show-Media (Get-AppIcon $script:media.App) }
      }
      return
    }
    $ses = $script:media.Mgr.GetCurrentSession(); $script:media.Ses = $ses
    if (-not $ses) { $script:media.Playing = $false; return }
    $playing = "$($ses.GetPlaybackInfo().PlaybackStatus)" -eq 'Playing'
    $was = $script:media.Playing; $script:media.Playing = $playing
    if ($playing -and -not $was) { $script:media.Icon = if ($script:media.Cover) { $script:media.Cover } else { Get-AppIcon $ses.SourceAppUserModelId }; Refresh-Ongoing }   # newest first: the song takes the centre
    elseif ($was -and -not $playing) { if ($script:activity.Kind -eq 'media') { Close-Activity } else { Refresh-Ongoing } }
    try { $tl = $ses.GetTimelineProperties()   # position for the player's progress bar
      $script:media.End = ($tl.EndTime - $tl.StartTime).TotalSeconds; $script:media.Pos = ($tl.Position - $tl.StartTime).TotalSeconds; $script:media.PosAt = $tl.LastUpdatedTime.LocalDateTime } catch { Write-LogOnce 'timeline' "media position unavailable: $_" }
    if ($playing) { $script:media.App = $ses.SourceAppUserModelId
      $script:media.PropTask = Start-WinRT ($ses.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties]) }
  } catch { Write-Log "now playing poll: $_"; $script:media.PropTask = $null }
})
$mdPoll.Start()

# ----- devices: Bluetooth earbuds / phone connect and disconnect -----
# concept-film glow: a coloured light runs once along the pill's sides and bottom (no top: it meets the screen edge)
# -Ms sweep time, -Blur glow size, -Passes sweeps; colour 'rainbow' = a rainbow band drifting round instead of one sweep
function Add-GlowEdge($b, [string]$color, [double]$h, [int]$Ms = 1100, [double]$Blur = 10, [int]$Passes = 1) {
  $r = Get-PillR $h ([math]::Min($h * 0.42, $islH * 0.95))
  $rainbow = $color -eq 'rainbow'; if ($rainbow) { $color = '#BF5AF2' }
  $c = [Windows.Media.ColorConverter]::ConvertFromString($color); $clear = [Windows.Media.Color]::FromArgb(0, $c.R, $c.G, $c.B)
  $br = New-Object Windows.Media.LinearGradientBrush; $br.StartPoint = New-Object Windows.Point 0, 0.5; $br.EndPoint = New-Object Windows.Point 1, 0.5
  $s1 = New-Object Windows.Media.GradientStop $clear, -0.6; $s2 = New-Object Windows.Media.GradientStop $c, -0.3; $s3 = New-Object Windows.Media.GradientStop $clear, 0
  if ($rainbow) {
    $br.SpreadMethod = 'Repeat'; $br.EndPoint = New-Object Windows.Point 0.5, 0.5; $k = 0
    foreach ($hx in '#FF453A', '#FF9F0A', '#FFD60A', '#30D158', '#64D2FF', '#0A84FF', '#BF5AF2', '#FF453A') { $br.GradientStops.Add((New-Object Windows.Media.GradientStop ([Windows.Media.ColorConverter]::ConvertFromString($hx)), ($k / 7))); $k++ }
    $tt = New-Object Windows.Media.TranslateTransform; $br.RelativeTransform = $tt
    $mv = New-Anim 0 0.5 1600; $mv.RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever; $tt.BeginAnimation([Windows.Media.TranslateTransform]::XProperty, $mv)
  } else { foreach ($x in $s1, $s2, $s3) { $br.GradientStops.Add($x) } }
  $e = New-Object Windows.Controls.Border; $e.BorderBrush = $br; $e.BorderThickness = $(if ($isIsland) { New-Object Windows.Thickness 1.6 } else { New-Object Windows.Thickness 1.6, 0, 1.6, 1.8 })
  $e.CornerRadius = New-PillCR $r; $e.IsHitTestVisible = $false
  # island: follow the pill's live radius (HUD pills are taller than $h) and draw the same squircle, so the light hugs the curve
  if ($isIsland) { [void]$e.SetBinding([Windows.Controls.Border]::CornerRadiusProperty, (New-Object Windows.Data.Binding 'CornerRadius' -Property @{ Source = $actPill })); Set-Squircle $e }
  $fx = New-Object Windows.Media.Effects.DropShadowEffect; $fx.Color = $c; $fx.ShadowDepth = 0; $fx.BlurRadius = $Blur; $fx.Opacity = $(if ($rainbow) { 0.7 } else { 1 }); $e.Effect = $fx
  [void]$b.Children.Add($e)
  $OP = [Windows.Media.GradientStop]::OffsetProperty; $ms = $Ms
  foreach ($a in @(@($s1,-0.6,1.0), @($s2,-0.3,1.3), @($s3,0,1.6))) { $an = New-Anim $a[1] $a[2] $ms 120; $an.RepeatBehavior = New-Object Windows.Media.Animation.RepeatBehavior ([double]$Passes); $a[0].BeginAnimation($OP, $an) }
  $end = 120 + $ms * $Passes; if ($rainbow) { $end = 1800 }
  $e.BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Keys @(@(0,0), @(160,1), @(($end - 100),1), @(($end + 300),0))))
}
# Silent / Ring (mute flip): the bell swings from its top and settles; silent = red crossed bell with one knock
function Show-Silent([bool]$muted) { if (-not (On 'volume')) { return };
  $script:slMuted = $muted
  Show-Activity $(if ($muted) { 'silent-on' } else { 'silent-off' }) ($islWA * 1.3) $islH {
    param($b)
    $col = if ($script:slMuted) { '#FF453A' } else { '#FFFFFF' }
    New-ActRow $b $(if ($script:slMuted) { [string][char]0xE7ED } else { [string][char]0xEA8F }) $col (New-ActText $(if ($script:slMuted) { 'Silent' } else { 'Ring' }) $col)
    $i = $script:activity.Icon; $tg = New-Object Windows.Media.TransformGroup; [void]$tg.Children.Add($i.RenderTransform); $rt = New-Object Windows.Media.RotateTransform; [void]$tg.Children.Add($rt)
    $i.RenderTransform = $tg; $i.RenderTransformOrigin = New-Object Windows.Point 0.5, 0.12
    $k = if ($script:slMuted) { @(@(0,0), @(140,0), @(260,-16), @(420,0)) } else { @(@(0,0), @(140,0), @(240,-24), @(340,20), @(440,-14), @(540,9), @(640,-4), @(760,0)) }
    $rt.BeginAnimation([Windows.Media.RotateTransform]::AngleProperty, (New-Keys $k))
  } 1500
}
# Lenovo camera key / mic key: a pill like Silent / Ring (their own pop-ups don't show under WacOS)
function Show-CamSwitch([bool]$on) { if (-not (On 'keyboard')) { return }
  $script:csOn = $on
  Show-Activity $(if ($on) { 'cam-on' } else { 'cam-off' }) ($islWA * 1.4) $islH {
    param($b); $col = if ($script:csOn) { '#30D158' } else { '#FF453A' }
    New-ActRow $b ([string][char]0xE722) $col (New-ActText $(if ($script:csOn) { 'Camera On' } else { 'Camera Off' }) $col)
  } 1500
}
function Show-MicMute([bool]$muted) { if (-not (On 'volume')) { return }
  $script:mmMuted = $muted
  Show-Activity $(if ($muted) { 'mic-off' } else { 'mic-on' }) ($islWA * 1.4) $islH {
    param($b); $col = if ($script:mmMuted) { '#FF453A' } else { '#FFFFFF' }
    New-ActRow $b $(if ($script:mmMuted) { [string][char]0xF781 } else { [string][char]0xE720 }) $col (New-ActText $(if ($script:mmMuted) { 'Mic Off' } else { 'Mic On' }) $col)
  } 1500
}
$script:micWatch = [WinAudio]::WatchMic()
$script:micLast = [WinAudio]::MicMuted()
$micT = New-Object Windows.Threading.DispatcherTimer; $micT.Interval = [TimeSpan]::FromMilliseconds(300)
$micT.Add_Tick({
  if ($script:micWatch) {
    if (-not [WinAudio]::MicChanged) { return }
    [WinAudio]::MicChanged = $false
  }
  $m = [WinAudio]::MicMuted(); if ($null -ne $m -and $null -ne $script:micLast -and $m -ne $script:micLast) { Write-Log "mic mute: $m"; if (-not $script:fsHidden) { Show-MicMute ([bool]$m) } }; $script:micLast = $m
})
$micT.Start()
# input language: whenever the input changes (English <-> Pinyin, Pinyin's 中/英 mode, any other layout) the notch
# springs open into a pill: a rounded-square glyph on the left (macOS input-menu style), the input's name on the right.
# Switching again while it is open rolls the glyph (old up and out, new up from below) and cross-fades the name.
function Get-InputInfo([int]$lang, $mode) {
  $p = $lang -band 0x3FF
  if ($p -eq 0x04) {   # Chinese: Traditional (TW / HK / MO) or Simplified (PRC / Singapore)
    if ($lang -in 0x0404, 0x0C04, 0x1404) { return @{ Key = 'zh-tw'; Glyph = '注'; Label = '繁體中文 – 注音' } }
    if ($mode -eq 0) { return @{ Key = 'zh-en'; Glyph = '英'; Label = '拼音 – 英文' } } else { return @{ Key = 'zh'; Glyph = '拼'; Label = '简体中文 – 拼音' } }
  }
  if ($p -eq 0x09) { return @{ Key = 'en'; Glyph = 'A'; Label = 'English – ABC' } }
  if ($p -eq 0x11) { return @{ Key = 'ja'; Glyph = 'あ'; Label = '日本語' } }
  if ($p -eq 0x12) { return @{ Key = 'ko'; Glyph = '한'; Label = '한국어' } }
  try { $ci = [Globalization.CultureInfo]::GetCultureInfo($lang); $nm = $ci.NativeName
    return @{ Key = "l$lang"; Glyph = $ci.TwoLetterISOLanguageName.ToUpper(); Label = $nm.Substring(0,1).ToUpper() + $nm.Substring(1) } }
  catch { return @{ Key = "l$lang"; Glyph = '?'; Label = ('Input {0:X4}' -f $lang) } }
}
$inFont = New-Object Windows.Media.FontFamily 'SF Pro Text, Segoe UI, Microsoft YaHei UI, Yu Gothic UI, Malgun Gothic'
function New-InputGlyph([string]$g) {
  $t = New-Object Windows.Controls.TextBlock; $t.Text = $g; $t.FontFamily = $inFont; $t.FontWeight = 'SemiBold'; [Windows.Media.TextOptions]::SetTextHintingMode($t, 'Animated'); $t.Foreground = New-Brush '#111114'
  $t.FontSize = $islH * $(if ($g.Length -gt 1) { 0.25 } else { 0.34 }); $t.HorizontalAlignment = 'Center'; $t.VerticalAlignment = 'Center'
  $t.RenderTransform = New-Object Windows.Media.TranslateTransform; $t
}
function Get-InputWidth([string]$label) {
  $m = New-ActText $label '#FFFFFF'; $m.FontFamily = $inFont; $m.FontWeight = 'Medium'; $m.Measure((New-Object Windows.Size 2000, 200))
  [math]::Max($islWA * 1.3, $islH * 0.5 * 2 + $islH * 0.56 + $islH * 0.45 + $m.DesiredSize.Width)
}
# Show-Input info: keyboard-language pill. If it is already open, rolls the glyph and swaps the name in place.
function Show-Input($info) { if (-not (On 'keyboard')) { return };
  $script:inInfo = $info; $w = Get-InputWidth $info.Label
  $settle = New-Object SpringSettle; $YP = [Windows.Media.TranslateTransform]::YProperty; $OP = [Windows.UIElement]::OpacityProperty
  if ($script:activity.Open -and $script:activity.Kind -eq 'input' -and $script:inHost) {
    # already open: roll the glyph and swap the name in place, then let Show-Activity re-size and hold
    $s = $islH * 0.56; $old = @($script:inHost.Children)[-1]; $new = New-InputGlyph $info.Glyph; $new.Opacity = 0; [void]$script:inHost.Children.Add($new)
    $old.RenderTransform.BeginAnimation($YP, (New-Anim 0 (-$s * 0.8) 260 0 $settle)); $old.BeginAnimation($OP, (New-Anim 1 0 160 0))
    $new.RenderTransform.BeginAnimation($YP, (New-Anim ($s * 0.8) 0 320 40 $settle)); $new.BeginAnimation($OP, (New-Anim 0 1 200 40))
    $script:inOld = $old; $rm = New-Object Windows.Threading.DispatcherTimer; $rm.Interval = [TimeSpan]::FromMilliseconds(300)
    $rm.Add_Tick({ $this.Stop(); if ($script:inOld) { [void]$script:inHost.Children.Remove($script:inOld); $script:inOld = $null } }); $rm.Start()
    $lb = $script:inLabel; $lb.BeginAnimation($OP, (New-Keys @(@(0,$lb.Opacity), @(110,0))))
    $sw = New-Object Windows.Threading.DispatcherTimer; $sw.Interval = [TimeSpan]::FromMilliseconds(110)
    $sw.Add_Tick({ $this.Stop(); $script:inLabel.Text = $script:inInfo.Label; $script:inLabel.BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Anim 0 1 200 0)) }); $sw.Start()
  }
  Show-Activity 'input' $w $islH {
    param($b)
    $s = $islH * 0.56
    $box = New-Object Windows.Controls.Border; $box.Width = $s; $box.Height = $s; $box.CornerRadius = New-Object Windows.CornerRadius ($s * 0.26); Set-Squircle $box -Clip
    $box.Background = New-Brush '#F2F2F7'; $box.ClipToBounds = $true; $box.HorizontalAlignment = 'Left'; $box.VerticalAlignment = 'Center'
    $hst = New-Object Windows.Controls.Grid; $hst.ClipToBounds = $true; $box.Child = $hst; [void]$hst.Children.Add((New-InputGlyph $script:inInfo.Glyph)); $script:inHost = $hst
    $box.RenderTransformOrigin = New-Object Windows.Point 0.5, 0.5; $sc = New-Object Windows.Media.ScaleTransform; $box.RenderTransform = $sc
    foreach ($p in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) { $sc.BeginAnimation($p, (New-Keys @(@(0,0.5), @(100,0.5), @(520,1,(New-Object Spring))))) }
    $lb = New-ActText $script:inInfo.Label '#FFFFFF'; $lb.FontFamily = $inFont; $lb.FontWeight = 'Medium'; $lb.HorizontalAlignment = 'Right'; $lb.VerticalAlignment = 'Center'; $script:inLabel = $lb
    $g = New-Object Windows.Controls.Grid; $g.Margin = New-Object Windows.Thickness ($islH * 0.5), 0, ($islH * 0.5), 0
    [void]$g.Children.Add($box); [void]$g.Children.Add($lb); [void]$b.Children.Add($g)
  } 1600
}
$script:inKey = $null; $script:inFg = [IntPtr]::Zero
$inT = New-Object Windows.Threading.DispatcherTimer; $inT.Interval = [TimeSpan]::FromMilliseconds(150)
$inT.Add_Tick({
  try {
    $fg = [WinWindow]::Fg(); if ($fg -eq [IntPtr]::Zero) { return }
    $info = Get-InputInfo ([WinWindow]::KbLang($fg)) ([WinWindow]::ImeMode($fg))
    # only a change inside the same window counts: apps keep their own input, switching apps is not a switch
    if ($null -ne $script:inKey -and $info.Key -ne $script:inKey -and $fg -eq $script:inFg -and -not $win.IsVisible) { Write-Log "input: $($info.Key)"; Show-Input $info }
    $script:inKey = $info.Key; $script:inFg = $fg
  } catch { Write-LogOnce 'input' "input language poll: $_" }
})
$inT.Start()
# battery: charging (green bolt, % and a filling battery, green glow), unplugged (white), low (red, red glow)
function New-BatteryShape([double]$pct, [string]$col, [bool]$fillIn) {
  $w = $islH * 0.82; $h = $islH * 0.42
  $g = New-Object Windows.Controls.StackPanel; $g.Orientation = 'Horizontal'; $g.VerticalAlignment = 'Center'
  $o = New-Object Windows.Controls.Border; $o.Width = $w; $o.Height = $h; $o.CornerRadius = New-Object Windows.CornerRadius ($h * 0.3); $o.BorderThickness = New-Object Windows.Thickness 1.2
  $o.BorderBrush = New-Brush '#80FFFFFF'; $o.Padding = New-Object Windows.Thickness 1.6
  $f = New-Object Windows.Controls.Border; $f.Background = New-Brush $col; $f.CornerRadius = New-Object Windows.CornerRadius ($h * 0.18); $f.HorizontalAlignment = 'Stretch'
  $f.RenderTransformOrigin = New-Object Windows.Point 0, 0.5; $st = New-Object Windows.Media.ScaleTransform ([math]::Max(0.06, $pct / 100)), 1; $f.RenderTransform = $st
  $o.Child = $f
  $nub = New-Object Windows.Controls.Border; $nub.Width = $islH * 0.06; $nub.Height = $h * 0.4; $nub.Background = New-Brush '#80FFFFFF'; $nub.CornerRadius = New-Object Windows.CornerRadius 0, 2, 2, 0; $nub.Margin = New-Object Windows.Thickness 1, 0, 0, 0
  [void]$g.Children.Add($o); [void]$g.Children.Add($nub)
  if ($fillIn) { $st.BeginAnimation([Windows.Media.ScaleTransform]::ScaleXProperty, (New-Keys @(@(0,0.06), @(150,0.06), @(750,([math]::Max(0.06, $pct / 100)),(New-Object Spring))))) }
  $script:btFill = $f; $g
}
# Show-Battery mode pct: battery pill ('charging' green, 'low' red, otherwise white) with glyph and percentage.
function Show-Battery([string]$mode, [int]$pct) { if (-not (On 'battery')) { return };
  $data = @{ Mode = $mode; Percent = $pct }
  $hold = if ($mode -eq 'low') { 3500 } else { 2200 }
  Show-Activity "battery-$mode" ($islWA * 1.4) $islH {
    param($b, $data)
    $m = $data.Mode; $p = $data.Percent
    $col = switch ($m) { 'charging' { '#30D158' } 'low' { '#FF453A' } default { '#FFFFFF' } }
    $glyph = switch ($m) { 'charging' { [string][char]0xE945 } 'low' { [string][char]0xE850 } default { [string][char]0xE83F } }
    $sp = New-Object Windows.Controls.StackPanel; $sp.Orientation = 'Horizontal'
    if ($m -eq 'low') { $lt = New-ActText 'Low Battery' '#FFFFFF'; $lt.Margin = New-Object Windows.Thickness 0, 0, ($islH * 0.25), 0; [void]$sp.Children.Add($lt) }
    $t = New-ActText "$p%" $col; $t.Margin = New-Object Windows.Thickness 0, 0, ($islH * 0.2), 0; [void]$sp.Children.Add($t)
    if ($m -ne 'low') { [void]$sp.Children.Add((New-BatteryShape $p $col ($m -eq 'charging'))) }
    New-ActRow $b $glyph $col $sp
    if ($m -ne 'battery') { Add-GlowEdge $b $col $islH }
  } $hold $data
}
# Wi-Fi / VPN: connected (blue Wi-Fi + network name / green shield) or dropped (grey), with a matching glow
function Show-Net([string]$kind, [bool]$up, [string]$name) { if (-not (On 'network')) { return };
  $data = @{ Kind = $kind; Up = $up; Name = $name }
  Show-Activity "net-$kind-$up" ($islWA * 1.45) $islH {
    param($b, $data)
    $k = $data.Kind; $u = $data.Up; $n = $data.Name
    $col = if (-not $u) { '#8E8E93' } elseif ($k -eq 'vpn') { '#30D158' } else { '#0A84FF' }
    $glyph = if ($k -eq 'vpn') { [string][char]0xEA18 } else { [string][char]0xE701 }
    $sp = New-Object Windows.Controls.StackPanel; $sp.Orientation = 'Horizontal'
    $label = if ($k -eq 'vpn') { 'VPN' } elseif ($u -and $n) { $n } else { 'Wi-Fi' }
    $a = New-ActText $label '#FFFFFF'; $a.MaxWidth = $islWA * 0.75; $a.TextTrimming = 'CharacterEllipsis'; $a.Margin = New-Object Windows.Thickness 0, 0, ($islH * 0.3), 0; [void]$sp.Children.Add($a)
    [void]$sp.Children.Add((New-ActText $(if ($u) { 'Connected' } else { 'Off' }) $col))
    New-ActRow $b $glyph $col $sp
    if ($u) { Add-GlowEdge $b $col $islH }
  } 2500 $data
}
$script:netState = $null; $script:netCand = $null; $script:netQuietUntil = (Get-Date).AddSeconds(12)
try { $null = [Windows.Networking.Connectivity.NetworkInformation, Windows.Networking.Connectivity, ContentType = WindowsRuntime] } catch { Write-Log "Wi-Fi name unavailable: $_" }
# Get-NetState: returns @{ Ssid; Vpn } - the connected Wi-Fi name and the first active VPN adapter
# (Hyper-V adapters ignored). Polled every 2 s to show Wi-Fi / VPN change pills.
function Get-NetState {
  $ssid = ''; try { $pr = [Windows.Networking.Connectivity.NetworkInformation]::GetInternetConnectionProfile(); if ($pr -and $pr.IsWlanConnectionProfile) { $ssid = [string]$pr.WlanConnectionProfileDetails.GetConnectedSsid() } } catch { Write-LogOnce 'ssid' "Wi-Fi name: $_" }
  $vpn = @([Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces() | Where-Object {
    $_.OperationalStatus -eq 'Up' -and ($_.NetworkInterfaceType -eq 'Ppp' -or $_.Description -match 'VPN|WireGuard|TAP-|OpenVPN|Tailscale|ZeroTier|Fortinet|AnyConnect|NordLynx|Wintun|PANGP|WARP') -and $_.Description -notmatch 'Hyper-V' }) | Select-Object -First 1
  @{ Ssid = $ssid; Vpn = $(if ($vpn) { $vpn.Name } else { '' }) }
}
$script:netPollAt = [datetime]::MinValue
# C# handler (winl.cs NetWatch): the event fires off the UI thread, where a scriptblock handler crashes FakeLock
try { [NetWatch]::Start() } catch { Write-Log "network watch: $_" }
$netT = New-Object Windows.Threading.DispatcherTimer; $netT.Interval = [TimeSpan]::FromSeconds(2)
$netT.Add_Tick({
  try {
    if ($win.IsVisible) { $script:netQuietUntil = (Get-Date).AddSeconds(8) }   # reconnects after unlock / wake don't flash
    $now = Get-Date
    if (-not [NetWatch]::Dirty -and ($now - $script:netPollAt).TotalSeconds -lt 10) { return }
    [NetWatch]::Dirty = $false; $script:netPollAt = $now
    $n = Get-NetState; $sig = "$($n.Ssid)|$($n.Vpn)"; $script:vpnOn = [bool]$n.Vpn
    if ($null -eq $script:netState) { $script:netState = $n; $script:netSig = $sig; return }
    if ($sig -eq $script:netSig) { $script:netCand = $null; return }
    # must stay changed for two polls (about 3 s) before it counts: Wi-Fi flaps while roaming
    if ($script:netCand -ne $sig) { $script:netCand = $sig; return }
    $old = $script:netState; $script:netState = $n; $script:netSig = $sig; $script:netCand = $null
    Write-Log "network: wifi '$($old.Ssid)' -> '$($n.Ssid)', vpn '$($old.Vpn)' -> '$($n.Vpn)'"
    if ((Get-Date) -lt $script:netQuietUntil -or $script:fsHidden) { return }
    if ($old.Vpn -ne $n.Vpn) { Show-Net 'vpn' ([bool]$n.Vpn) $n.Vpn }
    elseif ($old.Ssid -ne $n.Ssid) { Show-Net 'wifi' ([bool]$n.Ssid) $n.Ssid }
  } catch { Write-Log "network poll: $_" }
})
$netT.Start()
# Lenovo Fn+Q power mode (its own pop-up is gone under WacOS): the BIOS raises a WMI event on every change,
# readable without admin. Colours match the power-button light: Quiet blue, Balance white, Performance red, Custom purple.
$pmLook = @{
  1   = @{ Name = 'Quiet';       Glyph = [string][char]0xEC48; Color = '#0A84FF' }
  2   = @{ Name = 'Balance';     Glyph = [string][char]0xEC49; Color = '#FFFFFF' }
  3   = @{ Name = 'Performance'; Glyph = [string][char]0xEC4A; Color = '#FF453A' }
  224 = @{ Name = 'Extreme';     Glyph = [string][char]0xEC4A; Color = '#FF453A' }
  255 = @{ Name = 'Custom';      Glyph = [string][char]0xE9F5; Color = '#BF5AF2' }
}
function Show-PowerMode([int]$mode) { if (-not (On 'battery')) { return };
  Show-Activity "pmode-$mode" ($islWA * 1.45) $islH {
    param($b, $mode)
    $l = $pmLook[$mode]; if (-not $l) { $l = @{ Name = "Mode $mode"; Glyph = [string][char]0xEC49; Color = '#FFFFFF' } }
    New-ActRow $b $l.Glyph $l.Color (New-ActText $l.Name $l.Color)
    $script:activity.Icon.FontSize = $islH * 0.56   # gauge glyphs carry more empty space than the other icons
    # the needle swings across to the new mode, then settles
    $i = $script:activity.Icon; $tg = New-Object Windows.Media.TransformGroup; [void]$tg.Children.Add($i.RenderTransform); $rt = New-Object Windows.Media.RotateTransform; [void]$tg.Children.Add($rt)
    $i.RenderTransform = $tg; $i.RenderTransformOrigin = New-Object Windows.Point 0.5, 0.62
    $rt.BeginAnimation([Windows.Media.RotateTransform]::AngleProperty, (New-Keys @(@(0,-30), @(140,-30), @(520,0,(New-Object Spring)))))
    Add-GlowEdge $b $l.Color $islH
  } 2000 $mode
}
try { Register-CimIndicationEvent -Namespace root\WMI -ClassName LENOVO_GAMEZONE_SMART_FAN_MODE_EVENT -SourceIdentifier FakeLockPowerMode -ErrorAction Stop; $script:pmOk = $true }
catch { $script:pmOk = $false; Write-Log "power mode events unavailable: $_" }
$pmT = New-Object Windows.Threading.DispatcherTimer; $pmT.Interval = [TimeSpan]::FromMilliseconds(250)
$pmT.Add_Tick({
  foreach ($ev in @(Get-Event -SourceIdentifier FakeLockPowerMode -ErrorAction SilentlyContinue)) {
    Remove-Event -EventIdentifier $ev.EventIdentifier -ErrorAction SilentlyContinue
    try {
      $m = if ($null -ne $ev.MessageData) { [int]$ev.MessageData } else { [int]$ev.SourceEventArgs.NewEvent.CimInstanceProperties['mode'].Value }   # MessageData = self-test
      Write-Log "power mode: $m"
      if (-not $script:fsHidden) { Show-PowerMode $m }
    } catch { Write-Log "power mode event: $_" }
  }
  foreach ($ev in @(Get-Event -SourceIdentifier FakeLockFnKey -ErrorAction SilentlyContinue)) {
    Remove-Event -EventIdentifier $ev.EventIdentifier -ErrorAction SilentlyContinue
    try {
      $k = if ($null -ne $ev.MessageData) { [int]$ev.MessageData } else { [int]$ev.SourceEventArgs.NewEvent.CimInstanceProperties['PressTypeDataVal'].Value }   # MessageData = self-test
      Write-Log "fn key: $k"
      if ($k -eq 16) { Switch-Refresh }
      elseif ($k -in 12, 13 -and -not $script:fsHidden) { Show-CamSwitch ($k -eq 12) }   # Fn camera key: 12 = on, 13 = off (checked on the laptop)
      elseif ($k -in 2, 3 -and -not $script:fsHidden) { Show-FnLock ($k -eq 3) }   # Fn+Esc: 3 = top row types F1-F12, 2 = shortcuts (checked on the keyboard)
      elseif ($k -ge 32 -and $k -le 37 -and -not $script:fsHidden) { Show-KbLight ($k - 31) }
    } catch { Write-Log "fn key event: $_" }
  }
  foreach ($ev in @(Get-Event -SourceIdentifier FakeLockFnLock -ErrorAction SilentlyContinue)) {
    Remove-Event -EventIdentifier $ev.EventIdentifier -ErrorAction SilentlyContinue
    try {
      $k = if ($null -ne $ev.MessageData) { [int]$ev.MessageData } else { [int]$ev.SourceEventArgs.NewEvent.CimInstanceProperties['KeyLockState'].Value }
      # this Lenovo event is the touchpad key (Fn+Esc arrives as LENOVO_UTILITY_EVENT 2/3): 0 = on, 2 = off (touchpad enabled after a 0)
      Write-Log "touchpad key: $k"; if (-not $script:fsHidden) { Show-Touchpad ($k -eq 0) }
    } catch { Write-Log "fn lock event: $_" }
  }
})
# Touchpad key: same HUD size as the other key pills
function Show-Touchpad([bool]$on) { if (-not (On 'keyboard')) { return }
  $script:tpOn = $on
  Show-Activity $(if ($on) { 'tpad-on' } else { 'tpad-off' }) ($islWA * 1.45) $islH {
    param($b); $c = if ($script:tpOn) { '#FFFFFF' } else { '#8E8E93' }
    New-ActRow $b ([string][char]0xEFA5) $c (New-ActText $(if ($script:tpOn) { 'Touchpad on' } else { 'Touchpad off' }) $c) } 1700
}
# Fn Lock (Fn+Esc): on = the top row types F1-F12, off = it runs the printed shortcuts (volume, brightness...)
function Show-FnLock([bool]$on) { if (-not (On 'keyboard')) { return }
  $script:fnLk = $on
  Show-Activity $(if ($on) { 'fnl-on' } else { 'fnl-off' }) ($islWA * 1.45) $islH {
    param($b); $on = $script:fnLk; $c = if ($on) { '#64D2FF' } else { '#FFFFFF' }
    $sp = New-Object Windows.Controls.StackPanel; $sp.Orientation = 'Horizontal'; $sp.VerticalAlignment = 'Center'
    $t = New-ActText $(if ($on) { 'F1 – F12' } else { 'Shortcuts' }) $c; $t.Margin = New-Object Windows.Thickness 0, 0, ($islH * 0.25), 0; [void]$sp.Children.Add($t)
    # a tiny key cap: "Fn" with a lock that closes or opens
    $cap = New-Object Windows.Controls.Border; $cap.BorderBrush = New-Brush $c; $cap.BorderThickness = 1.4; $cap.CornerRadius = New-Object Windows.CornerRadius ($islH * 0.1)
    $cap.Padding = New-Object Windows.Thickness ($islH * 0.08), 0, ($islH * 0.08), 0; $cap.VerticalAlignment = 'Center'
    $ct = New-Object Windows.Controls.TextBlock; $ct.Text = 'Fn'; $ct.FontFamily = $actTextFont; $ct.FontWeight = 'Bold'; $ct.FontSize = $islH * 0.24; $ct.Foreground = New-Brush $c; $cap.Child = $ct
    if ($on) { $cap.Background = New-Brush '#3364D2FF' }
    [void]$sp.Children.Add($cap)
    New-ActRow $b $(if ($on) { [string][char]0xE72E } else { [string][char]0xE785 }) $c $sp   # lock / unlock
  } 1700
}
# Lenovo Fn+R / Fn+Space arrive as LENOVO_UTILITY_EVENT: 16 = Fn+R, 32..37 = keyboard light preset 1..6 (the light itself is set by the keyboard)
try { Register-CimIndicationEvent -Namespace root\WMI -ClassName LENOVO_GAMEZONE_KEYLOCK_STATUS_EVENT -SourceIdentifier FakeLockFnLock -ErrorAction Stop } catch { Write-Log "fn lock events unavailable: $_" }
try { Register-CimIndicationEvent -Namespace root\WMI -ClassName LENOVO_UTILITY_EVENT -SourceIdentifier FakeLockFnKey -ErrorAction Stop; $script:fnOk = $true }
catch { $script:fnOk = $false; Write-Log "fn key events unavailable: $_" }
# Fn+R: Lenovo's own handler is gone, so step the main display to its next refresh rate (wraps to the lowest) and show it
function Switch-Refresh {
  $rates = @([Disp]::Rates() | ? { $_ -ge 60 }); $cur = [Disp]::Current   # 30/48 Hz modes are of no use
  if ($rates.Count -lt 2) { Write-Log "refresh: only $cur Hz available"; $next = $cur }
  else { $next = @($rates | ? { $_ -gt $cur })[0]; if (-not $next) { $next = $rates[0] }
    $r = [Disp]::Set($next); Write-Log "refresh: $cur -> $next Hz (rates $($rates -join ','), result $r)"; if ($r -ne 0) { $next = $cur } }
  if (-not (On 'battery') -or $script:fsHidden) { return }
  $script:rrFrom = $cur; $script:rrHz = $next
  # the mode switch stalls WPF for ~2 s, which would eat the pill's hold: show it once the screen has settled
  $t = New-Object Windows.Threading.DispatcherTimer; $t.Interval = [TimeSpan]::FromMilliseconds(400)
  $t.Add_Tick({ $this.Stop()
    Show-RefreshPill $script:rrFrom $script:rrHz }); $t.Start()
}
# 60 Hz: calm white, one slow sweep. Up to 144 Hz: cyan then green, faster sweeps, a wider glow, the icon kicks harder
function Show-RefreshPill([int]$from, [int]$hz) {
  $script:rrT = [math]::Max(0.0, [math]::Min(1.0, ($hz - 60) / 84.0)); $script:rrHz = $hz; $script:rrFrom = $from
  $script:rrCol = if ($script:rrT -lt 0.1) { '#FFFFFF' } elseif ($script:rrT -lt 0.55) { '#64D2FF' } else { '#30D158' }
  Show-Activity "rr-$hz" ($islWA * 1.45) $islH {
    param($b); $t = $script:rrT
    $txt = New-ActText "$($script:rrFrom) Hz" '#FFFFFF'; New-ActRow $b ([string][char]0xE7F4) $script:rrCol $txt
    if ($t -gt 0.1) { $gl = New-Object Windows.Media.Effects.DropShadowEffect; $gl.Color = [Windows.Media.ColorConverter]::ConvertFromString($script:rrCol); $gl.ShadowDepth = 0; $gl.BlurRadius = 4 + 8 * $t; $gl.Opacity = 0.4 + 0.4 * $t; $script:activity.Icon.Effect = $gl }
    # icon kick: bigger and snappier with the rate
    $sc = $script:activity.Icon.RenderTransform; $sp = New-Object Spring
    foreach ($pp in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) { $sc.BeginAnimation($pp, (New-Keys @(@(0,0.4), @(100,0.4), @((100 + 140 - 60 * $t),(1 + 0.18 * $t)), @(600,1,$sp)))) }
    # the number rolls from the old rate to the new one
    $script:rrTxt = $txt; $script:rrK = 0
    $script:rrRoll = New-Object Windows.Threading.DispatcherTimer; $script:rrRoll.Interval = [TimeSpan]::FromMilliseconds(30)
    $script:rrRoll.Add_Tick({ $script:rrK++; $f = [math]::Min(1, $script:rrK / 12.0); $e = 1 - [math]::Pow(1 - $f, 3)
      $script:rrTxt.Text = '{0} Hz' -f [int][math]::Round($script:rrFrom + ($script:rrHz - $script:rrFrom) * $e); if ($f -ge 1) { $this.Stop() } }); $script:rrRoll.Start()
    Add-GlowEdge $b $script:rrCol $islH -Ms ([int](1300 - 650 * $t)) -Blur (6 + 10 * $t) -Passes $(if ($t -ge 0.75) { 2 } else { 1 })
  } 2000
}
# Fn+Space: keyboard light profile (read from the keyboard itself), its colour round the edge, six dots for the six profiles.
# Colours are the user's own setup (1 Aurora = rainbow, 2 purple, 3 off); 4-6 are guesses until they are known.
$kbLook = @{ 1 = @{ Name = 'Aurora'; Col = 'rainbow' }; 2 = @{ Name = 'Purple'; Col = '#BF5AF2' }; 3 = @{ Name = 'Off'; Col = '' }
             4 = @{ Name = 'Blue'; Col = '#0A84FF' }; 5 = @{ Name = 'Cyan'; Col = '#64D2FF' }; 6 = @{ Name = 'Orange'; Col = '#FF9F0A' } }
function Find-Kb { if ([Kb]::Path) { return $true }
  $id = Get-PnpDevice -PresentOnly -ErrorAction SilentlyContinue | ? { $_.InstanceId -match '^HID\\VID_048D&PID_C[0-9A-F]{3}&MI_00&COL02' } | Select-Object -First 1 -ExpandProperty InstanceId
  if ($id) { [Kb]::Path = '\\?\' + ($id -replace '\\', '#') + '#{4d1e55b2-f16f-11cf-88cb-001111000030}' }
  Write-Log "keyboard light device: $(if ($id) { $id } else { 'none' })"; [bool]$id }
function Get-KbCol([int]$i) { $l = $kbLook[$i]; if (-not $l -or -not $l.Col) { '#8E8E93' } elseif ($l.Col -eq 'rainbow') { '#FFFFFF' } else { $l.Col } }
function Show-KbLight([int]$n) { if (-not (On 'keyboard')) { return }
  $p = -1; if (Find-Kb) { $p = [Kb]::Profile }; if ($p -ge 1 -and $p -le 6) { $n = $p }
  $script:kbN = $n; $script:kbB = $(if ([Kb]::Path) { [Kb]::Brightness } else { -1 })
  Write-Log "keyboard light: profile $n, brightness $($script:kbB)"
  Show-Activity "kbl-$n" ($islWA * 1.45) $islH {
    param($b); $l = $kbLook[$script:kbN]
    $sp = New-Object Windows.Controls.StackPanel; $sp.Orientation = 'Horizontal'; $sp.VerticalAlignment = 'Center'
    $t = New-ActText $(if ($l) { $l.Name } else { "Light $($script:kbN)" }) '#FFFFFF'; $t.Margin = '0,0,8,0'; [void]$sp.Children.Add($t)
    for ($i = 1; $i -le 6; $i++) {
      $d = New-Object Windows.Shapes.Ellipse; $d.Width = $d.Height = $islH * 0.16; $d.Margin = '2,0,2,0'; $d.VerticalAlignment = 'Center'
      $d.Fill = New-Brush $(if ($i -eq $script:kbN) { Get-KbCol $i } else { '#40FFFFFF' }); [void]$sp.Children.Add($d)
    }
    New-ActRow $b ([string][char]0xE765) (Get-KbCol $script:kbN) $sp
    if ($l -and $l.Col) { Add-GlowEdge $b $l.Col $islH -Blur 8 }
  } 2200
}
# expanded (click the pill, or rest on it): profile row and a brightness slider 0-9 written straight to the keyboard; stays while the pointer is on it
function Show-KbPanel { if (-not [Kb]::Path) { return }
  $script:kbB = [Kb]::Brightness; if ($script:kbB -lt 0) { return }
  Show-Activity 'kbl-x' ($islWA * 1.75) ($islH * 2.3) {
    param($b); $l = $kbLook[$script:kbN]; $col = Get-KbCol $script:kbN
    $g = New-Object Windows.Controls.Grid; $g.Margin = New-Object Windows.Thickness ($islH * 0.5), ($islH * 0.25), ($islH * 0.5), ($islH * 0.3)
    foreach ($rh in 1, 1) { $rd = New-Object Windows.Controls.RowDefinition; $rd.Height = New-Object Windows.GridLength $rh, 'Star'; $g.RowDefinitions.Add($rd) }
    $top = New-Object Windows.Controls.Grid
    $ic = New-Object Windows.Controls.TextBlock; $ic.FontFamily = $actIconFont; $ic.Text = [string][char]0xE765; $ic.FontSize = $islH * 0.44; $ic.VerticalAlignment = 'Center'; $ic.Foreground = New-Brush $col; [void]$top.Children.Add($ic)
    $nm = New-ActText $(if ($l) { "$($l.Name)  ·  Profile $($script:kbN)" } else { "Profile $($script:kbN)" }) '#FFFFFF'; $nm.Margin = New-Object Windows.Thickness ($islH * 0.7), 0, 0, 0; $nm.VerticalAlignment = 'Center'; [void]$top.Children.Add($nm)
    $script:kbVal = New-ActText "$($script:kbB)" '#99FFFFFF'; $script:kbVal.HorizontalAlignment = 'Right'; $script:kbVal.VerticalAlignment = 'Center'; [void]$top.Children.Add($script:kbVal)
    [void]$g.Children.Add($top)
    $row = New-Object Windows.Controls.Grid; $row.Background = [Windows.Media.Brushes]::Transparent; [Windows.Controls.Grid]::SetRow($row, 1); $row.Cursor = 'Hand'
    $sun = New-Object Windows.Controls.TextBlock; $sun.FontFamily = $actIconFont; $sun.Text = [string][char]0xE706; $sun.FontSize = $islH * 0.36; $sun.Foreground = New-Brush '#FFFFFF'; $sun.VerticalAlignment = 'Center'; [void]$row.Children.Add($sun)
    $tr = New-Object Windows.Controls.Grid; $tr.Height = $islH * 0.22; $tr.Margin = New-Object Windows.Thickness ($islH * 0.7), 0, 0, 0; $tr.VerticalAlignment = 'Center'
    $bg = New-Object Windows.Controls.Border; $bg.Background = New-Brush '#3DFFFFFF'; $bg.CornerRadius = New-Object Windows.CornerRadius ($islH * 0.11)
    $fl = New-Object Windows.Controls.Border; $fl.Background = New-Brush $col; $fl.CornerRadius = $bg.CornerRadius
    $fl.RenderTransformOrigin = New-Object Windows.Point 0, 0.5; $fl.RenderTransform = New-Object Windows.Media.ScaleTransform ($script:kbB / 9.0), 1
    [void]$tr.Children.Add($bg); [void]$tr.Children.Add($fl); [void]$row.Children.Add($tr); [void]$g.Children.Add($row)
    $script:kbTrack = $tr; $script:kbFill = $fl
    $script:kbSet = { param($e) $x = $e.GetPosition($script:kbTrack).X; $v = [int][math]::Round([math]::Max(0.0, [math]::Min(1.0, $x / [math]::Max(1.0, $script:kbTrack.ActualWidth))) * 9)
      if ($v -ne $script:kbB) { $script:kbB = $v; [Kb]::SetBrightness($v); $script:kbVal.Text = "$v"
        $script:kbFill.RenderTransform.BeginAnimation([Windows.Media.ScaleTransform]::ScaleXProperty, (New-Anim $script:kbFill.RenderTransform.ScaleX ($v / 9.0) 120)) } }
    $row.Add_MouseLeftButtonDown({ $this.CaptureMouse(); & $script:kbSet $_; $_.Handled = $true })
    $row.Add_MouseMove({ if ($this.IsMouseCaptured) { & $script:kbSet $_ } })
    $row.Add_MouseLeftButtonUp({ $this.ReleaseMouseCapture(); $_.Handled = $true })
    [void]$b.Children.Add($g)
    if ($l -and $l.Col) { Add-GlowEdge $b $l.Col ($islH * 2.3) -Blur 8 }
  } 0
}
if ($script:pmOk -or $script:fnOk) { $pmT.Start() }
# privacy dot: green while an app uses the camera, orange while only the microphone is in use (Windows records it)
$privDot = & $af PrivDot; $recPriv = & $rf RecPriv; $pvD = $islH * 0.26   # MacBook Pro: the dot is ~1/4 of the pill's height
foreach ($d in $privDot, $recPriv) { $d.Width = $pvD; $d.Height = $pvD }
# VPN mark: a small green shield on the notch's left while a VPN is up (mirrors the privacy dot on the right)
$vpnMark = New-Object Windows.Controls.TextBlock; $vpnMark.FontFamily = $actIconFont; $vpnMark.Text = [string][char]0xEA18; $vpnMark.FontSize = $islH * 0.3
$vpnMark.Foreground = New-Brush '#30D158'; $vpnMark.HorizontalAlignment = 'Left'; $vpnMark.VerticalAlignment = 'Center'; $vpnMark.IsHitTestVisible = $false
$vpnMark.Margin = New-Object Windows.Thickness ($islH * 0.3), 0, 0, 0; $vpnMark.Visibility = 'Collapsed'; [void]$privDot.Parent.Children.Add($vpnMark)
function Update-VpnMark { $on = $script:vpnOn -and -not $win.IsVisible -and -not $script:activity.Open -and (On 'network')
  $v = if ($on) { 'Visible' } else { 'Collapsed' }; if ($vpnMark.Visibility -ne $v) { $vpnMark.Visibility = $v; Write-Log "vpn mark: $v" } }
$privDot.Margin = New-Object Windows.Thickness 0, (($islH - $pvD) / 2), ($islH * 0.5 - $pvD / 2), 0   # centred in the round end, like the MacBook Pro   # inset like macOS, clear of the rounded corner; $recPriv.Margin = New-Object Windows.Thickness 0, 0, ($islH * 0.12), 0
# Get-CapInUse 'webcam'|'microphone': apps using the camera / mic right now, read from Windows' privacy
# consent store (start time set, no stop time). Drives the privacy dot in the notch.
function Get-CapInUse([string]$cap) {
  $base = 'Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\' + $cap
  $hits = @()
  foreach ($sub in @($base), @("$base\NonPackaged")) {
    $k = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($sub); if (-not $k) { continue }
    foreach ($n in $k.GetSubKeyNames()) {
      if ($n -eq 'NonPackaged' -or $n -match 'powershell\.exe$') { continue }   # powershell = our own Face ID
      $c = $k.OpenSubKey($n); if (-not $c) { continue }
      $st = $c.GetValue('LastUsedTimeStart'); $sp = $c.GetValue('LastUsedTimeStop'); $c.Close()
      if ($st -and [long]$st -ne 0 -and ($null -eq $sp -or [long]$sp -eq 0)) {
        # a crashed desktop app never writes its stop time: only count it while its process is still there
        if ($sub -like '*NonPackaged') { $exe = [IO.Path]::GetFileNameWithoutExtension(($n -split '#')[-1]); if (-not (Get-Process -Name $exe -ErrorAction SilentlyContinue)) { continue } }
        $hits += $n
      }
    }
    $k.Close()
  }
  $hits
}
function Update-PrivDot {
  $col = if ($win.IsVisible) { $null } elseif ($script:privCam) { '#30D158' } elseif ($script:privMic) { '#FF9F0A' } else { $null }
  if ($col -eq $script:privCol) { return }
  $script:privCol = $col; $sp = New-Object Spring
  # recording pill: the timer steps left so the dot doesn't touch it
  foreach ($n in 'RecTime', 'RecSaved') { (& $rf $n).Margin = $(if ($col) { New-Object Windows.Thickness 0, 0, ($pvD + $islH * 0.15), 0 } else { New-Object Windows.Thickness 0 }) }
  foreach ($d in $privDot, $recPriv) {
    if ($col) {
      $d.Fill = New-Brush $col; $d.Visibility = 'Visible'
      $d.RenderTransform = $null   # macOS: the dot fades in, no pop
      $d.BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Object Windows.Media.Animation.DoubleAnimation 0, 1, ([TimeSpan]::FromMilliseconds(300))))
    } else { $d.Visibility = 'Collapsed' }
  }
  Update-MicBall   # pill open: the dot rides outside as its own ball instead
  Write-Log "privacy dot: $(if ($col) { $col } else { 'off' })"
}
$privT = New-Object Windows.Threading.DispatcherTimer; $privT.Interval = [TimeSpan]::FromSeconds(1)
$privT.Add_Tick({ try { $script:privCam = @(Get-CapInUse 'webcam').Count -gt 0; $script:privMic = @(Get-CapInUse 'microphone').Count -gt 0; Update-PrivDot; Update-VpnMark } catch { Write-Log "privacy poll: $_" } })
$privT.Start()
# Buds: your earbuds photo on the left (turns gently, like the reference), a battery ring on the right with the % on top
$budsImg = $null
try { $p = Join-Path $PSScriptRoot 'buds.png'; if (Test-Path $p) { $budsImg = Load-Bitmap $p } } catch { Write-Log "buds.png not loaded: $_" }
function Show-Buds([bool]$on, $bat) { if (-not (On 'devices')) { return };
  $script:bdOn = $on; $script:bdBat = $bat; $script:bdAt = $(if ($on) { Get-Date } else { $null })
  $data = @{ Connected = $on; Battery = $bat }
  Show-Activity $(if ($on) { 'buds-on' } else { 'buds-off' }) ($islWA * 1.27) $islH {
    param($b, $data)
    $on = $data.Connected; $bat = $data.Battery; $col = if ($on) { '#34C759' } else { '#8E8E93' }
    $g = New-Object Windows.Controls.Grid; $g.Margin = New-Object Windows.Thickness ($islH * 0.42), 0, ($islH * 0.42), 0
    $sp = New-Object Spring; $soft = New-Object Windows.Media.Animation.SineEase; $soft.EasingMode = 'EaseInOut'
    $fr = @()   # 3D frames dropped: the still photo reads better at this size
    if ($fr.Count) {
      # play the 3D case animation: forward on connect, backward (buds go back in, lid closes) on disconnect
      $i = New-Object Windows.Controls.Image; $i.Height = $islH * 0.9
      [Windows.Media.RenderOptions]::SetBitmapScalingMode($i, 'HighQuality')
      $seq = if ($on) { $fr } else { [array]::Reverse(($r = $fr.Clone())); $r }
      $i.Source = $seq[0]
      $oa = New-Object Windows.Media.Animation.ObjectAnimationUsingKeyFrames
      for ($k = 0; $k -lt $seq.Count; $k++) {
        [void]$oa.KeyFrames.Add((New-Object Windows.Media.Animation.DiscreteObjectKeyFrame $seq[$k], ([Windows.Media.Animation.KeyTime]::FromTimeSpan([TimeSpan]::FromMilliseconds(200 + $k * 1000 / 24))))) }
      $i.BeginAnimation([Windows.Controls.Image]::SourceProperty, $oa)
    } elseif ($budsImg) {
      $i = New-Object Windows.Controls.Image; $i.Source = $budsImg; $i.Height = $islH * 0.78
      [Windows.Media.RenderOptions]::SetBitmapScalingMode($i, 'HighQuality')
    } else { $i = New-Object Windows.Controls.TextBlock; $i.FontFamily = $actIconFont; $i.Text = [string][char]0xE7F6; $i.FontSize = $islH * 0.44; $i.Foreground = [Windows.Media.Brushes]::White }
    $i.HorizontalAlignment = 'Left'; $i.VerticalAlignment = 'Center'; if (-not $on) { $i.Opacity = 0.45 }
    $i.RenderTransformOrigin = New-Object Windows.Point 0.5, 0.5
    $tg = New-Object Windows.Media.TransformGroup; $sc = New-Object Windows.Media.ScaleTransform; $tg.Children.Add($sc); $i.RenderTransform = $tg
    # pops in, then turns once as if spinning in 3D (squeeze across and back)
    $sc.BeginAnimation([Windows.Media.ScaleTransform]::ScaleYProperty, (New-Keys @(@(0,0.4), @(120,0.4), @(560,1,$sp))))
    $sc.BeginAnimation([Windows.Media.ScaleTransform]::ScaleXProperty, (New-Keys @(@(0,0.4), @(120,0.4), @(560,1,$sp))))
    [void]$g.Children.Add($i)
    if ($null -ne $bat -or -not $on) {
      $st = New-Object Windows.Controls.StackPanel; $st.HorizontalAlignment = 'Right'; $st.VerticalAlignment = 'Center'
      $n = New-ActText $(if ($null -ne $bat) { "$bat" } else { '' }) $col; $n.FontSize = $islH * 0.25; $n.HorizontalAlignment = 'Center'; $n.Margin = New-Object Windows.Thickness 0, 0, 0, ($islH * 0.02)
      $d = $islH * 0.44; $t = $islH * 0.075; $units = [math]::PI * ($d - $t) / $t
      $rg = New-Object Windows.Controls.Grid; $rg.Width = $d; $rg.Height = $d
      $tr = New-Object Windows.Shapes.Ellipse; $tr.Stroke = New-Brush $(if ($on) { '#3334C759' } else { '#338E8E93' }); $tr.StrokeThickness = $t
      $ar = New-Object Windows.Shapes.Ellipse; $ar.Stroke = New-Brush $col; $ar.StrokeThickness = $t; $ar.StrokeDashCap = 'Round'
      $ar.StrokeDashArray = New-Object Windows.Media.DoubleCollection (,[double[]]@($units, $units))
      $ar.RenderTransformOrigin = New-Object Windows.Point 0.5, 0.5; $ar.RenderTransform = New-Object Windows.Media.RotateTransform -90
      $lv = if ($null -ne $bat) { [double]$bat / 100 } else { 0 }
      $ar.StrokeDashOffset = $units
      $ar.BeginAnimation([Windows.Shapes.Shape]::StrokeDashOffsetProperty, (New-Keys @(@(0,$units), @(220,$units), @(900,($units * (1 - $lv)),$sp))))
      [void]$rg.Children.Add($tr); [void]$rg.Children.Add($ar)
      [void]$st.Children.Add($n); [void]$st.Children.Add($rg); [void]$g.Children.Add($st)
      if (-not $on) { $x = New-ActText 'Disconnected' '#8E8E93'; $x.HorizontalAlignment = 'Right'; $x.VerticalAlignment = 'Center'; $st.Visibility = 'Collapsed'; [void]$g.Children.Add($x) }
    }
    [void]$b.Children.Add($g)
  } 3000 $data
}
# Get-BtBattery name: battery % of a Bluetooth audio device, or $null if Windows doesn't report one.
function Get-BtBattery([string]$name) {
  # Windows keeps a battery level on the LE side of the earbuds; lowest of left/right
  try {
    $v = @(Get-PnpDevice -FriendlyName $name -ErrorAction SilentlyContinue | ForEach-Object {
      (Get-PnpDeviceProperty -InstanceId $_.InstanceId -KeyName '{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2' -ErrorAction SilentlyContinue).Data } | Where-Object { $_ -gt 0 })
    if ($v.Count) { return ($v | Measure-Object -Minimum).Minimum }
  } catch { Write-Log "earbud battery for ${name}: $_" }
  $null
}
try {
  $null = [Windows.Devices.Enumeration.DeviceInformation, Windows.Devices.Enumeration, ContentType = WindowsRuntime]
  $null = [Windows.Devices.Bluetooth.BluetoothDevice, Windows.Devices.Bluetooth, ContentType = WindowsRuntime]
  $null = [Windows.Devices.Enumeration.DeviceInformationCollection, Windows.Devices.Enumeration, ContentType = WindowsRuntime]
  $script:btSel = [Windows.Devices.Bluetooth.BluetoothDevice]::GetDeviceSelectorFromConnectionStatus([Windows.Devices.Bluetooth.BluetoothConnectionStatus]::Connected)
} catch { Write-Log "bluetooth unavailable: $_" }
$btPoll = New-Object Windows.Threading.DispatcherTimer; $btPoll.Interval = [TimeSpan]::FromMilliseconds(1500)
$btPoll.Add_Tick({
  try {
    if (-not $script:btSel) { return }
    if (-not $script:btTask) { $script:btTask = Start-WinRT ([Windows.Devices.Enumeration.DeviceInformation]::FindAllAsync($script:btSel)) ([Windows.Devices.Enumeration.DeviceInformationCollection]); return }
    if (-not $script:btTask.IsCompleted) { return }
    $names = @($script:btTask.Result | ForEach-Object { $_.Name } | Sort-Object -Unique); $script:btTask = $null
    if ($null -eq $script:btPrev) { $script:btPrev = $names; return }
    foreach ($nm in $names) {
      if ($script:btPrev -notcontains $nm) {
        $short = $nm -replace "^.*?'s\s+", ''
        Write-Log "bluetooth connected: $nm"
        if ($nm -match 'Bud|Pod|Head|Ear|WH-|WF-') { $script:bdName = $short; Show-Buds $true (Get-BtBattery $nm) }      }
    }
    foreach ($nm in $script:btPrev) {
      if ($names -notcontains $nm) {
        $short = $nm -replace "^.*?'s\s+", ''
        Write-Log "bluetooth disconnected: $nm"
        if ($nm -match 'Bud|Pod|Head|Ear|WH-|WF-') { Show-Buds $false $null }      }
    }
    $script:btPrev = $names
  } catch { Write-Log "bluetooth poll: $_"; $script:btTask = $null }
})
$btPoll.Start()
# ----- notification ball: a new notification buds a small ball off the notch showing only the app icon -----
(& $af NBall).Width = $ballD; (& $af NBall).Height = $ballD; (& $af NBall).Margin = New-Object Windows.Thickness 0, $ballTop, 0, 0
$nIconD = $ballD * 0.78; (& $af NIcon).Width = $nIconD; (& $af NIcon).Height = $nIconD; (& $af NIcon).Stretch = 'UniformToFill'
(& $af NIcon).Clip = New-Object Windows.Media.EllipseGeometry (New-Object Windows.Point ($nIconD / 2), ($nIconD / 2)), ($nIconD / 2), ($nIconD / 2)   # circle, even margin to the ball
(& $af NIcon).RenderTransformOrigin = New-Object Windows.Point 0.5, 0.5
$nGoo = & $af NGoo; $script:nOn = $false; $script:nGooOn = $false
# notch edge the ball hangs off: the recording notch if recording, else our notch (the pill drawn as the notch)
function Get-NEdge {
  if ($script:rec -and $recWin.IsVisible) { return [math]::Max($recW, $recPill.ActualWidth) / 2 }   # the pill's real width (it may still be springing)
  if ($script:activity.Open -and $script:activity.W) { return $script:activity.W / 2 + (& $af ActPillMove).X }   # the pill's target width (it may still be growing)
  $actPill.ActualWidth / 2 + (& $af ActPillMove).X
}
# Get-GooNeck edgeX ballX ballY r: the liquid neck between a pill's right edge and a ball to its right, thinning as
# they part and gone ($null) once it snaps (gap past ~one ball gap) or the ball is still inside the pill
function Get-GooNeck([double]$xe, [double]$cx, [double]$cy, [double]$r) {
  $gap = $cx - $r - $xe; $maxG = $ballGap * 0.98; $k = 1 - [math]::Max([double]0, $gap) / $maxG
  $waist = $r * 1.0 * [math]::Pow([math]::Max([double]0, $k), 0.55)
  if ($gap -gt $maxG -or $waist -lt $r * 0.14 -or $cx -lt $xe) { return $null }
  $a = [math]::Min($islH * 0.48, $r * 1.05); $ax = $xe - $r * 0.7; $mx = ($xe + $cx - $r) / 2
  $g = New-Object Windows.Media.StreamGeometry; $c = $g.Open()
  $c.BeginFigure((New-Object Windows.Point $ax, ($cy - $a)), $true, $true)
  $c.QuadraticBezierTo((New-Object Windows.Point $mx, ($cy - $waist)), (New-Object Windows.Point $cx, ($cy - $r * 0.85)), $true, $true)
  $c.LineTo((New-Object Windows.Point $cx, ($cy + $r * 0.85)), $true, $true)
  $c.QuadraticBezierTo((New-Object Windows.Point $mx, ($cy + $waist)), (New-Object Windows.Point $ax, ($cy + $a)), $true, $true)
  $c.Close(); $g.Freeze(); $g
}
function Update-NGoo {
  if (-not $script:nOn -or (& $af NBall).Opacity -lt 0.5) { if ($script:nGooOn) { $nGoo.Data = $null; $script:nGooOn = $false }; return }
  $c0 = $actWin.ActualWidth / 2
  $g = Get-GooNeck ($c0 + (Get-NEdge)) ($c0 + (& $af NBallMove).X) ($ballTop + $ballD / 2) ($ballD / 2 * (& $af NBallScale).ScaleX)
  if (-not $g) { if ($script:nGooOn) { $nGoo.Data = $null; $script:nGooOn = $false }; return }
  $nGoo.Data = $g; $script:nGooOn = $true
}
# the other right-hand balls (recording, third activity, mic) get the same neck while they bud out or sink back.
# The third ball hangs off the recording ball when that one is out.
$actPillMove = & $af ActPillMove
$script:sideGoo = @(
  @{ B = & $af ActBall; M = & $af ActBallMove; S = & $af ActBallScale; P = & $af RGoo; On = $false },
  @{ B = & $af ActBallL2; M = & $af ActBallL2Move; S = & $af ActBallL2Scale; P = & $af L2Goo; On = $false; AfterRec = $true },
  @{ B = & $af MicBall; M = & $af MicBallMove; S = & $af MicBallScale; P = & $af MGoo; On = $false })
function Update-SideGoo {
  $c0 = $actWin.ActualWidth / 2; $cy = $ballTop + $ballD / 2; $rb = & $af ActBall
  foreach ($q in $script:sideGoo) {
    $g = $null
    if ($q.B.Visibility -eq 'Visible' -and $q.B.Opacity -ge 0.3 -and $q.M.X -gt 0) {
      $xe = $c0 + $actPill.ActualWidth / 2 + (& $af ActPillMove).X
      if ($q.AfterRec -and $rb.Visibility -eq 'Visible') { $xe = $c0 + (& $af ActBallMove).X + $ballD / 2 * (& $af ActBallScale).ScaleX }
      $g = Get-GooNeck $xe ($c0 + $q.M.X) $cy ($ballD / 2 * $q.S.ScaleX)
    }
    if ($g) { $q.P.Data = $g; $q.On = $true } elseif ($q.On) { $q.P.Data = $null; $q.On = $false }
  }
}
# only while a ball or the pill moves: a resting ball costs nothing per frame
function Get-SideGooKey {
  $any = $false; foreach ($q in $script:sideGoo) { if ($q.On -or $q.B.Visibility -eq 'Visible') { $any = $true; break } }
  if (-not $any) { return '' }
  $k = "$($actPill.ActualWidth)|$($actPillMove.X)"
  foreach ($q in $script:sideGoo) { if ($q.B.Visibility -eq 'Visible') { $k += "|$($q.M.X)|$($q.S.ScaleX)|$($q.B.Opacity)" } }
  $k
}
Add-Frame { $script:sideGooK = Get-SideGooKey; Update-SideGoo } { (Get-SideGooKey) -ne $script:sideGooK }
# Update-MicBall: while the pill is open and the mic / camera is in use, the privacy dot leaves the pill as its own
# ball on the far right (springs out through the neck); when the pill closes it sinks back in and sits in the pill again
$micB = & $af MicBall; $micB.Width = $ballD; $micB.Height = $ballD; $micB.Margin = New-Object Windows.Thickness 0, $ballTop, 0, 0
(& $af MicBallDot).Width = $pvD; (& $af MicBallDot).Height = $pvD
function Update-MicBall([switch]$Closing) {
  $want = $script:privCol -and $script:activity.Open -and -not $Closing -and -not $win.IsVisible
  $mv = & $af MicBallMove; $sc = & $af MicBallScale; $XP = [Windows.Media.TranslateTransform]::XProperty
  $SX = [Windows.Media.ScaleTransform]::ScaleXProperty; $SY = [Windows.Media.ScaleTransform]::ScaleYProperty; $sp = New-Object Spring
  $privDot.Visibility = $(if ($script:privCol -and -not $want -and -not $win.IsVisible) { 'Visible' } else { 'Collapsed' })
  if ($want) {
    (& $af MicBallDot).Fill = New-Brush $script:privCol
    $x = $script:activity.W / 2 + $ballGap + $ballD / 2   # past every other ball on the right
    foreach ($n in 'ActBall', 'ActBallL2') { if ((& $af $n).Visibility -eq 'Visible') { $x += $ballD + $ballGap * 0.6 } }
    if ($script:nOn) { $x += $ballD + $ballGap * 0.6 }
    $from = if ($micB.Visibility -eq 'Visible') { $mv.X } else { $script:activity.W / 2 - $ballD * 0.4 }   # buds out of the pill's right end
    $s0 = if ($micB.Visibility -eq 'Visible') { $sc.ScaleX } else { 0.4 }
    $micB.BeginAnimation([Windows.UIElement]::OpacityProperty, $null); $micB.Opacity = 1; $micB.Visibility = 'Visible'
    $mv.BeginAnimation($XP, (New-Keys @(@(0,$from), @(120,$from), @(680,$x,$sp))))
    foreach ($p in $SX, $SY) { $sc.BeginAnimation($p, (New-Keys @(@(0,$s0), @(120,$s0), @(600,1,$sp)))) }
  } elseif ($micB.Visibility -eq 'Visible') {
    $in = New-Object Windows.Media.Animation.CubicEase; $in.EasingMode = 'EaseIn'
    $mv.BeginAnimation($XP, (New-Keys @(@(0,$mv.X), @(300,($islW / 2 - $ballD * 0.4),$in))))   # sinks into the shrinking pill
    foreach ($p in $SX, $SY) { $sc.BeginAnimation($p, (New-Keys @(@(0,$sc.ScaleX), @(320,0.4,$in)))) }
    $micB.BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Keys @(@(0,1), @(240,1), @(320,0))))
    $t = New-Object Windows.Threading.DispatcherTimer; $t.Interval = [TimeSpan]::FromMilliseconds(340)
    $t.Add_Tick({ $this.Stop(); if (-not ($script:privCol -and $script:activity.Open)) { $micB.Visibility = 'Collapsed' } }); $t.Start()
  }
}
# notification ball: only while it or the pill moves (same idea as the side balls)
function Get-NGooKey { if (-not ($script:nOn -or $script:nGooOn)) { return '' }; "$($actPill.ActualWidth)|$($actPillMove.X)|$((& $af NBallMove).X)|$((& $af NBallScale).ScaleX)|$((& $af NBall).Opacity)" }
Add-Frame { $script:nGooK = Get-NGooKey; Update-NGoo } { (Get-NGooKey) -ne $script:nGooK }
# ----- left side ball (an ongoing activity, e.g. Quick Share): liquid, spring-driven every frame -----
# Emerge: buds out of the pill edge through a neck that stretches, thins and snaps; the ball wobbles as it settles.
# Travel: springs (soft overshoot, 1-2 small swings), squashing along its motion by its real speed.
# Absorb: the neck re-forms as a bridge as it nears the pill, the ball merges, and the pill edge ripples once.
$lGoo = & $af LGoo
$script:lb = @{ On = $false; X = 0.0; V = 0.0; S = 0.0; SV = 0.0; TX = 0.0; TS = 1.0; W = 0.0; WV = 0.0; Neck = $false; Hide = $false; RipT = -1.0; RipA = 0.0; Last = 0L; SnapT = -1.0; SnapG = 0.0 }
function Get-LEdge { -($actPill.ActualWidth / 2) + (& $af ActPillMove).X }   # pill's left edge, from the window centre
function Set-LBall([double]$tx, [bool]$show) {
  $b = $script:lb; $l = & $af ActBallL
  (& $af ActBallLMove).BeginAnimation([Windows.Media.TranslateTransform]::XProperty, $null)
  foreach ($p in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) { (& $af ActBallLScale).BeginAnimation($p, $null) }
  if ($show) {
    if (-not $b.On) {   # bud: start just inside the pill edge, small, joined by the neck
      $b.X = (Get-LEdge) + $ballD * 0.3; $b.V = 0; $b.S = 0.42; $b.SV = 0; $b.W = 0; $b.WV = 0; $b.Neck = $true; $b.On = $true
      $b.Last = [Diagnostics.Stopwatch]::GetTimestamp(); $l.Visibility = 'Visible'
    }
    $b.TX = $tx; $b.TS = 1.0; $b.Hide = $false
  } elseif ($b.On) { $b.TX = (Get-LEdge) + $ballD * 0.35; $b.TS = 0.55; $b.Hide = $true }
}
# Step-LBall: one frame of the notification ball beside the notch. Its motion follows springs integrated
# in small sub-steps (frame time capped at 34 ms), so it stays smooth even when frames arrive late.
function Step-LBall {
  $b = $script:lb; $now = [Diagnostics.Stopwatch]::GetTimestamp()
  $dt = [math]::Min(0.034, ($now - $b.Last) / [Diagnostics.Stopwatch]::Frequency); $b.Last = $now
  $c0 = $actWin.ActualWidth / 2; $xe = $c0 + (Get-LEdge); $cy = $ballTop + $ballD / 2
  $figs = @()
  if ($b.On) {
    if ($b.Hide) { $b.TX = (Get-LEdge) + $ballD * 0.35 }   # the pill may still be shrinking: chase its edge
    # springs, integrated in small sub-steps (semi-implicit Euler)
    $n = 4; $h = $dt / $n
    for ($i = 0; $i -lt $n; $i++) {
      $b.V += (170 * ($b.TX - $b.X) - 16.5 * $b.V) * $h; $b.X += $b.V * $h                # w 13, damping 0.63
      $b.SV += (170 * ($b.TS - $b.S) - 18.2 * $b.SV) * $h; $b.S += $b.SV * $h            # size, a touch firmer
      $b.WV += (-420 * $b.W - 10 * $b.WV) * $h; $b.W += $b.WV * $h                       # wobble: w 20, damping 0.24
    }
    $st = [math]::Min(0.12, [math]::Abs($b.V) * 0.00015)   # stretch along x with speed (volume kept); kept subtle, not cartoon
    $b.W = [math]::Max(-0.05, [math]::Min(0.05, $b.W)); $st = [math]::Min($st, 0.06)   # keep it a ball: no lasting oval
    $sx = $b.S * (1 + $st + $b.W); $sy = $b.S * (1 - $st * 0.8 - $b.W * 0.8)
    $sc = & $af ActBallLScale; $sc.ScaleX = $sx; $sc.ScaleY = $sy; (& $af ActBallLMove).X = $b.X
    $r = $ballD / 2 * $sx; $ry = $ballD / 2 * $sy; $cx = $c0 + $b.X
    $gap = $xe - ($cx + $r); $maxG = $ballGap * 0.98
    (& $af ActBallLIcon).Opacity = [math]::Max(0, [math]::Min(1, ($xe - ($cx + $r)) / ($ballD * 0.25)))   # icon only once the whole ball is clear of the pill
    if ($b.Hide -and -not $b.Neck -and $gap -lt $maxG * 0.75) { $b.Neck = $true }   # the pill reaches out: the bridge forms
    if ($b.Neck) {
      $k = 1 - [math]::Max(0.0, $gap) / $maxG; $waist = $ry * [math]::Pow([math]::Max(0.0, $k), 1.3)   # thins visibly as it stretches
      if (-not $b.Hide -and ($gap -gt $maxG -or $waist -lt $ry * 0.16)) {
        $b.Neck = $false; $b.WV += 1.6   # snap: a small wobble only (drawn needles and edge ripples left slivers behind)   # snap: both ends pull back, the ball wobbles, the pill edge settles
      } else {
        $a = [math]::Min($islH * 0.48, $ry * 1.05); $ax = $xe + $ry * 0.7; $mx = ($xe + $cx + $r) / 2
        $g = New-Object Windows.Media.StreamGeometry; $c = $g.Open()
        $c.BeginFigure((New-Object Windows.Point $ax, ($cy - $a)), $true, $true)
        $c.QuadraticBezierTo((New-Object Windows.Point $mx, ($cy - $waist)), (New-Object Windows.Point $cx, ($cy - $ry * 0.85)), $true, $true)
        $c.LineTo((New-Object Windows.Point $cx, ($cy + $ry * 0.85)), $true, $true)
        $c.QuadraticBezierTo((New-Object Windows.Point $mx, ($cy + $waist)), (New-Object Windows.Point $ax, ($cy + $a)), $true, $true)
        $c.Close(); $figs += $g
      }
    }
    if ($b.Hide -and $cx -gt $xe + $ballD * 0.15) {   # merged: the ball is inside the pill
      $b.On = $false; $b.Neck = $false; (& $af ActBallL).Visibility = 'Collapsed'
    }
  }
  if ($b.SnapT -ge 0) {   # the snapped neck: each half pulls back into its body over ~120 ms, tapering to a point
    $b.SnapT += $dt; $q = 1 - $b.SnapT / 0.12
    if ($q -le 0 -or -not $b.On) { $b.SnapT = -1.0 } else {
      $len = $b.SnapG * 0.5 * $q * $q; $hw = $ballD * 0.09 * $q
      foreach ($side in @(@($xe, -1.0), @(($c0 + $b.X + $ballD / 2 * (& $af ActBallLScale).ScaleX), 1.0))) {
        $x0 = $side[0]; $dir = $side[1]   # pill edge reaches left (-1); the ball's right edge reaches right (+1)
        $g = New-Object Windows.Media.StreamGeometry; $c = $g.Open()
        $c.BeginFigure((New-Object Windows.Point ($x0 - $dir * $hw), ($cy - $hw * 1.6)), $true, $true)
        $c.QuadraticBezierTo((New-Object Windows.Point ($x0 + $dir * $len * 0.6), ($cy - $hw * 0.5)), (New-Object Windows.Point ($x0 + $dir * $len), $cy), $true, $true)
        $c.QuadraticBezierTo((New-Object Windows.Point ($x0 + $dir * $len * 0.6), ($cy + $hw * 0.5)), (New-Object Windows.Point ($x0 - $dir * $hw), ($cy + $hw * 1.6)), $true, $true)
        $c.Close(); $figs += $g
      }
    }
  }
  if ($b.RipT -ge 0) {   # one ripple on the pill edge: out, a smaller echo, settled in ~0.5 s
    $b.RipT += $dt; $t = $b.RipT
    $amp = $b.RipA * [math]::Exp(-$t * 7) * [math]::Cos($t * 2 * [math]::PI / 0.3)
    if ($t -gt 0.55) { $b.RipT = -1.0 } elseif ($amp -gt 0.3) {
      $by = [math]::Min($cy, $actPill.ActualHeight - $islH * 0.5)
      $figs += New-Object Windows.Media.EllipseGeometry (New-Object Windows.Point $xe, $by), $amp, ($islH * 0.3)
    }
  }
  if ($figs.Count) { $gg = New-Object Windows.Media.GeometryGroup; foreach ($x in $figs) { $gg.Children.Add($x) }; $gg.Freeze(); $lGoo.Data = $gg } else { $lGoo.Data = $null }
}
# left ball: only while its springs move, a ripple / snap runs, or the pill edge it hangs off moves
Add-Frame { $script:lbEdge = "$($actPill.ActualWidth)|$($actPillMove.X)"; Step-LBall } {
  $b = $script:lb
  $b.RipT -ge 0 -or $b.SnapT -ge 0 -or (-not $b.On -and $lGoo.Data) -or ($b.On -and ([math]::Abs($b.TX - $b.X) -gt 0.05 -or [math]::Abs($b.V) -gt 0.05 -or
    [math]::Abs($b.TS - $b.S) -gt 0.001 -or [math]::Abs($b.SV) -gt 0.001 -or [math]::Abs($b.W) -gt 0.001 -or [math]::Abs($b.WV) -gt 0.01 -or "$($actPill.ActualWidth)|$($actPillMove.X)" -ne $script:lbEdge)) }
$nHold = New-Object Windows.Threading.DispatcherTimer; $nHold.Interval = [TimeSpan]::FromMilliseconds(3000)
$nHold.Add_Tick({ $nHold.Stop()
  if ($script:nPersist) {   # a notification borrowed the now-playing ball: give it back
    (& $af NIcon).Source = $script:nPersist; $sp = New-Object Spring
    foreach ($p in [Windows.Media.ScaleTransform]::ScaleXProperty, [Windows.Media.ScaleTransform]::ScaleYProperty) { (& $af NIconScale).BeginAnimation($p, (New-Keys @(@(0,0.6), @(380,1,$sp)))) }
  } else { Hide-NotifBall } })
# Show-NotifPill img: app icon on the left, the message (or app name) on the right, in a widened notch
function Show-NotifPill($img) {
  # app name only (no message text): short and readable at a glance
  $script:npImg = Resize-Icon $img; $script:npTxt = if ($script:nApp) { $script:nApp } else { 'Notification' }
  Show-Activity 'notif' ($islWA * 1.45) $islH {
    param($b)
    $g = New-Object Windows.Controls.Grid; $g.Margin = New-Object Windows.Thickness ($islH * 0.4), 0, ($islH * 0.5), 0
    $c0 = New-Object Windows.Controls.ColumnDefinition; $c0.Width = 'Auto'; [void]$g.ColumnDefinitions.Add($c0); [void]$g.ColumnDefinitions.Add((New-Object Windows.Controls.ColumnDefinition))
    $im = New-Object Windows.Controls.Image; $im.Source = $script:npImg; $im.Width = $islH * 0.72; $im.Height = $islH * 0.72; [Windows.Media.RenderOptions]::SetBitmapScalingMode($im, 'HighQuality'); $im.VerticalAlignment = 'Center'
    $tx = New-ActText $script:npTxt '#FFFFFF'; $tx.TextTrimming = 'CharacterEllipsis'; $tx.VerticalAlignment = 'Center'; $tx.HorizontalAlignment = 'Right'
    $tx.Margin = New-Object Windows.Thickness ($islH * 0.3), 0, 0, 0; [Windows.Controls.Grid]::SetColumn($tx, 1)
    [void]$g.Children.Add($im); [void]$g.Children.Add($tx); [void]$b.Children.Add($g)
  } 3000
}
# Show-NotifBall img [-Persist]: pops a new notification's app icon into a small ball beside the notch
# (-Persist remembers it so it stays).
# -Keep: the Done tick, which sits beside whatever pill is open (a flash too) and is not a notification
function Show-NotifBall($img, [switch]$Persist, [switch]$Keep) { if (-not $Keep -and -not (On 'notifications')) { return };
  if ($win.IsVisible) { return }; if (-not $Keep -and ($script:activity.Open -and $script:activity.Kind -notin 'media', 'notif', 'prog' -and $script:activity.Kind -notlike 'ai-work-*')) { return }   # lock screen / a flash owns the notch (ongoing pills take the ball beside them)
  # nothing else live: the notch itself widens to show icon + message; the side ball only sits beside another activity
  if (-not $Persist -and -not $script:nOn -and (-not $script:activity.Open -or $script:activity.Kind -eq 'notif') -and -not @(Update-OngoingOrder).Count) { Show-NotifPill $img; return }
  if ($Persist) { $script:nPersist = $img } else { $img = Resize-Icon $img }
  $spring = New-Object Spring; $out = New-Object SpringSettle
  $XP = [Windows.Media.TranslateTransform]::XProperty; $OP = [Windows.UIElement]::OpacityProperty
  $SXp = [Windows.Media.ScaleTransform]::ScaleXProperty; $SYp = [Windows.Media.ScaleTransform]::ScaleYProperty
  $icon = & $af NIcon
  if ($script:nOn) {
    # another notification while the ball is out: the icon swaps with a small squeeze
    $icon.Source = $img
    foreach ($p in $SXp, $SYp) { (& $af NIconScale).BeginAnimation($p, (New-Keys @(@(0,0.6), @(380,1,$spring)))) }
    $nHold.Stop(); $nHold.Start(); return
  }
  $rec = ($script:rec -and $recWin.IsVisible) -or ($script:activity.Open -and ($Keep -or $script:activity.Kind -in 'media', 'prog' -or $script:activity.Kind -like 'ai-work-*'))   # hangs off an existing pill
  $script:nShownAt = Get-Date; $script:nTick = [bool]$Keep
  if (-not $rec) {
    # our pill stands in as the notch (WacOS's notch steps aside while actShown)
    $actPill.BeginAnimation([Windows.FrameworkElement]::WidthProperty, $null); $actPill.BeginAnimation([Windows.FrameworkElement]::HeightProperty, $null)
    $actPill.Width = $islW; $actPill.Height = $islH; $actBody.Children.Clear()
    $actPill.BeginAnimation($OP, $null); $actPill.Opacity = 1; $script:activity.Shown = $true
  } else { [WinWindow]::Raise((New-Object Windows.Interop.WindowInteropHelper $recWin).Handle) }
  [WinWindow]::Raise((New-Object Windows.Interop.WindowInteropHelper $actWin).Handle)
  $edge = Get-NEdge
  $pair = 0   # the notch stays centred; balls sit beside it at the same gap on both sides
  $in0 = $edge - $ballD / 2 - 2; $outX = $edge + $ballGap + $ballD / 2 + $pair
  $icon.Source = $img
  (& $af NBall).Visibility = 'Visible'; $script:nOn = $true
  if ($rec) {
    (& $af NBall).BeginAnimation($OP, $null); (& $af NBall).Opacity = 1
    (& $af NBallMove).BeginAnimation($XP, (New-Keys @(@(0,$in0), @(600,$outX,$spring))))
    foreach ($p in $SXp, $SYp) { (& $af NBallScale).BeginAnimation($p, (New-Keys @(@(0,0.6), @(520,1,$spring)))) }
  } else {
    # split: our notch stretches over the ball's spot, then its edge springs back and the neck snaps
    (& $af NBallMove).BeginAnimation($XP, $null); (& $af NBallMove).X = $outX
    foreach ($p in $SXp, $SYp) { (& $af NBallScale).BeginAnimation($p, $null) }
    (& $af NBall).BeginAnimation($OP, (New-Keys @(@(0,0), @(179,0), @(180,1))))
    $actPill.BeginAnimation([Windows.FrameworkElement]::WidthProperty, (New-Keys @(@(0,$islW), @(180,$combW,$out), @(720,$islW,$spring))))
    (& $af ActPillMove).BeginAnimation($XP, (New-Keys @(@(0,0), @(180,0), @(720,$pair,$spring))))
  }
  $icon.BeginAnimation($OP, (New-Keys @(@(0,0), @(420,0), @(620,1,$out))))
  foreach ($p in $SXp, $SYp) { (& $af NIconScale).BeginAnimation($p, (New-Keys @(@(0,0.5), @(240,0.5), @(620,1,$spring)))) }
  $nHold.Stop(); if (-not $Persist) { $nHold.Start() }
}
function Hide-NotifBall {
  $tick = $script:nTick; $script:nTick = $false
  if (-not $script:nOn) { return }
  $flow = New-Object Windows.Media.Animation.SineEase; $flow.EasingMode = 'EaseInOut'; $spring = New-Object Spring
  $out = New-Object SpringSettle
  $XP = [Windows.Media.TranslateTransform]::XProperty
  $rec = ($script:rec -and $recWin.IsVisible) -or ($script:activity.Open -and ($tick -or $script:activity.Kind -eq 'media'))
  $edge = if ($rec) { Get-NEdge } else { $islW / 2 }
  (& $af NIcon).BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Anim (& $af NIcon).Opacity 0 160 0 $out))
  if ($rec) {
    # suck-back, like a droplet into a big drop: a tiny pull away, then it accelerates in, stretching toward the pill
    # (the goo neck re-forms by itself as it nears), is swallowed at the edge, and the pill's edge bulges once and settles
    $in = New-Object Windows.Media.Animation.CubicEase; $in.EasingMode = 'EaseIn'
    $x0 = (& $af NBallMove).X; $xe = $edge - $ballD * 0.15
    (& $af NBallMove).BeginAnimation($XP, (New-Keys @(@(0,$x0), @(90,($x0 + 2),$out), @(400,$xe,$in))))
    (& $af NBallScale).BeginAnimation([Windows.Media.ScaleTransform]::ScaleXProperty, (New-Keys @(@(0,1), @(90,0.96,$out), @(300,0.92,$in), @(400,0.5,$in))))
    (& $af NBallScale).BeginAnimation([Windows.Media.ScaleTransform]::ScaleYProperty, (New-Keys @(@(0,1), @(90,1.03,$out), @(300,0.8,$in), @(400,0.35,$in))))
    (& $af NBall).BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Keys @(@(0,1), @(399,1), @(400,0))))
    if (-not ($script:rec -and $recWin.IsVisible)) {
      $pw = if ($script:activity.W) { $script:activity.W } else { $actPill.ActualWidth }; $bump = $ballD * 0.28; $px = (& $af ActPillMove).X
      $actPill.BeginAnimation([Windows.FrameworkElement]::WidthProperty, (New-Keys @(@(0,$actPill.ActualWidth), @(330,$pw), @(420,($pw + $bump),$out), @(900,$pw,$spring))))
      (& $af ActPillMove).BeginAnimation($XP, (New-Keys @(@(0,$px), @(330,$px), @(420,($px + $bump / 2),$out), @(900,$px,$spring))))   # the bulge is on the right, where it landed
    }
  } else {
    # join: the notch's edge stretches over the ball, then springs back to notch size
    $px = (& $af ActPillMove).X
    $actPill.BeginAnimation([Windows.FrameworkElement]::WidthProperty, (New-Keys @(@(0,$islW), @(380,$combW,$flow), @(900,$islW,$spring))))
    (& $af ActPillMove).BeginAnimation($XP, (New-Keys @(@(0,$px), @(380,0,$flow))))
    (& $af NBall).BeginAnimation([Windows.UIElement]::OpacityProperty, (New-Keys @(@(0,1), @(379,1), @(380,0))))
  }
  $script:nEnd = New-Object Windows.Threading.DispatcherTimer; $script:nEnd.Interval = [TimeSpan]::FromMilliseconds($(if ($rec) { 430 } else { 920 }))
  $script:nEnd.Add_Tick({
    $script:nEnd.Stop(); $script:nOn = $false; (& $af NBall).Visibility = 'Collapsed'
    if (-not $script:activity.Open) { $script:activity.Shown = $false }
  })
  $script:nEnd.Start()
}
# polling the Windows notification list without blocking the UI: start the request, pick it up next tick
try {
  Add-Type -AssemblyName System.Runtime.WindowsRuntime
  $null = [Windows.UI.Notifications.Management.UserNotificationListener, Windows.UI.Notifications, ContentType = WindowsRuntime]
  $null = [Windows.UI.Notifications.UserNotification, Windows.UI.Notifications, ContentType = WindowsRuntime]
  $null = [Windows.Storage.Streams.IRandomAccessStreamWithContentType, Windows.Storage.Streams, ContentType = WindowsRuntime]
  $script:nListener = [Windows.UI.Notifications.Management.UserNotificationListener]::Current
  $script:nOk = "$($script:nListener.GetAccessStatus())" -eq 'Allowed'
} catch { $script:nOk = $false; Write-Log "notifications unavailable: $_" }
$nPoll = New-Object Windows.Threading.DispatcherTimer; $nPoll.Interval = [TimeSpan]::FromMilliseconds(1200)
$nPoll.Add_Tick({
  try {
    if ($script:nLogoTask) {
      if (-not $script:nLogoTask.IsCompleted) { return }
      $st = $script:nLogoTask.Result; $script:nLogoTask = $null
      $bi = New-Object Windows.Media.Imaging.BitmapImage; $bi.BeginInit(); $bi.CacheOption = 'OnLoad'
      $bi.StreamSource = [System.IO.WindowsRuntimeStreamExtensions]::AsStreamForRead($st); $bi.EndInit(); $bi.Freeze()
      Write-Log "notification: $($script:nApp)"
      if ($script:nApp -match 'Quick Share') {
        $script:qsUntil = (Get-Date).AddMinutes(3)
        if (-not @($script:progActive.Keys | Where-Object { $_ -like 'qs*' }).Count -and $script:nText -match 'sent|received|complete|done') {
          if (-not $script:qsIcon) { $script:qsIcon = Get-ExeIcon 'nearby_share' }; Show-ProgressDone $script:qsIcon $true; return }
      }
      if ($script:nApp -match '^Claude$') { if ($script:nText -match 'permission|approv|allow|confirm') { Show-AgentApproval 'claudeapp'; $script:aiApprT = Get-Date } else { Show-AgentDone 'claudeapp' }; return }
      if ($script:nApp -match 'Antigravity') { if ($script:nText -match 'permission|approv|allow|confirm|review') { Show-AgentApproval 'antigravity'; $script:aiApprT = Get-Date } else { Show-AgentDone 'antigravity' }; return }
      Show-NotifBall $bi; return
    }
    if (-not $script:nTask) { $script:nTask = Start-WinRT ($script:nListener.GetNotificationsAsync([Windows.UI.Notifications.NotificationKinds]::Toast)) ([System.Collections.Generic.IReadOnlyList[Windows.UI.Notifications.UserNotification]]); return }
    if (-not $script:nTask.IsCompleted) { return }
    $list = @($script:nTask.Result); $script:nTask = $null
    $ids = @($list | ForEach-Object { $_.Id })
    if ($null -eq $script:nSeen) { $script:nSeen = $ids; return }   # first look: only what arrives from now on
    $new = @($list | Where-Object { $script:nSeen -notcontains $_.Id })
    $script:nSeen = $ids
    if ($new.Count) {
      $n = $new[-1]; $di = if ($n.AppInfo) { $n.AppInfo.DisplayInfo } else { $null }   # some notifications carry no app info
      if ($di) {
        $script:nApp = $di.DisplayName
        $script:nText = try { (@($n.Notification.Visual.GetBinding('ToastGeneric').GetTextElements()) | ForEach-Object { $_.Text }) -join ' ' } catch { '' }
        $logo = $di.GetLogo((New-Object Windows.Foundation.Size 128, 128))
        if ($logo) { $script:nLogoTask = Start-WinRT ($logo.OpenReadAsync()) ([Windows.Storage.Streams.IRandomAccessStreamWithContentType]) }
      }
    }
  } catch { Write-Log "notification poll: $_"; $script:nTask = $null; $script:nLogoTask = $null }
})
if ($script:nOk) { $nPoll.Start() }
# logonLock: opt-in (missing = off), lock right after Windows sign-in. FakeLock.exe --logon covers the
# desktop with the wallpaper until then: tell it the lock is drawn so it can close
if ($script:testMode -or ($style['logonLock'] -eq $true -and (On 'lockScreen'))) {
  Show-Lock -Instant
  [void]$win.Dispatcher.BeginInvoke([Action]{ $coverEv = $null; if ([Threading.EventWaitHandle]::TryOpenExisting('Local\FakeLockCover', [ref]$coverEv)) { [void]$coverEv.Set(); $coverEv.Dispose(); Write-Log 'logon cover released' } }, [Windows.Threading.DispatcherPriority]::ApplicationIdle)
} else { (Get-Process -Id $PID).PriorityClass = 'Normal'; Write-Log 'started in background (no lock at logon)' }
# self-tests and promo demos (FAKELOCK_* switches) live in tests\lock-drivers.ps1. Dot-sourced so they share
# this script's scope; the release zip has no tests folder, so a stray FAKELOCK_* variable just does nothing.
$lockDrivers = Join-Path $PSScriptRoot 'tests\lock-drivers.ps1'
if ($script:testMode -and (Test-Path $lockDrivers)) { . $lockDrivers }
# display scale / resolution changed: powershell.exe keeps the DPI it started with, so every size and the
# notch's centre go stale (the notch sat off-centre). Restart into a fresh copy once things settle and
# we're unlocked; the new copy waits on the mutex until this one has gone.
# Refresh-rate changes (Fn+R) also fire DisplaySettingsChanged but change no size, so only restart when
# screen bounds or DPI differ.
function Get-DispKey { (([Windows.Forms.Screen]::AllScreens | ForEach-Object { "$($_.Bounds)" }) -join ';') + '|' + (Get-ItemProperty 'HKCU:\Control Panel\Desktop\WindowMetrics' -Name AppliedDPI -ErrorAction SilentlyContinue).AppliedDPI }
$script:dispKey = Get-DispKey; $script:srcRestart = $false
$script:dispT = New-Object Windows.Threading.DispatcherTimer; $script:dispT.Interval = [TimeSpan]::FromSeconds(2)
$script:dispT.Add_Tick({
  if ($win.IsVisible) { return }   # locked: retry after unlock
  $this.Stop()
  $k = Get-DispKey
  if (-not $script:srcRestart -and $k -eq $script:dispKey) { Write-Log 'display changed (refresh rate only): no restart'; return }
  Write-Log "restarting: $(if ($script:srcRestart) { 'source changed' } else { "display $($script:dispKey) -> $k" })"
  Start-Process powershell.exe -WindowStyle Hidden -ArgumentList '-NoProfile', '-STA', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`""
  [Environment]::Exit(0) })
if (-not ($env:FAKELOCK_PRIVTEST -or $env:FAKELOCK_NOTCHTEST)) {
  [Microsoft.Win32.SystemEvents]::add_DisplaySettingsChanged({ $win.Dispatcher.BeginInvoke([Action]{ $script:dispT.Stop(); $script:dispT.Start() }) | Out-Null })
}
# lock.ps1 / winl.cs / facecam.cs edited (an update, or a change while developing): restart the same way, once unlocked,
# so changes apply without restarting FakeLock by hand
if (-not ($env:FAKELOCK_PRIVTEST -or $env:FAKELOCK_NOTCHTEST -or $env:FAKELOCK_CLEANTEST)) {
  $script:srcFiles = @($PSCommandPath, $winlCs, (Join-Path $PSScriptRoot 'facecam.cs')) | Where-Object { Test-Path $_ }
  $script:srcStamp = ($script:srcFiles | ForEach-Object { (Get-Item $_).LastWriteTimeUtc.Ticks }) -join ','
  $srcT = New-Object Windows.Threading.DispatcherTimer; $srcT.Interval = [TimeSpan]::FromSeconds(2)
  $srcT.Add_Tick({
    $s = ($script:srcFiles | ForEach-Object { (Get-Item $_).LastWriteTimeUtc.Ticks }) -join ','
    if ($s -ne $script:srcStamp) { $script:srcStamp = $s; Write-Log 'source changed'; $script:srcRestart = $true; $script:dispT.Stop(); $script:dispT.Start() }
  })
  $srcT.Start()
}
[Windows.Threading.Dispatcher]::Run()








