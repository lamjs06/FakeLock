# FakeLock Settings: a small window that edits style.json, name.txt, avatar.jpg and password.txt.
# The running lock.ps1 picks changes up within a second (Sync-Settings). Face ID / lock actions are
# sent to it as one-word requests in request.txt.
#   powershell -NoProfile -STA -ExecutionPolicy Bypass -File .\settings.ps1
Add-Type -AssemblyName PresentationFramework, System.Windows.Forms
$root = $PSScriptRoot
$styleFile = Join-Path $root 'style.json'; $nameFile = Join-Path $root 'name.txt'
$avatar = Join-Path $root 'avatar.jpg'; $pwFile = Join-Path $root 'password.txt'; $reqFile = Join-Path $root 'request.txt'
function Get-Hash([string]$s) {   # same as lock.ps1
  [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash([Text.Encoding]::UTF8.GetBytes($s))) -replace '-'
}

$style = [ordered]@{ font = 'Rounded'; weight = 'SemiBold'; color = 'Glass'; box = 'Frosted' }
if (Test-Path $styleFile) {
  try { (Get-Content $styleFile -Raw | ConvertFrom-Json).PSObject.Properties | ForEach-Object { $style[$_.Name] = $_.Value } } catch {}
}
function Save-Style { $style | ConvertTo-Json | Set-Content $styleFile -Encoding UTF8 }

# key, label (all default on; lock.ps1 treats a missing key as on)
$features = @(
  @('faceId', 'Face ID scan when locking'), @('liveWallpaper', 'Live wallpaper (wallpaper.mp4)'),
  @('volume', 'Volume / brightness / silent'), @('keyboard', 'Caps Lock / input language'),
  @('clipboard', 'Copied to clipboard'), @('media', 'Now playing'),
  @('devices', 'Earbuds / Bluetooth devices'), @('battery', 'Battery / power mode'),
  @('network', 'Wi-Fi / VPN'), @('progress', 'Downloads / file copy progress'),
  @('agents', 'AI agent status'), @('notifications', 'Notification ball'))

[xml]$xaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="FakeLock Settings" Width="460" Height="720" WindowStartupLocation="CenterScreen"
        Background="#1C1C1E" Foreground="White" FontFamily="SF Pro Text, Segoe UI" FontSize="13">
  <Window.Resources>
    <Style TargetType="TextBlock" x:Key="H"><Setter Property="FontSize" Value="12"/><Setter Property="Foreground" Value="#8E8E93"/><Setter Property="Margin" Value="4,16,0,6"/></Style>
    <Style TargetType="Border"><Setter Property="Background" Value="#2C2C2E"/><Setter Property="CornerRadius" Value="10"/><Setter Property="Padding" Value="14,10"/></Style>
    <Style TargetType="Button"><Setter Property="Margin" Value="0,0,8,0"/><Setter Property="Padding" Value="12,4"/></Style>
    <Style TargetType="CheckBox"><Setter Property="Foreground" Value="White"/><Setter Property="Margin" Value="0,4"/></Style>
    <Style TargetType="ComboBox"><Setter Property="Width" Value="170"/><Setter Property="HorizontalAlignment" Value="Right"/></Style>
  </Window.Resources>
  <ScrollViewer VerticalScrollBarVisibility="Auto"><StackPanel Margin="18,6,18,18">
    <TextBlock Text="FakeLock" FontSize="22" FontWeight="Bold" Margin="4,8,0,0"/>
    <TextBlock Style="{StaticResource H}" Text="PROFILE"/>
    <Border><StackPanel>
      <DockPanel><TextBlock Text="Name" VerticalAlignment="Center"/><TextBox Name="NameBox" Width="220" HorizontalAlignment="Right"/></DockPanel>
      <DockPanel Margin="0,10,0,0"><TextBlock Text="Picture" VerticalAlignment="Center"/>
        <StackPanel Orientation="Horizontal" HorizontalAlignment="Right"><Button Name="PickPhoto" Content="Choose photo..."/><Button Name="NoPhoto" Content="Use initials" Margin="0"/></StackPanel></DockPanel>
    </StackPanel></Border>
    <TextBlock Style="{StaticResource H}" Text="LOCK SCREEN"/>
    <Border><StackPanel>
      <DockPanel><TextBlock Text="Clock font" VerticalAlignment="Center"/><ComboBox Name="Font"/></DockPanel>
      <DockPanel Margin="0,8,0,0"><TextBlock Text="Clock weight" VerticalAlignment="Center"/><ComboBox Name="Weight"/></DockPanel>
      <DockPanel Margin="0,8,0,0"><TextBlock Text="Clock colour" VerticalAlignment="Center"/><ComboBox Name="Color"/></DockPanel>
      <DockPanel Margin="0,8,0,0"><TextBlock Text="Password box" VerticalAlignment="Center"/><ComboBox Name="Box"/></DockPanel>
    </StackPanel></Border>
    <TextBlock Style="{StaticResource H}" Text="FEATURES"/>
    <Border><StackPanel Name="Feats"/></Border>
    <TextBlock Style="{StaticResource H}" Text="FACE ID"/>
    <Border><StackPanel>
      <TextBlock Name="FaceNote" Text="Enter your password to change Face ID." Foreground="#8E8E93" Margin="0,0,0,6"/>
      <PasswordBox Name="FacePw" Margin="0,0,0,8"/>
      <StackPanel Orientation="Horizontal"><Button Name="FaceSetup" Content="Set up"/><Button Name="FaceTest" Content="Test"/><Button Name="FaceReset" Content="Reset"/></StackPanel>
    </StackPanel></Border>
    <TextBlock Style="{StaticResource H}" Text="PASSWORD"/>
    <Border><StackPanel>
      <DockPanel><TextBlock Text="Current" VerticalAlignment="Center"/><PasswordBox Name="OldPw" Width="220" HorizontalAlignment="Right"/></DockPanel>
      <DockPanel Margin="0,8,0,0"><TextBlock Text="New (empty = none)" VerticalAlignment="Center"/><PasswordBox Name="NewPw" Width="220" HorizontalAlignment="Right"/></DockPanel>
      <StackPanel Orientation="Horizontal" Margin="0,8,0,0"><Button Name="SetPw" Content="Change password"/><TextBlock Name="PwMsg" VerticalAlignment="Center" Foreground="#8E8E93"/></StackPanel>
    </StackPanel></Border>
    <Button Name="LockNow" Content="Lock now" Margin="0,18,0,0" Padding="12,8" HorizontalAlignment="Left"/>
    <TextBlock Name="Status" Foreground="#8E8E93" Margin="4,8,0,0" TextWrapping="Wrap"/>
  </StackPanel></ScrollViewer>
