# FakeLock Settings: the app people use instead of editing files. Started by FakeLock.exe (hidden
# console), or by hand:  powershell -NoProfile -STA -ExecutionPolicy Bypass -File .\settings.ps1
# It edits style.json, name.txt, avatar.jpg, wallpaper.*, password.txt next to lock.ps1; the running
# lock.ps1 picks changes up within a second (Sync-Settings). Face ID / lock actions go to it as
# one-word requests in request.txt.  -Uninstall: remove FakeLock (Apps & features calls this).
param([switch]$Uninstall)
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, System.Windows.Forms
$root = $PSScriptRoot
$styleFile = Join-Path $root 'style.json'; $nameFile = Join-Path $root 'name.txt'; $avatar = Join-Path $root 'avatar.jpg'
$pwFile = Join-Path $root 'password.txt'; $reqFile = Join-Path $root 'request.txt'; $faceFile = Join-Path $root 'face.dat'
$wallJpg = Join-Path $root 'wallpaper.jpg'; $wallMp4 = Join-Path $root 'wallpaper.mp4'
$installDir = Join-Path $env:LOCALAPPDATA 'FakeLock'
$version = if (Test-Path "$root\version.txt") { (Get-Content "$root\version.txt" -Raw).Trim() } else { 'dev' }
$repo = 'https://github.com/lamjs06/FakeLock'

function Get-Hash([string]$s) {   # same as lock.ps1
  [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash([Text.Encoding]::UTF8.GetBytes($s))) -replace '-'
}
$style = [ordered]@{ font = 'Rounded'; weight = 'SemiBold'; color = 'Glass'; box = 'Frosted' }
if (Test-Path $styleFile) { try { (Get-Content $styleFile -Raw | ConvertFrom-Json).PSObject.Properties | ForEach-Object { $style[$_.Name] = $_.Value } } catch {} }
function Save-Style { $style | ConvertTo-Json | Set-Content $styleFile -Encoding UTF8; Update-Preview }

