# Promo D demo, dot-sourced from a throwaway copy of lock.ps1 (promo4-lock.ps1) so lock.ps1 itself is never edited.
# FAKELOCK_PROMOTEST4=notch: lyrics, player with lyrics, timer ruler / expanded / compact / alert, Fn keys, done tick,
#   privacy dot with mic and camera. Run once per shape (island, notch: ears) under FAKELOCK_PROMOHD.
# FAKELOCK_PROMOTEST4=lock: timer + music + agent running, then the lock screen with its live activity cards.
# Logs "promo4: <step>". Every step in try/catch; the end always stops the HD pipe.
$nPoll.Stop(); $btPoll.Stop(); $netT.Stop(); $privT.Stop(); $powerTimer.Stop(); $inT.Stop(); $mdPoll.Stop(); function Check-Clip { }
$dv = New-Object Windows.Media.DrawingVisual; $dc = $dv.RenderOpen()   # drawn cover, no outside artwork
$lg = New-Object Windows.Media.LinearGradientBrush ([Windows.Media.Color]::FromRgb(255, 94, 98)), ([Windows.Media.Color]::FromRgb(98, 54, 255)), 45
$dc.DrawRectangle($lg, $null, (New-Object Windows.Rect 0, 0, 256, 256))
$dc.DrawEllipse((New-Brush '#55FFC371'), $null, (New-Object Windows.Point 70, 190), 120, 120)
$dc.DrawEllipse((New-Brush '#4400E5FF'), $null, (New-Object Windows.Point 210, 60), 90, 90)
$dc.DrawEllipse((New-Brush '#EEFFFFFF'), $null, (New-Object Windows.Point 128, 128), 16, 16); $dc.Close()
$script:p4Cvr = New-Object Windows.Media.Imaging.RenderTargetBitmap 256, 256, 96, 96, ([Windows.Media.PixelFormats]::Pbgra32); $script:p4Cvr.Render($dv); $script:p4Cvr.Freeze()
function Start-P4Music([switch]$Lyrics) {
  $script:mdCover = $script:p4Cvr; $script:mdIcon = $script:p4Cvr; $script:mdTitle = 'Midnight Drive'; $script:mdArtist = 'Neon Coast'
  $script:mdEnd = 215; $script:mdPos = 0; $script:mdPosAt = Get-Date; $script:mdPlaying = $true
  if ($Lyrics) { $script:lyOn = $true   # original lines written for the demo
    $script:lyLines = ConvertFrom-Lrc "[00:00.40]City lights are running by`n[00:03.40]Windows down, the radio on`n[00:06.60]Every street a little brighter than the last one we were on`n[00:10.80]Hold the night a little longer`n[00:14.00]Midnight drive`n[00:18.00]" }
  Refresh-Ongoing
}
$script:p4N = 0; $script:p4Mode = $env:FAKELOCK_PROMOTEST4
$p4 = New-Object Windows.Threading.DispatcherTimer ([Windows.Threading.DispatcherPriority]::Normal); $p4.Interval = [TimeSpan]::FromMilliseconds(500)
$p4.Add_Tick({ $script:p4N++; $n = $script:p4N
  $L = { param($s) Write-Log "promo4: $s" }; $sf = Join-Path $agentDir 'claude.state'
  $wheel = { param($d) $a = New-Object Windows.Input.MouseWheelEventArgs ([Windows.Input.Mouse]::PrimaryDevice), 0, $d; $a.RoutedEvent = [Windows.UIElement]::PreviewMouseWheelEvent; $win.RaiseEvent($a) }
  try {
    if ($script:p4Mode -eq 'lock') {
      switch ($n) {
        8 { & $L 'unlock'; Unlock }
        12 { & $L 'music'; Start-P4Music }  15 { & $L 'agent'; Set-Content $sf 'working' }  18 { & $L 'timer'; Start-NotchTimer 754 }
        24 { & $L 'lock'; Show-Lock }
        44 { & $L 'wheel-down'; & $wheel -120 }  48 { & $wheel -120 }  56 { & $L 'wheel-up'; & $wheel 120 }  60 { & $wheel 120 }
        70 { & $L 'end'; Remove-Item $sf -ErrorAction SilentlyContinue; [Environment]::Exit(0) }
      }
      return
    }
    if ($script:p4Mode -eq 'tick') {   # done tick: Caps Lock pops it out as a ball, then it merges back into "Done"
      switch ($n) {
        8 { & $L 'unlock'; Unlock }
        14 { & $L 'agent-done'; Show-AgentDone 'claude' }
        20 { & $L 'caps'; Show-Caps $true }
        50 { & $L 'end'; Stop-PromoHD; [Environment]::Exit(0) }
      }
      return
    }
    if ($script:p4Mode -eq 'tail') {   # re-take: done tick popping out and merging back, privacy dot, mic / camera pills, recording
      $vol = { param($v) Show-Level 'volume' ([string][char]0xE767) $v }
      switch ($n) {
        8 { & $L 'unlock'; Unlock }
        14 { & $L 'agent-working'; Set-Content $sf 'working' }
        24 { & $L 'agent-done'; Remove-Item $sf -ErrorAction SilentlyContinue; if ($script:agents['claude']) { $script:agents['claude'].State = 'idle' }; Show-AgentDone 'claude' }
        32 { & $L 'done-popout'; & $vol 0.55 }  33 { & $vol 0.63 }  34 { & $vol 0.7 }
        52 { & $L 'mic-dot'; $script:privMic = $true; Update-PrivDot }  58 { & $L 'cam-dot'; $script:privCam = $true; Update-PrivDot }
        64 { & $L 'mic-pill'; Show-MicMute $true }  70 { & $L 'cam-pill'; Show-CamSwitch $false }
        76 { & $L 'dots-off'; $script:privCam = $false; $script:privMic = $false; Update-PrivDot }
        80 { & $L 'rec'; Start-Rec }  86 { & $L 'rec-mic'; $script:privMic = $true; Update-PrivDot }  92 { $script:privMic = $false; Update-PrivDot }
        96 { & $L 'rec-stop'; Stop-Rec }
        104 { & $L 'end'; Stop-PromoHD; [Environment]::Exit(0) }
      }
      return
    }
    switch ($n) {
      8 { & $L 'unlock'; Unlock }
      14 { & $L 'lyrics'; Start-P4Music -Lyrics }
      34 { & $L 'player'; Show-MediaPlayer }  46 { & $L 'player-close'; Show-Media $script:mdIcon }
      52 { & $L 'music-stop'; $script:mdPlaying = $false; $script:lyOn = $false; Refresh-Ongoing }
      56 { & $L 'timer-set'; Show-TimerSet }  59 { Set-TimerSetMin 5 }  63 { Set-TimerSetMin 25 }
      68 { & $L 'timer-start'; Start-NotchTimer 1500; Show-TimerX }
      78 { & $L 'timer-compact'; Show-Timer }
      88 { & $L 'timer-stop'; Stop-NotchTimer }
      92 { & $L 'timer-alert-start'; Start-NotchTimer 4 }   # runs out at ~100: Done pulses in the centre
      112 { & $L 'timer-alert-stop'; Stop-NotchTimer }
      118 { & $L 'fn-lock-on'; Show-FnLock $true }  124 { & $L 'fn-lock-off'; Show-FnLock $false }
      130 { & $L 'kb-light'; Show-KbLight 4 }  136 { & $L 'refresh'; Show-RefreshPill 60 144 }  142 { & $L 'cam-switch'; Show-CamSwitch $true }
      150 { & $L 'agent-working'; Set-Content $sf 'working' }  160 { & $L 'agent-done'; Set-Content $sf 'done' }
      168 { & $L 'done-popout'; Show-Level 'volume' ([string][char]0xE767) 0.55 }  169 { Show-Level 'volume' ([string][char]0xE767) 0.63 }  170 { Show-Level 'volume' ([string][char]0xE767) 0.7 }
      184 { & $L 'rec'; Start-Rec }  190 { & $L 'mic'; $script:privMic = $true; Update-PrivDot }  196 { & $L 'cam'; $script:privCam = $true; Update-PrivDot }
      204 { & $L 'priv-off'; $script:privCam = $false; $script:privMic = $false; Update-PrivDot }  208 { & $L 'rec-stop'; Stop-Rec }
      216 { & $L 'end'; Remove-Item $sf -ErrorAction SilentlyContinue; Stop-PromoHD; [Environment]::Exit(0) }
    }
  } catch { Write-Log "promo4 error at ${n}: $_" }
})
$p4.Start()