</Window>
'@
$win = [Windows.Markup.XamlReader]::Load((New-Object System.Xml.XmlNodeReader $xaml))
function F($n) { $win.FindName($n) }
function Say($t) { (F Status).Text = $t }

# profile
$nb = F NameBox
$nb.Text = if (Test-Path $nameFile) { (Get-Content $nameFile -Raw).Trim() } else { $env:USERNAME }
$nb.Add_LostFocus({ $t = $nb.Text.Trim(); if ($t) { Set-Content $nameFile $t -Encoding UTF8; Say 'Name saved.' } })
(F PickPhoto).Add_Click({
  $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'Pictures|*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.webp|All files|*.*'
  if ($d.ShowDialog() -eq 'OK') { Copy-Item $d.FileName $avatar -Force; Say 'Picture saved.' }
})
(F NoPhoto).Add_Click({ Remove-Item $avatar -ErrorAction SilentlyContinue; Say 'Using initials.' })

# lock screen combos (option names must match lock.ps1's $fonts / $weights / $colors / $boxes)
foreach ($c in @(@('Font', 'font', @('Rounded', 'Display', 'Serif', 'Mono')), @('Weight', 'weight', @('Light', 'Regular', 'SemiBold', 'Bold')),
                 @('Color', 'color', @('Glass', 'White', 'Pink', 'Orange', 'Yellow', 'Green', 'Blue', 'Purple')), @('Box', 'box', @('Frosted', 'Clear', 'Dark')))) {
  $cb = F $c[0]; foreach ($o in $c[2]) { [void]$cb.Items.Add($o) }
  $cb.SelectedItem = $style[$c[1]]; $cb.Tag = $c[1]
  $cb.Add_SelectionChanged({ $style[$this.Tag] = [string]$this.SelectedItem; Save-Style; Say "$($this.Tag) = $($this.SelectedItem)" })
}

# feature switches
foreach ($ft in $features) {
  $cb = New-Object Windows.Controls.CheckBox; $cb.Content = $ft[1]; $cb.Tag = $ft[0]
  $cb.IsChecked = $style[$ft[0]] -ne $false
  $cb.Add_Click({ $style[$this.Tag] = [bool]$this.IsChecked; Save-Style; Say "$($this.Content): $(if ($this.IsChecked) { 'on' } else { 'off' })" })
  [void](F Feats).Children.Add($cb)
}

# Face ID: needs the password (if one is set), like the old Customise panel
function Test-Pw($p) { -not (Test-Path $pwFile) -or ((Get-Hash $p) -eq (Get-Content $pwFile -Raw).Trim()) }
if (-not (Test-Path $pwFile)) { (F FacePw).Visibility = 'Collapsed'; (F FaceNote).Visibility = 'Collapsed' }
function Send-Req($r) {
  if (-not (Test-Pw (F FacePw).Password)) { Say 'Wrong password.'; return }
  if (-not (Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -match 'lock\.ps1' })) { Say 'FakeLock is not running. Start launcher.vbs first.'; return }
  Set-Content $reqFile $r -Encoding ASCII; Say "Sent: $r"
}
(F FaceSetup).Add_Click({ Send-Req 'faceSetup' })
(F FaceTest).Add_Click({ Send-Req 'faceTest' })
(F FaceReset).Add_Click({ Send-Req 'faceReset' })
(F LockNow).Add_Click({
  if (-not (Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -match 'lock\.ps1' })) { Say 'FakeLock is not running.'; return }
  Set-Content $reqFile 'lock' -Encoding ASCII
})

# password change (same unsalted SHA-256 as lock.ps1 -SetPassword)
(F SetPw).Add_Click({
  if (-not (Test-Pw (F OldPw).Password)) { (F PwMsg).Text = 'Current password wrong.'; return }
  $n = (F NewPw).Password
  if ($n) { Set-Content $pwFile (Get-Hash $n) -Encoding ASCII -NoNewline; (F PwMsg).Text = 'Password changed.' }
  else { Remove-Item $pwFile -ErrorAction SilentlyContinue; (F PwMsg).Text = 'Password removed.' }
  (F OldPw).Password = ''; (F NewPw).Password = ''
})

[void]$win.ShowDialog()