# ---------------- system helpers ----------------
function Get-LockProc { @(Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" -ErrorAction SilentlyContinue | Where-Object { $_.CommandLine -match 'lock\.ps1' }) }
function Start-Lock { Start-Process "$env:windir\System32\wscript.exe" "`"$root\launcher.vbs`"" }
function Stop-Lock { Get-LockProc | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue } }
function Send-Req([string]$r) {
  if (-not (Get-LockProc)) { Start-Lock }   # it reads request.txt once it is up
  Set-Content $reqFile $r -Encoding ASCII
}
function Test-Ffmpeg {
  $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')
  [bool](Get-Command ffmpeg -ErrorAction SilentlyContinue)
}
function Get-Cameras {
  if (-not (Test-Ffmpeg)) { return @() }
  @((& ffmpeg -hide_banner -list_devices true -f dshow -i dummy 2>&1) | ForEach-Object { "$_" } |
    Where-Object { $_ -match '"([^"]+)" \(video\)' } | ForEach-Object { $Matches[1] })
}
$startLnk = Join-Path ([Environment]::GetFolderPath('Startup')) 'FakeLock.lnk'
function Test-Task { schtasks /query /tn FakeLock 2>$null | Out-Null; $LASTEXITCODE -eq 0 }   # old fix.ps1 setups
function Test-Startup { (Test-Path $startLnk) -or (Test-Task) }
function Set-Startup([bool]$on) {
  if ($on) {
    if (Test-Task) { return }
    $s = (New-Object -ComObject WScript.Shell).CreateShortcut($startLnk)
    $s.TargetPath = "$env:windir\System32\wscript.exe"; $s.Arguments = "`"$root\launcher.vbs`""; $s.WorkingDirectory = $root; $s.Save()
  } else {
    Remove-Item $startLnk -ErrorAction SilentlyContinue
    if (Test-Task) { try { Start-Process schtasks '/delete /tn FakeLock /f' -Verb RunAs -Wait -WindowStyle Hidden } catch {} }
  }
}
$polKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Policies\System'
function Test-WinL { (Get-ItemProperty $polKey -ErrorAction SilentlyContinue).DisableLockWorkstation -eq 1 }
function Set-WinL([bool]$on) {
  try { if (-not (Test-Path $polKey)) { New-Item $polKey -Force | Out-Null }; Set-ItemProperty $polKey DisableLockWorkstation ([int]$on) -Type DWord -ErrorAction Stop }
  catch {   # policy key can need admin on some PCs
    try { Start-Process reg "add `"HKCU\Software\Microsoft\Windows\CurrentVersion\Policies\System`" /v DisableLockWorkstation /t REG_DWORD /d $([int]$on) /f" -Verb RunAs -Wait -WindowStyle Hidden } catch {}
  }
}
function Invoke-Uninstall {
  $msg = "Remove FakeLock from this PC?`n`nThis stops it, turns Windows' own Win + L lock back on and deletes your FakeLock password, Face ID data and pictures."
  if ([Windows.MessageBox]::Show($msg, 'Uninstall FakeLock', 'YesNo', 'Warning') -ne 'Yes') { return $false }
  Stop-Lock; Set-Startup $false; if (Test-WinL) { Set-WinL $false }
  Remove-Item (Join-Path ([Environment]::GetFolderPath('Programs')) 'FakeLock.lnk') -ErrorAction SilentlyContinue
  Remove-Item (Join-Path ([Environment]::GetFolderPath('Desktop')) 'FakeLock.lnk') -ErrorAction SilentlyContinue
  Remove-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\FakeLock' -Recurse -ErrorAction SilentlyContinue
  # only ever delete the installed copy, never a dev / git folder
  if ($root.TrimEnd('\') -eq $installDir) { Start-Process cmd "/c timeout /t 2 /nobreak >nul & rmdir /s /q `"$installDir`"" -WindowStyle Hidden }
  [Windows.MessageBox]::Show('FakeLock was removed.', 'FakeLock') | Out-Null
  $true
}
if ($Uninstall) { [void](Invoke-Uninstall); return }

# ---------------- window ----------------
[xml]$xaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="FakeLock" Width="900" Height="660" WindowStartupLocation="CenterScreen" WindowStyle="None" AllowsTransparency="True"
        Background="Transparent" ResizeMode="CanMinimize" Foreground="White" FontSize="13"
        FontFamily="SF Pro Text, Segoe UI Variable Text, Segoe UI" TextOptions.TextFormattingMode="Display">
  <Window.Resources>
    <Style TargetType="ScrollBar"><Setter Property="Width" Value="8"/><Setter Property="Template"><Setter.Value>
      <ControlTemplate TargetType="ScrollBar"><Track x:Name="PART_Track" IsDirectionReversed="True"><Track.Thumb><Thumb><Thumb.Template>
        <ControlTemplate><Border Background="#40FFFFFF" CornerRadius="4" Margin="1,2"/></ControlTemplate></Thumb.Template></Thumb></Track.Thumb></Track></ControlTemplate>
    </Setter.Value></Setter></Style>
    <Style TargetType="Button" x:Key="Btn">
      <Setter Property="Foreground" Value="White"/><Setter Property="Background" Value="#3A3A3C"/><Setter Property="Padding" Value="14,6"/>
      <Setter Property="Cursor" Value="Hand"/><Setter Property="Margin" Value="8,0,0,0"/>
      <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="Button">
        <Border x:Name="B" Background="{TemplateBinding Background}" CornerRadius="7" Padding="{TemplateBinding Padding}">
          <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/></Border>
        <ControlTemplate.Triggers>
          <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="B" Property="Opacity" Value="0.82"/></Trigger>
          <Trigger Property="IsPressed" Value="True"><Setter TargetName="B" Property="Opacity" Value="0.65"/></Trigger>
          <Trigger Property="IsEnabled" Value="False"><Setter TargetName="B" Property="Opacity" Value="0.35"/></Trigger>
        </ControlTemplate.Triggers></ControlTemplate></Setter.Value></Setter></Style>
    <Style TargetType="Button" x:Key="Accent" BasedOn="{StaticResource Btn}"><Setter Property="Background" Value="#0A84FF"/></Style>
    <Style TargetType="Button" x:Key="Danger" BasedOn="{StaticResource Btn}"><Setter Property="Foreground" Value="#FF453A"/></Style>
    <Style TargetType="CheckBox" x:Key="Switch"><Setter Property="Cursor" Value="Hand"/><Setter Property="Template"><Setter.Value>
      <ControlTemplate TargetType="CheckBox">
        <Border x:Name="T" Width="42" Height="25" CornerRadius="12.5" Background="#48484A">
          <Ellipse x:Name="K" Width="21" Height="21" Margin="2,0" Fill="White" HorizontalAlignment="Left">
            <Ellipse.Effect><DropShadowEffect BlurRadius="4" ShadowDepth="1" Opacity="0.35"/></Ellipse.Effect></Ellipse></Border>
        <ControlTemplate.Triggers><Trigger Property="IsChecked" Value="True">
          <Setter TargetName="T" Property="Background" Value="#34C759"/><Setter TargetName="K" Property="HorizontalAlignment" Value="Right"/></Trigger>
          <Trigger Property="IsEnabled" Value="False"><Setter TargetName="T" Property="Opacity" Value="0.4"/></Trigger>
        </ControlTemplate.Triggers></ControlTemplate></Setter.Value></Setter></Style>
    <Style TargetType="RadioButton" x:Key="Nav"><Setter Property="Foreground" Value="#E5E5EA"/><Setter Property="Margin" Value="0,1"/>
      <Setter Property="Cursor" Value="Hand"/><Setter Property="Template"><Setter.Value><ControlTemplate TargetType="RadioButton">
        <Border x:Name="B" Background="Transparent" CornerRadius="7" Padding="10,7"><ContentPresenter/></Border>
        <ControlTemplate.Triggers>
          <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="B" Property="Background" Value="#2A2A2D"/></Trigger>
          <Trigger Property="IsChecked" Value="True"><Setter TargetName="B" Property="Background" Value="#0A84FF"/><Setter Property="Foreground" Value="White"/></Trigger>
        </ControlTemplate.Triggers></ControlTemplate></Setter.Value></Setter></Style>
    <Style TargetType="RadioButton" x:Key="Pill"><Setter Property="Foreground" Value="White"/><Setter Property="Margin" Value="0,0,6,6"/>
      <Setter Property="Cursor" Value="Hand"/><Setter Property="Template"><Setter.Value><ControlTemplate TargetType="RadioButton">
        <Border x:Name="B" Background="#3A3A3C" CornerRadius="13" Padding="14,5"><ContentPresenter/></Border>
        <ControlTemplate.Triggers>
          <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="B" Property="Background" Value="#48484A"/></Trigger>
          <Trigger Property="IsChecked" Value="True"><Setter TargetName="B" Property="Background" Value="White"/><Setter Property="Foreground" Value="Black"/></Trigger>
        </ControlTemplate.Triggers></ControlTemplate></Setter.Value></Setter></Style>
    <Style TargetType="RadioButton" x:Key="Swatch"><Setter Property="Cursor" Value="Hand"/><Setter Property="Template"><Setter.Value>
      <ControlTemplate TargetType="RadioButton"><Grid Width="32" Height="32" Margin="0,0,8,0">
        <Ellipse x:Name="R" Stroke="Transparent" StrokeThickness="2"/><Ellipse Margin="4" Fill="{TemplateBinding Background}"/></Grid>
        <ControlTemplate.Triggers><Trigger Property="IsChecked" Value="True"><Setter TargetName="R" Property="Stroke" Value="White"/></Trigger></ControlTemplate.Triggers>
      </ControlTemplate></Setter.Value></Setter></Style>
    <Style TargetType="TextBox"><Setter Property="Foreground" Value="White"/><Setter Property="CaretBrush" Value="White"/><Setter Property="Width" Value="230"/>
      <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="TextBox">
        <Border x:Name="B" Background="#1C1C1E" BorderBrush="#48484A" BorderThickness="1" CornerRadius="7" Padding="8,5"><ScrollViewer x:Name="PART_ContentHost"/></Border>
        <ControlTemplate.Triggers><Trigger Property="IsKeyboardFocused" Value="True"><Setter TargetName="B" Property="BorderBrush" Value="#0A84FF"/></Trigger></ControlTemplate.Triggers>
      </ControlTemplate></Setter.Value></Setter></Style>
    <Style TargetType="PasswordBox"><Setter Property="Foreground" Value="White"/><Setter Property="CaretBrush" Value="White"/><Setter Property="Width" Value="230"/>
      <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="PasswordBox">
        <Border x:Name="B" Background="#1C1C1E" BorderBrush="#48484A" BorderThickness="1" CornerRadius="7" Padding="8,5"><ScrollViewer x:Name="PART_ContentHost"/></Border>
        <ControlTemplate.Triggers><Trigger Property="IsKeyboardFocused" Value="True"><Setter TargetName="B" Property="BorderBrush" Value="#0A84FF"/></Trigger></ControlTemplate.Triggers>
      </ControlTemplate></Setter.Value></Setter></Style>
  </Window.Resources>
  <Border Margin="14" CornerRadius="12" Background="#1E1E20" BorderBrush="#3A3A3C" BorderThickness="1">
    <Border.Effect><DropShadowEffect BlurRadius="20" ShadowDepth="0" Opacity="0.55"/></Border.Effect>
    <Grid><Grid.ColumnDefinitions><ColumnDefinition Width="220"/><ColumnDefinition/></Grid.ColumnDefinitions>
      <Border Name="Side" Background="#161618" CornerRadius="12,0,0,12"><DockPanel Margin="14">
        <StackPanel DockPanel.Dock="Top" Orientation="Horizontal" Margin="4,0,0,20">
          <Ellipse Name="CloseBtn" Width="12" Height="12" Fill="#FF5F57" Cursor="Hand" Margin="0,0,8,0" ToolTip="Close"/>
          <Ellipse Name="MinBtn" Width="12" Height="12" Fill="#FEBC2E" Cursor="Hand" Margin="0,0,8,0" ToolTip="Minimise"/>
          <Ellipse Width="12" Height="12" Fill="#3A3A3C"/></StackPanel>
        <StackPanel DockPanel.Dock="Top" Orientation="Horizontal" Margin="4,0,0,20">
          <Image Name="Logo" Width="36" Height="36"/>
          <StackPanel Margin="10,0,0,0" VerticalAlignment="Center"><TextBlock Text="FakeLock" FontSize="16" FontWeight="Bold"/>
            <TextBlock Name="Ver" FontSize="11" Foreground="#8E8E93"/></StackPanel></StackPanel>
        <Border DockPanel.Dock="Bottom" CornerRadius="8" Background="#232325" Padding="10,8"><StackPanel Orientation="Horizontal">
          <Ellipse Name="RunDot" Width="8" Height="8" Fill="#8E8E93" Margin="0,0,8,0"/>
          <TextBlock Name="RunText" Text="Checking..." Foreground="#C7C7CC" FontSize="12"/></StackPanel></Border>
        <StackPanel Name="Nav"/>
      </DockPanel></Border>
      <Grid Grid.Column="1" Name="Pages"/>
      <Border Grid.Column="1" Name="Toast" VerticalAlignment="Bottom" HorizontalAlignment="Center" Margin="0,0,0,20" Background="#F22C2C2E"
              CornerRadius="9" Padding="14,8" Opacity="0" IsHitTestVisible="False" BorderBrush="#48484A" BorderThickness="1">
        <TextBlock Name="ToastText"/></Border>
    </Grid>
  </Border>
</Window>
'@
$win = [Windows.Markup.XamlReader]::Load((New-Object System.Xml.XmlNodeReader $xaml))
function F($n) { $win.FindName($n) }
$bc = New-Object Windows.Media.BrushConverter
function Br([string]$hex) { $bc.ConvertFrom($hex) }
$glyphFont = New-Object Windows.Media.FontFamily 'Segoe Fluent Icons, Segoe MDL2 Assets'
function G([int]$code) { [string][char]$code }

(F CloseBtn).Add_MouseLeftButtonUp({ $win.Close() })
(F MinBtn).Add_MouseLeftButtonUp({ $win.WindowState = 'Minimized' })
(F Side).Add_MouseLeftButtonDown({ if ($_.OriginalSource -isnot [Windows.Shapes.Ellipse]) { try { $win.DragMove() } catch {} } })
(F Ver).Text = "Version $version"
if (Test-Path "$root\icon.png") { $ico = New-Object Windows.Media.Imaging.BitmapImage (New-Object Uri "$root\icon.png"); (F Logo).Source = $ico; $win.Icon = $ico }

function Say([string]$t) {
  (F ToastText).Text = $t
  $a = New-Object Windows.Media.Animation.DoubleAnimationUsingKeyFrames
  foreach ($k in @(@(0, 0), @(150, 1), @(2400, 1), @(2800, 0))) {
    [void]$a.KeyFrames.Add((New-Object Windows.Media.Animation.LinearDoubleKeyFrame $k[1], ([Windows.Media.Animation.KeyTime]::FromTimeSpan([TimeSpan]::FromMilliseconds($k[0]))))) }
  (F Toast).BeginAnimation([Windows.UIElement]::OpacityProperty, $a)
}

# ---------------- building blocks ----------------
function T([string]$text, [double]$size = 13, [string]$color = '', [string]$weight = 'Normal') {
  $t = New-Object Windows.Controls.TextBlock; $t.Text = $text; $t.FontSize = $size; $t.FontWeight = $weight; $t.TextWrapping = 'Wrap'
  if ($color) { $t.Foreground = Br $color }; $t
}
function New-Btn([string]$text, $onClick, [string]$kind = 'Btn') {
  $b = New-Object Windows.Controls.Button; $b.Content = $text; $b.Style = $win.FindResource($kind); $b.Add_Click($onClick); $b
}
function New-Switch([bool]$on, $onClick) {
  $c = New-Object Windows.Controls.CheckBox; $c.Style = $win.FindResource('Switch'); $c.IsChecked = $on; $c.Add_Click($onClick); $c
}
function New-HStack { $s = New-Object Windows.Controls.StackPanel; $s.Orientation = 'Horizontal'; foreach ($c in $args) { [void]$s.Children.Add($c) }; $s }
function New-Icon([int]$glyph, [string]$bg) {
  $b = New-Object Windows.Controls.Border; $b.Width = 28; $b.Height = 28; $b.CornerRadius = 7; $b.Background = Br $bg
  $t = T (G $glyph) 14 '#FFFFFF'; $t.FontFamily = $glyphFont; $t.HorizontalAlignment = 'Center'; $t.VerticalAlignment = 'Center'
  $b.Child = $t; $b
}
$pages = @{}; $navs = @{}
function New-Page([string]$key, [int]$glyph, [string]$label, [string]$title, [string]$sub) {
  $rb = New-Object Windows.Controls.RadioButton; $rb.Style = $win.FindResource('Nav'); $rb.GroupName = 'nav'; $rb.Tag = $key
  $g = T (G $glyph) 14; $g.FontFamily = $glyphFont; $g.Margin = '0,1,10,0'; $g.Width = 18
  $rb.Content = New-HStack $g (T $label 13 '' 'Medium')
  $rb.Add_Checked({ Show-Page $this.Tag }); [void](F Nav).Children.Add($rb); $navs[$key] = $rb
  $sv = New-Object Windows.Controls.ScrollViewer; $sv.VerticalScrollBarVisibility = 'Auto'; $sv.Visibility = 'Collapsed'
  $sp = New-Object Windows.Controls.StackPanel; $sp.Margin = '32,30,32,36'; $sv.Content = $sp
  [void]$sp.Children.Add((T $title 26 '#FFFFFF' 'Bold'))
  $s = T $sub 13 '#8E8E93'; $s.Margin = '0,4,0,4'; [void]$sp.Children.Add($s)
  [void](F Pages).Children.Add($sv); $pages[$key] = $sv; $sp
}
function Show-Page([string]$key) {
  foreach ($k in $pages.Keys) { $pages[$k].Visibility = $(if ($k -eq $key) { 'Visible' } else { 'Collapsed' }) }
  if (-not $navs[$key].IsChecked) { $navs[$key].IsChecked = $true }
}
function New-Card($page, [string]$title) {
  if ($title) { $h = T $title.ToUpper() 11 '#8E8E93' 'SemiBold'; $h.Margin = '6,22,0,7'; [void]$page.Children.Add($h) }
  $b = New-Object Windows.Controls.Border; $b.Background = Br '#2A2A2C'; $b.CornerRadius = 10; $b.BorderBrush = Br '#333336'; $b.BorderThickness = 1
  if (-not $title) { $b.Margin = '0,18,0,0' }
  $sp = New-Object Windows.Controls.StackPanel; $b.Child = $sp; [void]$page.Children.Add($b); $sp
}
function Add-Sep($card) { if ($card.Children.Count) { $s = New-Object Windows.Controls.Border; $s.Height = 1; $s.Background = Br '#363639'; $s.Margin = '14,0,0,0'; [void]$card.Children.Add($s) } }
function Add-Row($card, [string]$title, [string]$hint, $control, $icon) {
  Add-Sep $card
  $g = New-Object Windows.Controls.Grid; $g.Margin = '14,11,14,11'; $g.MinHeight = 28
  foreach ($w in 'Auto', '*', 'Auto') { $cd = New-Object Windows.Controls.ColumnDefinition; $cd.Width = $w; [void]$g.ColumnDefinitions.Add($cd) }
  if ($icon) { $icon.Margin = '0,0,12,0'; $icon.VerticalAlignment = 'Center'; [void]$g.Children.Add($icon) }
  $tx = New-Object Windows.Controls.StackPanel; $tx.VerticalAlignment = 'Center'; [Windows.Controls.Grid]::SetColumn($tx, 1)
  [void]$tx.Children.Add((T $title 13)); if ($hint) { $h = T $hint 11.5 '#8E8E93'; $h.Margin = '0,2,0,0'; [void]$tx.Children.Add($h) }
  [void]$g.Children.Add($tx)
  if ($control) { $control.VerticalAlignment = 'Center'; $control.Margin = '16,0,0,0'; [Windows.Controls.Grid]::SetColumn($control, 2); [void]$g.Children.Add($control) }
  [void]$card.Children.Add($g); $g
}
function Add-Block($card, [string]$title, $control) {
  Add-Sep $card
  $sp = New-Object Windows.Controls.StackPanel; $sp.Margin = '14,11,14,8'
  [void]$sp.Children.Add((T $title 13)); $control.Margin = '0,9,0,0'; [void]$sp.Children.Add($control); [void]$card.Children.Add($sp)
}
function New-Pills([string]$key, $options) {
  $w = New-Object Windows.Controls.WrapPanel
  foreach ($o in $options) {
    $r = New-Object Windows.Controls.RadioButton; $r.Style = $win.FindResource('Pill'); $r.GroupName = $key; $r.Content = $o; $r.Tag = @($key, $o)
    $r.IsChecked = ($style[$key] -eq $o)
    $r.Add_Checked({ $style[$this.Tag[0]] = $this.Tag[1]; Save-Style }); [void]$w.Children.Add($r)
  }
  $w
}

# ---------------- look data (names must match lock.ps1) ----------------
$fonts = [ordered]@{ Rounded = 'SF Pro Rounded, Segoe UI Variable Display'; Display = 'SF Pro Display, Segoe UI Variable Display'
                     Serif = 'New York, Georgia'; Mono = 'SF Mono, Cascadia Mono, Consolas' }
$colors = [ordered]@{ Glass = ''; White = '#FFFFFF'; Pink = '#FF7AB8'; Orange = '#FFA24D'; Yellow = '#FFD95A'
                      Green = '#63E68C'; Blue = '#64BCFF'; Purple = '#BC94FF' }
function Get-GlassBrush {
  $g = New-Object Windows.Media.LinearGradientBrush; $g.StartPoint = '0,0'; $g.EndPoint = '0,1'
  [void]$g.GradientStops.Add((New-Object Windows.Media.GradientStop ([Windows.Media.Color]::FromArgb(250, 255, 255, 255)), 0))
  [void]$g.GradientStops.Add((New-Object Windows.Media.GradientStop ([Windows.Media.Color]::FromArgb(170, 230, 236, 255)), 1)); $g
}
function Get-Name { if (Test-Path $nameFile) { (Get-Content $nameFile -Raw).Trim() } else { $env:USERNAME } }
function Get-Initials([string]$n) { $p = @($n -split '\s+' | Where-Object { $_ }); if (-not $p) { return '?' }
  (($p[0].Substring(0, 1)) + $(if ($p.Count -gt 1) { $p[-1].Substring(0, 1) } else { '' })).ToUpper() }
function Read-Bmp([string]$path, [int]$w) {
  try { $b = New-Object Windows.Media.Imaging.BitmapImage; $b.BeginInit(); $b.CacheOption = 'OnLoad'; $b.CreateOptions = 'IgnoreImageCache'
        $b.UriSource = New-Object Uri $path; if ($w) { $b.DecodePixelWidth = $w }; $b.EndInit(); $b.Freeze(); $b } catch { $null }
}
function Get-WallSrc { foreach ($p in $wallJpg, (Get-ItemProperty 'HKCU:\Control Panel\Desktop' -ErrorAction SilentlyContinue).WallPaper) { if ($p -and (Test-Path $p)) { return $p } } }
function New-Avatar([double]$size) {
  $g = New-Object Windows.Controls.Grid; $g.Width = $size; $g.Height = $size
  $e = New-Object Windows.Shapes.Ellipse; [void]$g.Children.Add($e)
  $t = T '' ($size * 0.38) '#FFFFFF' 'SemiBold'; $t.HorizontalAlignment = 'Center'; $t.VerticalAlignment = 'Center'; [void]$g.Children.Add($t); $g
}
$avatars = New-Object Collections.ArrayList
function Update-Avatars {
  $img = if (Test-Path $avatar) { Read-Bmp $avatar 160 }
  foreach ($g in $avatars) {
    if ($img) { $ib = New-Object Windows.Media.ImageBrush $img; $ib.Stretch = 'UniformToFill'; $g.Children[0].Fill = $ib; $g.Children[1].Text = '' }
    else { $g.Children[0].Fill = Br '#66FFFFFF'; $g.Children[1].Text = Get-Initials (Get-Name) }
  }
}

# ================= Page: Get started =================
$p = New-Page 'start' 0xE768 'Get started' 'Welcome to FakeLock' 'A Mac-style lock screen and Dynamic Island for Windows. Finish these steps and you are set.'
$c = New-Card $p 'Setup'
$chk = @{}
function New-Dot { $b = New-Object Windows.Controls.Border; $b.Width = 24; $b.Height = 24; $b.CornerRadius = 12; $b.BorderThickness = 1.5
  $t = T (G 0xE73E) 12 '#FFFFFF'; $t.FontFamily = $glyphFont; $t.HorizontalAlignment = 'Center'; $t.VerticalAlignment = 'Center'; $b.Child = $t; $b }
function Set-Dot($d, [bool]$ok) {
  if ($ok) { $d.Background = Br '#34C759'; $d.BorderBrush = Br '#34C759'; $d.Child.Visibility = 'Visible' }
  else { $d.Background = [Windows.Media.Brushes]::Transparent; $d.BorderBrush = Br '#636366'; $d.Child.Visibility = 'Hidden' }
}
function Add-Step([string]$key, [string]$title, [string]$hint, $control) { $d = New-Dot; [void](Add-Row $c $title $hint $control $d); $chk[$key] = @{ Dot = $d; Ctl = $control } }
Add-Step 'run' 'FakeLock is running' 'It waits quietly in the background and appears when you lock.' (New-Btn 'Start' {
  if (Get-LockProc) { Stop-Lock; Start-Sleep -Milliseconds 400; Say 'Restarting FakeLock...' } else { Say 'Starting FakeLock...' }
  Start-Lock; Update-Status })
Add-Step 'pw' 'Set a lock password' 'Without a password, any key opens the lock.' (New-Btn 'Set password' { Show-Page 'security'; [void]$newPw.Focus() })
Add-Step 'ff' 'Install ffmpeg' 'Needed for Face ID, screen recording and video wallpapers. About 100 MB.' (New-Btn 'Install' {
  if (Get-Command winget -ErrorAction SilentlyContinue) {
    Start-Process powershell "-NoProfile -Command `"Write-Host 'Installing ffmpeg...' -ForegroundColor Cyan; winget install --id Gyan.FFmpeg -e --accept-source-agreements --accept-package-agreements; Write-Host ''; Write-Host 'Done. Close this window and press Restart in FakeLock.' -ForegroundColor Green; Read-Host`""
    Say 'Installing ffmpeg in a new window...'
  } else { Start-Process 'https://ffmpeg.org/download.html'; Say 'Download ffmpeg and add it to PATH.' } } 'Accent')
Add-Step 'face' 'Set up Face ID' 'Unlock by looking at your webcam.' (New-Btn 'Set up' { Show-Page 'face' })
$c = New-Card $p 'Startup'
$swBoot = New-Switch (Test-Startup) { Set-Startup ([bool]$this.IsChecked); $this.IsChecked = Test-Startup; Say "Start with Windows: $(if ($this.IsChecked) { 'on' } else { 'off' })" }
[void](Add-Row $c 'Start with Windows' 'Run FakeLock in the background when you sign in.' $swBoot (New-Icon 0xE7E8 '#30D158'))
$swWinL = New-Switch (Test-WinL) { Set-WinL ([bool]$this.IsChecked); $this.IsChecked = Test-WinL; Say "Win + L: $(if ($this.IsChecked) { 'FakeLock' } else { 'Windows lock' })" }
[void](Add-Row $c 'Use Win + L for FakeLock' "Turns off Windows' own lock so Win + L shows FakeLock instead. Restart FakeLock after changing." $swWinL (New-Icon 0xE765 '#0A84FF'))
$lockBtn = New-Btn 'Lock now' { Send-Req 'lock'; Say 'Locking...' } 'Accent'; $lockBtn.Margin = '0,22,0,0'; $lockBtn.Padding = '22,9'; $lockBtn.HorizontalAlignment = 'Left'
[void]$p.Children.Add($lockBtn)

# ================= Page: Lock screen =================
$p = New-Page 'look' 0xE72E 'Lock Screen' 'Lock Screen' 'Your name, picture, clock and wallpaper.'
$prev = New-Object Windows.Controls.Border; $prev.Height = 270; $prev.CornerRadius = 12; $prev.Margin = '0,18,0,0'; $prev.ClipToBounds = $true; $prev.Background = Br '#333'
$pg = New-Object Windows.Controls.Grid; $prev.Child = $pg
$shade = New-Object Windows.Shapes.Rectangle; $shade.Fill = Br '#26000000'; [void]$pg.Children.Add($shade)
$notch = New-Object Windows.Controls.Border; $notch.Width = 92; $notch.Height = 22; $notch.CornerRadius = 11; $notch.Background = [Windows.Media.Brushes]::Black
$notch.VerticalAlignment = 'Top'; $notch.Margin = '0,8,0,0'; [void]$pg.Children.Add($notch)
$top = New-Object Windows.Controls.StackPanel; $top.VerticalAlignment = 'Top'; $top.HorizontalAlignment = 'Center'; $top.Margin = '0,38,0,0'
$pDate = T '' 13 '' 'SemiBold'; $pDate.HorizontalAlignment = 'Center'; $pTime = T '' 66; $pTime.HorizontalAlignment = 'Center'; $pTime.Margin = '0,-6,0,0'
[void]$top.Children.Add($pDate); [void]$top.Children.Add($pTime); [void]$pg.Children.Add($top)
$bot = New-Object Windows.Controls.StackPanel; $bot.VerticalAlignment = 'Bottom'; $bot.HorizontalAlignment = 'Center'; $bot.Margin = '0,0,0,18'
$pAv = New-Avatar 44; [void]$avatars.Add($pAv); [void]$bot.Children.Add($pAv)
$pName = T '' 12 '#FFFFFF' 'SemiBold'; $pName.HorizontalAlignment = 'Center'; $pName.Margin = '0,6,0,8'; [void]$bot.Children.Add($pName)
$pBox = New-Object Windows.Controls.Border; $pBox.Width = 150; $pBox.Height = 26; $pBox.CornerRadius = 13
$pBox.Child = T 'Enter Password' 11 '#CCFFFFFF'; $pBox.Child.HorizontalAlignment = 'Center'; $pBox.Child.VerticalAlignment = 'Center'
[void]$bot.Children.Add($pBox); [void]$pg.Children.Add($bot); [void]$p.Children.Add($prev)
function Update-Wall { $w = Get-WallSrc; if ($w -and ($b = Read-Bmp $w 900)) { $ib = New-Object Windows.Media.ImageBrush $b; $ib.Stretch = 'UniformToFill'; $prev.Background = $ib } else { $prev.Background = Br '#3A3A3C' } }
function Update-Preview {
  $now = Get-Date; $pDate.Text = $now.ToString('dddd, d MMMM'); $pTime.Text = $now.ToString('HH:mm')
  $pTime.FontFamily = New-Object Windows.Media.FontFamily $fonts[[string]$style.font]; $pTime.FontWeight = [string]$style.weight
  $pTime.Foreground = if ($colors[[string]$style.color]) { Br $colors[[string]$style.color] } else { Get-GlassBrush }
  $pDate.Foreground = $pTime.Foreground; $pName.Text = Get-Name
  switch ([string]$style.box) {
    'Clear' { $pBox.Background = [Windows.Media.Brushes]::Transparent; $pBox.BorderBrush = Br '#AAFFFFFF'; $pBox.BorderThickness = 1 }
    'Dark'  { $pBox.Background = Br '#A0000000'; $pBox.BorderThickness = 0 }
    default { $pBox.Background = Br '#50FFFFFF'; $pBox.BorderThickness = 0 }
  }
}

$c = New-Card $p 'Profile'
$nameBox = New-Object Windows.Controls.TextBox; $nameBox.Text = Get-Name
$saveName = { $t = $nameBox.Text.Trim(); if ($t -and $t -ne (Get-Name)) { Set-Content $nameFile $t -Encoding UTF8; Update-Preview; Update-Avatars; Say 'Name saved' } }
$nameBox.Add_LostFocus($saveName); $nameBox.Add_KeyDown({ if ($_.Key -eq 'Return') { & $saveName } })
[void](Add-Row $c 'Name' 'Shown under your picture.' $nameBox (New-Icon 0xE77B '#8E8E93'))
$av = New-Avatar 28; [void]$avatars.Add($av)
[void](Add-Row $c 'Picture' 'A photo, or your initials.' (New-HStack (New-Btn 'Choose photo...' {
  $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'Pictures|*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.webp'
  if ($d.ShowDialog() -eq 'OK') { Copy-Item $d.FileName $avatar -Force; Update-Avatars; Say 'Picture saved' } }) (New-Btn 'Use initials' {
  Remove-Item $avatar -ErrorAction SilentlyContinue; Update-Avatars; Say 'Using initials' })) $av)

$c = New-Card $p 'Clock'
Add-Block $c 'Font' (New-Pills 'font' $fonts.Keys)
Add-Block $c 'Thickness' (New-Pills 'weight' @('Light', 'Regular', 'SemiBold', 'Bold'))
$sw = New-Object Windows.Controls.WrapPanel
foreach ($k in $colors.Keys) {
  $r = New-Object Windows.Controls.RadioButton; $r.Style = $win.FindResource('Swatch'); $r.GroupName = 'color'; $r.Tag = $k; $r.ToolTip = $k
  $r.Background = if ($colors[$k]) { Br $colors[$k] } else { Get-GlassBrush }; $r.IsChecked = ($style.color -eq $k)
  $r.Add_Checked({ $style['color'] = $this.Tag; Save-Style }); [void]$sw.Children.Add($r)
}
Add-Block $c 'Colour' $sw
Add-Block $c 'Password box' (New-Pills 'box' @('Frosted', 'Clear', 'Dark'))

$c = New-Card $p 'Wallpaper'
$wallHint = $null
function Get-WallText { if (Test-Path $wallMp4) { 'Video: wallpaper.mp4' } elseif (Test-Path $wallJpg) { 'Your picture' } else { 'Same as your desktop' } }
$wr = Add-Row $c 'Wallpaper' (Get-WallText) (New-HStack (New-Btn 'Picture...' {
    $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'Pictures|*.jpg;*.jpeg;*.png;*.bmp'
    if ($d.ShowDialog() -eq 'OK') { Copy-Item $d.FileName $wallJpg -Force; Remove-Item $wallMp4 -ErrorAction SilentlyContinue; Update-WallRow; Say 'Wallpaper saved' } }) (New-Btn 'Video...' {
    $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'Videos|*.mp4'
    if ($d.ShowDialog() -eq 'OK') { Say 'Copying video...'; Copy-Item $d.FileName $wallMp4 -Force; Remove-Item $wallJpg -ErrorAction SilentlyContinue; Update-WallRow; Say 'Video wallpaper saved' } }) (New-Btn 'Desktop' {
    Remove-Item $wallJpg, $wallMp4 -ErrorAction SilentlyContinue; Update-WallRow; Say 'Using your desktop wallpaper' })) (New-Icon 0xE91B '#FF9F0A')
$wallHint = $wr.Children[1].Children[1]
function Update-WallRow { $wallHint.Text = Get-WallText; Update-Wall }
[void](Add-Row $c 'Play video wallpaper' 'Turn off to save battery; the first frame is shown instead.' (New-Switch ($style.liveWallpaper -ne $false) {
  $style['liveWallpaper'] = [bool]$this.IsChecked; Save-Style }) (New-Icon 0xE714 '#FF375F'))

# ================= Page: Face ID =================
$p = New-Page 'face' 0xEB68 'Face ID' 'Face ID' 'Unlock by looking at your webcam.'
$c = New-Card $p ''
$faceRow = Add-Row $c 'Face ID' '' $null (New-Icon 0xEB68 '#30D158')
$faceHint = T '' 11.5 '#8E8E93'; $faceRow.Children[1].Children.Add($faceHint) | Out-Null
[void](Add-Row $c 'Scan my face when the lock appears' 'Off: click the notch to scan.' (New-Switch ($style.faceId -ne $false) {
  $style['faceId'] = [bool]$this.IsChecked; Save-Style }) $null)
$c = New-Card $p 'Camera'
$camWrap = New-Object Windows.Controls.WrapPanel; Add-Block $c 'Webcam' $camWrap
function Update-Cameras {
  $camWrap.Children.Clear(); $cams = Get-Cameras
  if (-not $cams) { [void]$camWrap.Children.Add((T $(if (Test-Ffmpeg) { 'No camera found.' } else { 'Install ffmpeg first (Get started).' }) 12 '#8E8E93')); return }
  if (-not $style.camera -or $style.camera -notin $cams) { $style['camera'] = $cams[0]; Save-Style }
  foreach ($n in $cams) { $r = New-Object Windows.Controls.RadioButton; $r.Style = $win.FindResource('Pill'); $r.GroupName = 'cam'; $r.Content = $n; $r.Tag = $n
    $r.IsChecked = ($style.camera -eq $n); $r.Add_Checked({ $style['camera'] = $this.Tag; Save-Style; Say "Camera: $($this.Tag)" }); [void]$camWrap.Children.Add($r) }
}
$c = New-Card $p 'Manage'
$facePw = New-Object Windows.Controls.PasswordBox
$facePwRow = Add-Row $c 'Your password' 'Needed to change Face ID.' $facePw (New-Icon 0xE72E '#8E8E93')
function Test-Pw($pw) { -not (Test-Path $pwFile) -or ((Get-Hash $pw) -eq (Get-Content $pwFile -Raw).Trim()) }
function Send-Face([string]$r, [string]$msg) {
  if (-not (Test-Ffmpeg)) { Say 'Install ffmpeg first'; return }
  if (-not (Test-Pw $facePw.Password)) { Say 'Wrong password'; return }
  Send-Req $r; Say $msg
}
[void](Add-Row $c 'Face ID actions' 'Set up opens the lock screen and scans your face from 4 directions.' (New-HStack (New-Btn 'Set up' { Send-Face 'faceSetup' 'Opening Face ID setup...' } 'Accent') (New-Btn 'Test' {
  Send-Face 'faceTest' 'Locking to test Face ID...' }) (New-Btn 'Reset' { Send-Face 'faceReset' 'Face ID reset'; Start-Sleep -Milliseconds 1500; Update-Status } 'Danger')) $null)
$n = T 'Face ID here is 2D and has no liveness check: a photo of you can open it. It is for looks, not security.' 11.5 '#8E8E93'; $n.Margin = '6,12,0,0'; [void]$p.Children.Add($n)

# ================= Page: Dynamic Island =================
$p = New-Page 'island' 0xE8A1 'Dynamic Island' 'Dynamic Island' 'Pick what the notch shows while you use your PC.'
$c = New-Card $p 'Live activities'
foreach ($ft in @(
    @('volume', 'Volume and brightness', 'Level pills, Silent / Ring', 0xE767, '#0A84FF'), @('media', 'Now playing', 'Song, cover art and controls', 0xE8D6, '#FF2D55'),
    @('devices', 'Earbuds and Bluetooth', 'Connect, disconnect and battery', 0xE702, '#5E5CE6'), @('battery', 'Battery and power mode', 'Charging, low battery, Fn + Q modes', 0xE83F, '#34C759'),
    @('network', 'Wi-Fi and VPN', 'Connected and disconnected', 0xE701, '#0A84FF'), @('keyboard', 'Caps Lock and input language', 'Keyboard changes', 0xE765, '#8E8E93'),
    @('clipboard', 'Copied', 'When you copy text or a picture', 0xE8C8, '#FF9F0A'), @('progress', 'Downloads and file copies', 'Progress ring and done tick', 0xE896, '#30D158'),
    @('agents', 'AI agents', 'Claude Code / Gemini CLI working, needs approval, done', 0xE99A, '#BF5AF2'), @('notifications', 'Notifications', 'App icon bubble on new notifications', 0xEA8F, '#FF453A'))) {
  $s = New-Switch ($style[$ft[0]] -ne $false) { $style[$this.Tag] = [bool]$this.IsChecked; Save-Style; Say "$($this.ToolTip): $(if ($this.IsChecked) { 'on' } else { 'off' })" }
  $s.Tag = $ft[0]; $s.ToolTip = $ft[1]
  [void](Add-Row $c $ft[1] $ft[2] $s (New-Icon $ft[3] $ft[4]))
}
$c = New-Card $p 'Shortcuts'
[void](Add-Row $c 'Screen recording' 'Press Ctrl + Alt + R to start and stop. Saved to your Videos folder.' $null (New-Icon 0xE7C8 '#FF3B30'))

# ================= Page: Security =================
$p = New-Page 'security' 0xE8D7 'Password' 'Password' 'The password that opens FakeLock.'
$c = New-Card $p ''
$oldPw = New-Object Windows.Controls.PasswordBox; $newPw = New-Object Windows.Controls.PasswordBox; $newPw2 = New-Object Windows.Controls.PasswordBox
$oldRow = Add-Row $c 'Current password' '' $oldPw $null
[void](Add-Row $c 'New password' '' $newPw $null)
[void](Add-Row $c 'Confirm new password' '' $newPw2 $null)
$pwBtns = New-HStack (New-Btn 'Save password' {
  if (-not (Test-Pw $oldPw.Password)) { Say 'Current password is wrong'; return }
  if (-not $newPw.Password) { Say 'Type a new password'; return }
  if ($newPw.Password -ne $newPw2.Password) { Say 'The new passwords do not match'; return }
  Set-Content $pwFile (Get-Hash $newPw.Password) -Encoding ASCII; Clear-Pw; Say 'Password saved' } 'Accent') (New-Btn 'Remove password' {
  if (-not (Test-Pw $oldPw.Password)) { Say 'Current password is wrong'; return }
  Remove-Item $pwFile -ErrorAction SilentlyContinue; Clear-Pw; Say 'Password removed' } 'Danger')
$pwBtns.Margin = '0,14,0,0'; $pwBtns.Children[0].Margin = '0'; [void]$p.Children.Add($pwBtns)
function Clear-Pw { $oldPw.Password = ''; $newPw.Password = ''; $newPw2.Password = ''; Update-Status }
$n = T "FakeLock is a cosmetic lock, not real security: Ctrl + Alt + Del still works and the password is stored as a plain SHA-256 hash. Don't reuse an important password." 11.5 '#8E8E93'
$n.Margin = '6,14,0,0'; [void]$p.Children.Add($n)

# ================= Page: About =================
$p = New-Page 'about' 0xE946 'About' 'About' "FakeLock $version"
$c = New-Card $p ''
[void](Add-Row $c 'FakeLock folder' $root (New-Btn 'Open' { Start-Process explorer $root }) (New-Icon 0xE8B7 '#0A84FF'))
[void](Add-Row $c 'Log' 'What FakeLock did, for troubleshooting.' (New-Btn 'Open log' { $l = Join-Path $root 'log.txt'; if (Test-Path $l) { Start-Process notepad $l } else { Say 'No log yet' } }) (New-Icon 0xE9D9 '#8E8E93'))
[void](Add-Row $c 'Source code and updates' $repo (New-Btn 'GitHub' { Start-Process $repo }) (New-Icon 0xE943 '#3A3A3C'))
[void](Add-Row $c 'Built on WacOS' 'The macOS-style desktop for Windows by renzyxx.' (New-Btn 'WacOS' { Start-Process 'https://github.com/renzyxx/WacOS' }) (New-Icon 0xE7F4 '#5E5CE6'))
$c = New-Card $p 'Remove'
[void](Add-Row $c 'Uninstall FakeLock' 'Stops it and removes it from this PC.' (New-Btn 'Uninstall' { if (Invoke-Uninstall) { $win.Close() } } 'Danger') (New-Icon 0xE74D '#FF453A'))

# ---------------- live status ----------------
function Update-Status {
  $run = [bool](Get-LockProc); $ff = Test-Ffmpeg; $hasPw = Test-Path $pwFile; $face = Test-Path $faceFile
  (F RunDot).Fill = Br $(if ($run) { '#34C759' } else { '#8E8E93' }); (F RunText).Text = if ($run) { 'FakeLock is running' } else { 'FakeLock is stopped' }
  Set-Dot $chk.run.Dot $run; $chk.run.Ctl.Content = if ($run) { 'Restart' } else { 'Start' }
  Set-Dot $chk.pw.Dot $hasPw; $chk.pw.Ctl.Content = if ($hasPw) { 'Change' } else { 'Set password' }
  Set-Dot $chk.ff.Dot $ff; $chk.ff.Ctl.Visibility = if ($ff) { 'Collapsed' } else { 'Visible' }
  Set-Dot $chk.face.Dot $face; $chk.face.Ctl.Content = if ($face) { 'Manage' } else { 'Set up' }
  $faceHint.Text = if (-not $ff) { 'Needs ffmpeg (see Get started).' } elseif ($face) { 'Set up. You can unlock with your face.' } else { 'Not set up yet.' }
  $oldRow.Visibility = if ($hasPw) { 'Visible' } else { 'Collapsed' }; $pwBtns.Children[1].Visibility = $oldRow.Visibility
  $facePwRow.Visibility = $oldRow.Visibility
  if ($ff -and -not $script:camsDone) { $script:camsDone = $true; Update-Cameras }
}
$tm = New-Object Windows.Threading.DispatcherTimer; $tm.Interval = [TimeSpan]::FromSeconds(3)
$tm.Add_Tick({ Update-Status; $pTime.Text = (Get-Date).ToString('HH:mm') }); $tm.Start()
if (-not (Test-Ffmpeg)) { Update-Cameras }   # shows the "install ffmpeg first" note

Update-Wall; Update-Avatars; Update-Preview; Update-Status
Show-Page $(if ((Get-LockProc) -and (Test-Path $pwFile) -and (Test-Startup)) { 'look' } else { 'start' })
[void]$win.ShowDialog()
