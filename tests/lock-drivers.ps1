# FakeLock self-tests and promo demos: one block per FAKELOCK_<NAME> environment switch.
# Not run on its own. lock.ps1 dot-sources this file (same scope: every function, $win, $script: state)
# only when a FAKELOCK_* variable is set, after the whole app is built and before the message loop starts.
# Run them with tests\selftest.ps1, e.g.  powershell -ExecutionPolicy Bypass -File .\tests\selftest.ps1 AUDIT
# Each block schedules its steps on a DispatcherTimer and exits the process when done.
# Enter-Quiet: stops the real pollers (notifications, Bluetooth, network, privacy dots, power, input language)
# and the clipboard pill, so only the test's own steps change what is on screen
function Enter-Quiet { $nPoll.Stop(); $btPoll.Stop(); $netT.Stop(); $privT.Stop(); $powerTimer.Stop(); $inT.Stop(); $script:quiet = $true }

# self-test: FAKELOCK_VIDEOTEST=1 (needs wallpaper.mp4, camera off) logs CPU/RAM with the live wallpaper, unlocks, exits
if ($env:FAKELOCK_VIDEOTEST) {
  Stop-Face; $faceOk = $false
  $script:vtN = 0
  $vtt = New-Object Windows.Threading.DispatcherTimer; $vtt.Interval = [TimeSpan]::FromSeconds(1)
  $vtt.Add_Tick({
    $script:vtN++
    $p = Get-Process -Id $PID
    if ($script:vtN -eq 4) { $script:cpu0 = $p.TotalProcessorTime; $script:t0 = Get-Date }
    if ($script:vtN -eq 12) {
      $cpu = ($p.TotalProcessorTime - $script:cpu0).TotalSeconds / ((Get-Date) - $script:t0).TotalSeconds * 100
      Write-Log ("video-test: live=$($script:vidLive) vidWin=$($vidWin.IsVisible) bgHost=$((& $f BgHost).Visibility) cpu={0:N0}% of one core, ram={1:N0} MB, priority=$($p.PriorityClass)" -f $cpu, ($p.WorkingSet64 / 1MB))
      Unlock
    }
    if ($script:vtN -eq 15) {
      $src = (& $f Bg).Source
      Write-Log "video-test: after unlock vidWin=$($vidWin.IsVisible) frozen still=$($src.PixelWidth)x$($src.PixelHeight) priority=$($p.PriorityClass) ram=$([int]($p.WorkingSet64 / 1MB)) MB"
      [Environment]::Exit(0)
    }
  })
  $vtt.Start()
}
# self-test: FAKELOCK_PERFTEST=1 records locked-idle and unlock frame/CPU/memory baselines.
if ($env:FAKELOCK_PERFTEST) {
  Stop-Face; $faceOk = $false
  $script:perfTick = 0
  $script:perfGaps = New-Object System.Collections.Generic.List[double]
  $script:perfLast = 0.0
  $script:perfRender = [EventHandler]{
    $now = $script:perfSw.Elapsed.TotalMilliseconds
    if ($script:perfLast -gt 0) { $script:perfGaps.Add($now - $script:perfLast) }
    $script:perfLast = $now
  }
  function Start-PerfSample([string]$phase) {
    $script:perfPhase = $phase
    $script:perfGaps.Clear(); $script:perfLast = 0.0
    $script:perfSw = [Diagnostics.Stopwatch]::StartNew()
    $script:perfCpuStart = (Get-Process -Id $PID).TotalProcessorTime
  }
  function Write-PerfSample {
    $elapsed = [math]::Max(0.001, $script:perfSw.Elapsed.TotalSeconds)
    $proc = Get-Process -Id $PID
    $cpu = (($proc.TotalProcessorTime - $script:perfCpuStart).TotalSeconds / $elapsed) * 100
    $gaps = @($script:perfGaps | Sort-Object)
    $count = $gaps.Count
    $fps = if ($count) { $count / $elapsed } else { 0.0 }
    $p95 = if ($count) { [double]$gaps[[int][math]::Min($count - 1, [math]::Ceiling($count * 0.95) - 1)] } else { 0.0 }
    $max = if ($count) { [double]$gaps[-1] } else { 0.0 }
    $long = @($gaps | Where-Object { $_ -gt 33.3 }).Count
    Write-Log ("perf-test: {0} intervals={1} seconds={2:N1} avg={3:N1}fps p95={4:N1}ms max={5:N1}ms gaps>33ms={6} cpu={7:N0}%of1core ram={8:N0}MB display={9}x{10} scale={11:N2}" -f `
      $script:perfPhase, $count, $elapsed, $fps, $p95, $max, $long, $cpu, ($proc.WorkingSet64 / 1MB), $W, $H, $lkS)
  }
  Start-PerfSample 'locked-idle'
  [Windows.Media.CompositionTarget]::add_Rendering($script:perfRender)
  $script:perfTimer = New-Object Windows.Threading.DispatcherTimer
  $script:perfTimer.Interval = [TimeSpan]::FromMilliseconds(100)
  $script:perfTimer.Add_Tick({
    $script:perfTick++
    if ($script:perfTick -eq 31) {
      Write-PerfSample
      Start-PerfSample 'unlock-transition'
      Unlock
    } elseif ($script:perfTick -eq 51) {
      Write-PerfSample
      [Windows.Media.CompositionTarget]::remove_Rendering($script:perfRender)
      $script:perfTimer.Stop()
      [Environment]::Exit(0)
    }
  })
  $script:perfTimer.Start()
}
# self-test: FAKELOCK_TEST=1 plays the unlock once, logs the result and exits
if ($env:FAKELOCK_TEST) {
  $t = New-Object Windows.Threading.DispatcherTimer; $t.Interval = [TimeSpan]::FromSeconds(1.5)
  $t.Add_Tick({ $t.Stop(); Unlock })
  $win.Add_IsVisibleChanged({ if (-not $win.IsVisible) { Write-Log 'self-test: unlock finished'; [Environment]::Exit(0) } })
  $t.Start()
}
# self-test: FAKELOCK_RELOCKTEST=1 unlocks, locks again (like Win+L) and exits
if ($env:FAKELOCK_RELOCKTEST) {
  $script:rlN = 0
  $rl = New-Object Windows.Threading.DispatcherTimer; $rl.Interval = [TimeSpan]::FromSeconds(1)
  $rl.Add_Tick({
    $script:rlN++
    if ($script:rlN -eq 1) { Unlock }
    if ($script:rlN -eq 4) { Show-Lock; Write-Log "relock-test: window at $($win.Left),$($win.Top) size $($win.Width)x$($win.Height)" }
    if ($script:rlN -eq 8) { [Environment]::Exit(0) }
  })
  $rl.Start()
}
# self-test: FAKELOCK_RECLOCKTEST=1 records, locks and unlocks mid-recording, stops, exits
if ($env:FAKELOCK_RECLOCKTEST) {
  $script:rcN = 0
  $rc = New-Object Windows.Threading.DispatcherTimer; $rc.Interval = [TimeSpan]::FromSeconds(1)
  $rc.Add_Tick({
    $script:rcN++
    switch ($script:rcN) { 1 { Unlock } 3 { Start-Rec } 5 { Show-Lock } 7 { Unlock } 10 { Stop-Rec } 13 { [Environment]::Exit(0) } }
  })
  $rc.Start()
}
# self-test: FAKELOCK_SPRINGTEST=1 the damping-1 springs (Step-Spring): a fast wheel spin runs the lock cards
# past the end (rubber band) and back; a ruler flick runs on and lands on a whole minute; a flick into 180 rebounds.
# Logs "spring-test: PASS/FAIL ..." and exits.
if ($env:FAKELOCK_SPRINGTEST) {
  function Get-LkKeys { @('charge', 'charge', 'charge', 'charge') }   # 4 cards: start folded
  $script:stN = 0; $script:stTr = New-Object Collections.Generic.List[double]
  [Windows.Media.CompositionTarget]::add_Rendering([EventHandler]{ if ($script:stRec -eq 'lk' -and $null -ne $script:lkV) { $script:stTr.Add([double]$script:lkV) } elseif ($script:stRec -eq 'tm' -and $script:tmSetUi) { $script:stTr.Add($script:tmSetUi.X.X) } })
  $sx = New-Object Windows.Threading.DispatcherTimer; $sx.Interval = [TimeSpan]::FromMilliseconds(100)
  $sx.Add_Tick({ $script:stN++
    $L = { param($s) Write-Log "spring-test: $s" }
    try { switch ($script:stN) {
      20 { & $L "cards $($script:lkCards.Count) at $($script:lkV)"; $script:stRec = 'lk'; $script:stTr.Clear() }
      { $_ -ge 21 -and $_ -le 26 } { $a = New-Object Windows.Input.MouseWheelEventArgs ([Windows.Input.Mouse]::PrimaryDevice), 0, -120   # a fast spin down, 6 notches
        $a.RoutedEvent = [Windows.UIElement]::PreviewMouseWheelEvent; $win.RaiseEvent($a) }
      40 { $hi = [double]($script:lkCards.Count - 1) + [double]$script:lkOver; $tr = @($script:stTr); $mx = ($tr | Measure-Object -Maximum).Maximum
           & $L ("cards: end {0:N3}, peak {1:N3}, settled {2:N3}, frames {3}" -f $hi, $mx, $script:lkV, $tr.Count)
           & $L $(if ($mx -gt $hi + 0.05 -and [math]::Abs($script:lkV - $hi) -lt 0.01) { 'PASS cards stretch past the end and come back' } else { 'FAIL cards rubber band' })
           $script:stRec = $null }
      45 { Unlock }
      60 { Show-TimerSet }
      70 { $u = $script:tmSetUi; Set-TimerSetMin 5 -Now; $script:stRec = 'tm'; $script:stTr.Clear()
           $u.V = -2500.0; Set-TimerSetMin (Get-TimerMinAt ($u.P + $u.V * 0.2)) }   # a flick left (= more minutes)
      85 { $u = $script:tmSetUi; & $L ("ruler: flick lands on {0} min, x {1:N2} (target {2:N2}), frames {3}" -f $script:tmSetMin, $u.X.X, $u.To, $script:stTr.Count)
           & $L $(if ($script:tmSetMin -gt 5 -and [math]::Abs($u.X.X - $u.To) -lt 0.01) { 'PASS ruler flick runs on and lands on a minute' } else { 'FAIL ruler flick' })
           Set-TimerSetMin 176 -Now; $script:stTr.Clear(); $u.V = -6000.0; Set-TimerSetMin (Get-TimerMinAt ($u.P + $u.V * 0.2)) }   # a hard flick into the 180 end
      100 { $u = $script:tmSetUi; $tr = @($script:stTr); $mn = ($tr | Measure-Object -Minimum).Minimum
           & $L ("ruler: end {0:N2}, furthest {1:N2}, settled {2:N2}" -f $u.To, $mn, $u.X.X)
           & $L $(if ($script:tmSetMin -eq 180 -and $mn -lt $u.To - 0.5 -and $u.To - $mn -lt $u.W / 3 -and [math]::Abs($u.X.X - $u.To) -lt 0.01) { 'PASS ruler hits 180 and rebounds a little' } else { 'FAIL ruler rebound' }) }
      110 { & $L 'end'; [Environment]::Exit(0) }
    } } catch { & $L "FAIL $_" } })
  $sx.Start()
}
# self-test: FAKELOCK_ACTTEST=1 live activity engine: small pill, big pill, same-kind bump, then with recording
if ($env:FAKELOCK_ACTTEST) {
  $script:atN = 0
  $demo = { param($text) $fs = $islH * 0.42; { param($b) $t = New-Object Windows.Controls.TextBlock; $t.Text = $text; $t.Foreground = [Windows.Media.Brushes]::White
    $t.FontSize = $fs; $t.FontWeight = 'SemiBold'; [Windows.Media.TextOptions]::SetTextHintingMode($t, 'Animated'); $t.HorizontalAlignment = 'Center'; $t.VerticalAlignment = 'Center'; [void]$b.Children.Add($t) }.GetNewClosure() }
  $at = New-Object Windows.Threading.DispatcherTimer; $at.Interval = [TimeSpan]::FromMilliseconds(250)
  $at.Add_Tick({
    $script:atN++
    switch ($script:atN) {
      2 { Unlock }
      8 { Write-Log 'act-test: copied'; Show-Copied 'text' }
      16 { Show-Copied 'file' }
      22 { Show-Copied 'screenshot' }
      28 { Write-Log 'act-test: caps'; Show-Caps $true }
      32 { Show-Caps $false }
      38 { $mu = $false; $rv = [single]0; if ([WinAudio]::TryGetVolume([ref]$rv, [ref]$mu)) { Write-Log "act-test: volume real $rv"; Show-Level 'volume' ([string][char]0xE767) $rv } else { Write-Log 'act-test: volume unavailable' } }
      40 { Write-Log ("act-test: vol fill scale {0}" -f $script:lvFill.RenderTransform.ScaleX) }
      47 { $fl = $script:lvFill; Write-Log ("act-test: bri fill scale {0}" -f $fl.RenderTransform.ScaleX) }
      44 { $rb = (Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness).CurrentBrightness; Write-Log "act-test: brightness real $rb"; Show-Level 'brightness' ([string][char]0xE706) ($rb / 100) }
      52 { Write-Log 'act-test: media'; Show-Media (Get-AppIcon 'chrome.exe') }
      66 { Write-Log 'act-test: buds'; Show-Buds $true 81 }
      94 { Write-Log 'act-test: buds off'; Show-Buds $false $null }
      108 { Write-Log 'act-test: notif'; $script:testLogo = $null
           $t = Start-WinRT ($script:nListener.GetNotificationsAsync([Windows.UI.Notifications.NotificationKinds]::Toast)) ([System.Collections.Generic.IReadOnlyList[Windows.UI.Notifications.UserNotification]]); [void]$t.Wait(2000)
           $n = @($t.Result)[-1]; $lt = Start-WinRT ($n.AppInfo.DisplayInfo.GetLogo((New-Object Windows.Foundation.Size 64, 64)).OpenReadAsync()) ([Windows.Storage.Streams.IRandomAccessStreamWithContentType]); [void]$lt.Wait(2000)
           $bi = New-Object Windows.Media.Imaging.BitmapImage; $bi.BeginInit(); $bi.CacheOption = 'OnLoad'; $bi.StreamSource = [System.IO.WindowsRuntimeStreamExtensions]::AsStreamForRead($lt.Result); $bi.EndInit(); $bi.Freeze()
           $script:testLogo = $bi; Show-NotifBall $bi }
      112 { Write-Log 'act-test: media playing'; $mdPoll.Stop(); $script:mdIcon = $script:testLogo; $script:mdPlaying = $true; Refresh-Ongoing }
      126 { Write-Log 'act-test: flash over media'; Show-Copied 'text' }
      146 { Write-Log 'act-test: rec'; Start-Rec }
      164 { Write-Log 'act-test: flash with rec + media'; Show-Caps $true }
      184 { Write-Log 'act-test: media stops'; $script:mdPlaying = $false; Refresh-Ongoing }
      198 { Write-Log 'act-test: notif with rec'; Show-NotifBall $script:testLogo }
      214 { Write-Log 'act-test: stop'; Stop-Rec }
      232 { Write-Log 'act-test: done'; [Environment]::Exit(0) }
    }
  })
  $at.Start()
}
# self-test: FAKELOCK_AUDIT=1 walks every state / transition and checks the result after each step (PASS / FAIL in log.txt)
if ($env:FAKELOCK_AUDIT) {
  $script:auN = 0; $script:auFail = 0; $script:auPass = 0; $script:actSeen = @{}
  # real notifications, copies and Bluetooth would take the notch mid-check: the audit drives those itself
  Enter-Quiet
  function Write-Check([string]$name, [bool]$ok, [string]$why = '') {
    if ($ok) { $script:auPass++ } else { $script:auFail++ }
    Write-Log ("AUDIT {0} {1}{2}" -f $(if ($ok) { 'PASS' } else { 'FAIL' }), $name, $(if ($why) { " - $why" } else { '' }))
  }
  $testKey = '0123456789ABCDEF0123456789ABCDEF'
  $testTicks = [DateTime]::UtcNow.Ticks.ToString([Globalization.CultureInfo]::InvariantCulture)
  $testNonce = [guid]::NewGuid().ToString('N')
  $testMac = Get-RequestMac $testKey 'faceReset' $testTicks $testNonce
  $testRequest = "v1|faceReset|$testTicks|$testNonce|$testMac"
  $script:settingsNonces = @{}
  Write-Check 'signed settings request accepted' ((Get-AuthorizedSettingsAction $testRequest $true $testKey) -eq 'faceReset')
  Write-Check 'signed settings request cannot be replayed' ($null -eq (Get-AuthorizedSettingsAction $testRequest $true $testKey))
  $badNonce = [guid]::NewGuid().ToString('N'); $badMac = '0' * 64
  if ($badMac -eq $testMac) { $badMac = 'F' * 64 }
  Write-Check 'settings request rejects invalid signature' ($null -eq (Get-AuthorizedSettingsAction "v1|faceReset|$testTicks|$badNonce|$badMac" $true $testKey))
  $oldTicks = ([DateTime]::UtcNow - [TimeSpan]::FromMinutes(6)).Ticks.ToString([Globalization.CultureInfo]::InvariantCulture)
  $oldNonce = [guid]::NewGuid().ToString('N'); $oldMac = Get-RequestMac $testKey 'faceReset' $oldTicks $oldNonce
  Write-Check 'settings request rejects expired signature' ($null -eq (Get-AuthorizedSettingsAction "v1|faceReset|$oldTicks|$oldNonce|$oldMac" $true $testKey))
  Write-Check 'no-password request remains compatible' ((Get-AuthorizedSettingsAction 'faceReset' $false '') -eq 'faceReset')
  Write-Check 'password-protected request rejects unsigned action' ($null -eq (Get-AuthorizedSettingsAction 'faceReset' $true $testKey))
  $qsNone = [WinProgress]::ParseQuickShare('unrelated log text')
  $qsActive = [WinProgress]::ParseQuickShare('status: kInProgress, is_final_status: 0, is_self_share: 0, progress: 26.12')
  $qsDone = [WinProgress]::ParseQuickShare('status: kComplete, is_final_status: 1, is_self_share: 0, progress: 100')
  $qsFailed = [WinProgress]::ParseQuickShare('status: kFailed, is_final_status: 1, is_self_share: 0, progress: 0')
  Write-Check 'Quick Share parser ignores unrelated text' ($null -eq $qsNone)
  Write-Check 'Quick Share parser reads progress' ($qsActive.State -eq [QuickShareState]::InProgress -and $qsActive.Percent -eq 26)
  Write-Check 'Quick Share parser reports completion' ($qsDone.State -eq [QuickShareState]::Completed -and $null -eq $qsDone.Percent)
  Write-Check 'Quick Share parser reports failure' ($qsFailed.State -eq [QuickShareState]::Failed -and $null -eq $qsFailed.Percent)
  function Test-Near($a, $b) { [math]::Abs([double]$a - [double]$b) -lt 1.5 }
  # nothing open: our plain notch, no balls, nothing left over
  function Check-Idle([string]$step) {
    Write-Check "$step idle: no activity open" (-not $script:actOpen) "actOpen=$($script:actOpen) kind=$($script:actKind)"
    Write-Check "$step idle: notch is notch-sized" ((Test-Near $actPill.ActualWidth $islW) -and (Test-Near $actPill.ActualHeight $islH)) "pill $([int]$actPill.ActualWidth)x$([int]$actPill.ActualHeight)"
    Write-Check "$step idle: notch visible" ($actPill.Opacity -gt 0.9 -and $actWin.Opacity -gt 0.9) "pill op $($actPill.Opacity) win op $($actWin.Opacity)"
    Write-Check "$step idle: no balls left" ((& $af ActBall).Visibility -ne 'Visible' -and (& $af ActBallL).Visibility -ne 'Visible' -and -not $script:nOn) "R=$((& $af ActBall).Visibility) L=$((& $af ActBallL).Visibility) n=$($script:nOn)"
    Write-Check "$step idle: notch centred" (Test-Near (& $af ActPillMove).X 0) "pair $((& $af ActPillMove).X)"
    Write-Check "$step idle: no old content" ($actBody.Children.Count -le 1) "children $($actBody.Children.Count)"
  }
  # shown at some point in the last $sec seconds (short flashes can be gone before a fixed-time check)
  function Check-Seen([string]$step, [string]$kind, [double]$sec = 6) {
    $t = $script:actSeen[$kind]; Write-Check "$step shown: $kind" ($t -and ((Get-Date) - $t).TotalSeconds -lt $sec) "last $t, now kind=$($script:actKind)"
  }
  function Check-Hover([string]$step, [string]$kind) {
    $c = [Windows.Forms.Cursor]::Position
    Write-Check "$step open: $kind" ($script:actOpen -and $script:actKind -eq $kind) "kind=$($script:actKind) hover=$($script:mdHover) cursor=$($c.X),$($c.Y) idle=$([WinWindow]::IdleSeconds())s"
  }
  function Check-Open([string]$step, [string]$kindLike) {
    Write-Check "$step open: $kindLike" ($script:actOpen -and $script:actKind -like $kindLike) "kind=$($script:actKind) open=$($script:actOpen)"
    Write-Check "$step open: pill visible" ($actPill.Opacity -gt 0.9) "op $($actPill.Opacity)"
  }
  function Check-Rec([string]$step) {
    $ok = $recWin.IsVisible -or $script:actBall
    Write-Check "$step recording shown (pill or red ball)" $ok "recWin=$($recWin.IsVisible) actBall=$($script:actBall)"
    if ($recWin.IsVisible -and -not $script:actOpen) { Write-Check "$step recording pill full width" (Test-Near $recPill.ActualWidth $recW) "w $([int]$recPill.ActualWidth)" }
  }
  function Check-Unlocked([string]$step) {
    Write-Check "$step lock window gone" (-not $win.IsVisible) "win visible"
  }
  $sf = Join-Path $agentDir 'claude.state'
  # Quick Share-style log line (needs FAKELOCK_QSLOG set at launch)
  function Write-Qs([string]$st, [double]$pc) { if ($env:FAKELOCK_QSLOG) { Add-Content $env:FAKELOCK_QSLOG ("I1130 TransferMetadata<usage: Sharing, status: $st, is_final_status: 0, is_self_share: 0, progress: {0:F2}, x>" -f $pc) } }
  # real mouse: rest on the pill (hover) or move far away (leave)
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  function Set-MouseOnPill { $pt = $actPill.PointToScreen((New-Object Windows.Point ($actPill.ActualWidth / 2), ($actPill.ActualHeight / 2))); [Windows.Forms.Cursor]::Position = New-Object Drawing.Point ([int]$pt.X), ([int]$pt.Y) }
  function Set-MouseAway { [Windows.Forms.Cursor]::Position = New-Object Drawing.Point 200, 600 }
  # an element sits fully inside the pill (nothing clipped by its edges)
  function Test-InPill($el, [string]$name) {
    $pt = $el.TranslatePoint((New-Object Windows.Point 0, 0), $actPill)
    $ok = $pt.X -ge -0.5 -and $pt.Y -ge -0.5 -and ($pt.X + $el.ActualWidth) -le ($actPill.ActualWidth + 0.5) -and ($pt.Y + $el.ActualHeight) -le ($actPill.ActualHeight + 0.5) -and $el.ActualWidth -gt 1
    Write-Check "$name inside pill" $ok ("at {0:N1},{1:N1} size {2:N1}x{3:N1} pill {4:N1}x{5:N1}" -f $pt.X, $pt.Y, $el.ActualWidth, $el.ActualHeight, $actPill.ActualWidth, $actPill.ActualHeight)
  }
  # [tick, action] - 2 ticks per second; checks run after things have settled
  $script:auSteps = @(
    @(2,  { Unlock }),
    @(10, { Check-Unlocked 'unlock'; Check-Idle 'start' }),
    @(12, { Show-Copied 'text' }), @(13, { Check-Open 'copied' 'copy-text' }),
    @(20, { Check-Idle 'copied closed' }),
    @(22, { Show-Caps $true }), @(22.5, { Show-Caps $false }), @(23, { Show-Caps $true }),
    @(24, { Check-Open 'caps rapid' 'caps-on' }),
    @(30, { Check-Idle 'caps closed' }),
    @(32, { foreach ($v in 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8) { Show-Level 'volume' ([string][char]0xE767) $v } }),
    @(33, { Check-Open 'volume burst' 'volume'; Write-Check 'volume burst: bar at 80%' ([math]::Abs($script:lvFill.RenderTransform.ScaleX - 0.8) -lt 0.03) "scale $($script:lvFill.RenderTransform.ScaleX)" }),
    @(34, { Show-Level 'brightness' ([string][char]0xE706) 0.42 }),
    @(35, { Check-Open 'vol->bri' 'brightness'; Write-Check 'brightness bar at 42%' ([math]::Abs($script:lvFill.RenderTransform.ScaleX - 0.42) -lt 0.03) "scale $($script:lvFill.RenderTransform.ScaleX)" }),
    @(40, { Check-Idle 'levels closed' }),
    @(42, { Show-NotifBall $progFolderImg }), @(43, { Write-Check 'notif out' ($script:nOn -or $script:actKind -eq 'notif') }),
    @(44, { Show-NotifBall $progZipImg }),
    @(52, { Check-Idle 'notif closed' }),
    @(54, { $mdPoll.Stop(); $script:mdIcon = $progFolderImg; $script:mdPlaying = $true; Refresh-Ongoing }),
    @(56, { Check-Open 'music ongoing' 'media' }),
    @(57, { Show-Copied 'file' }), @(58, { Check-Open 'flash over music' 'copy-file'; Write-Check 'music folded into the notch' (-not $script:lb.On -or $script:lb.Hide) "lb.On=$($script:lb.On) hide=$($script:lb.Hide)" }),
    @(64, { Check-Open 'music back' 'media'; Write-Check 'left ball gone' ((& $af ActBallL).Visibility -ne 'Visible') "L=$((& $af ActBallL).Visibility)" }),
    @(65, { $script:mdPlaying = $false; if ($script:actKind -eq 'media') { Close-Activity } }),
    @(70, { Check-Idle 'music stopped' }),
    @(72, { Set-Content $sf 'working' }), @(74, { Check-Open 'AI working' 'ai-work-*' }),
    @(75, { Set-Content $sf 'approval' }), @(76, { Check-Open 'AI approval' 'ai-appr-*' }),
    @(77, { Set-Content $sf 'input' }), @(78, { Check-Open 'AI input' 'ai-appr-*' }),
    @(79, { Set-Content $sf 'working' }), @(81, { Check-Open 'AI back to working' 'ai-work-*' }),
    @(82, { Set-Content $sf 'done' }), @(83, { Check-Open 'AI done' 'ai-done-*' }),
    @(90, { Check-Idle 'AI finished' }),
    @(92, { Start-Rec }), @(96, { Check-Rec 'rec started' }),
    @(97, { Show-Caps $true }), @(98, { Check-Open 'flash with rec' 'caps-on'; Check-Rec 'flash with rec' }),
    @(104, { Write-Check 'rec pill back after flash' ($recWin.IsVisible -and -not $script:actOpen) "recWin=$($recWin.IsVisible) open=$($script:actOpen)"; Check-Rec 'after flash' }),
    @(105, { Show-NotifBall $progZipImg }), @(106, { Write-Check 'notif beside rec' $script:nOn }),
    @(112, { Write-Check 'notif gone (rec)' (-not $script:nOn) }),
    @(113, { $script:mdPlaying = $true; Set-Content $sf 'working' }),
    @(116, { Write-Check 'rec + AI: AI ball beside rec' ($script:nOn -and $recWin.IsVisible) "n=$($script:nOn) rec=$($recWin.IsVisible)" }),
    @(117, { Step-Ongoing 1 }), @(120, { Check-Open 'swipe 1' 'ai-work-*'; Write-Check 'swipe 1: red ball' ((& $af ActBall).Visibility -eq 'Visible') }),
    @(121, { Step-Ongoing 1 }), @(124, { Write-Check 'swipe 2: next in centre' ($script:actOpen -or $recWin.IsVisible) "kind=$($script:actKind)" }),
    @(125, { Step-Ongoing 1 }), @(128, { Write-Check 'swipe 3 settled' ($script:actOpen -or $recWin.IsVisible) }),
    @(129, { Show-Caps $false }), @(130, { Check-Open 'flash over 3' 'caps-off' }),
    @(137, { Select-Ongoing 'rec' -1 }), @(140, { Write-Check 'click red ball: rec centre' ($recWin.IsVisible -and -not $script:actOpen) "rec=$($recWin.IsVisible) open=$($script:actOpen) kind=$($script:actKind)" }),
    @(141, { Set-Content $sf 'done'; $script:mdPlaying = $false }),
    @(148, { Show-Lock }), @(150, { Write-Check 'Win+L with rec: lock up' $win.IsVisible; Write-Check 'Win+L with rec: no ball on the lock notch' ((& $f BallRoot).Visibility -ne 'Visible') }),
    @(154, { Unlock }), @(164, { Check-Unlocked 'unlock with rec'; Check-Rec 'unlock with rec'; Write-Check 'lock ball hidden' ((& $f BallRoot).Visibility -ne 'Visible' -or -not $win.IsVisible) }),
    @(166, { Stop-Rec }), @(176, { Write-Check 'rec stopped: pill gone' (-not $recWin.IsVisible) "recWin=$($recWin.IsVisible)"; Check-Idle 'rec stopped' }),
    @(178, { Show-Buds $true 64 }), @(180, { Check-Open 'buds' 'buds-on' }),
    @(181, { Show-Buds $false $null }), @(182, { Check-Open 'buds off' 'buds-off' }),
    @(190, { Check-Idle 'devices done' }),
    @(192, { $script:dlF = Join-Path $dlDir 'fakelock-audit.bin.crdownload'; $script:dlS = [IO.File]::Create($script:dlF); $script:dlS.Write((New-Object byte[] (3MB)), 0, 3MB); $script:dlS.Flush() }),
    @(196, { Check-Open 'download progress' 'prog'; Write-Check 'download size shown' ($script:pgNum.Text -match 'MB') "label '$($script:pgNum.Text)'" }),
    @(197, { $script:dlS.Close(); Move-Item $script:dlF (Join-Path $dlDir 'fakelock-audit.bin') -Force }),
    @(199, { Check-Open 'download done' 'prog-done-True' }),
    @(206, { Remove-Item (Join-Path $dlDir 'fakelock-audit.bin') -ErrorAction SilentlyContinue; Check-Idle 'download finished' }),
    @(208, { Show-Lock }), @(210, { Unlock }), @(220, { Check-Unlocked 'plain lock/unlock'; Check-Idle 'plain unlock' }),
    @(222, { Show-Copied 'text'; Show-Lock }), @(226, { Write-Check 'Win+L during flash: closed' (-not $script:actOpen) "open=$($script:actOpen)" }),
    @(228, { Unlock }), @(238, { Check-Unlocked 'unlock after flash'; Check-Idle 'unlock after flash' }),
    # ----- progress pill + hover detail + side balls (Quick Share, AI working, music) -----
    @(240, { Set-MouseAway; Set-Content $sf 'working'; Write-Qs 'kInProgress' 30 }),
    @(244, { $order = @(Update-OngoingOrder); Write-Check 'qs + AI: both ongoing' (($order -contains 'prog') -and ($order -contains 'ai')) "order $($order -join ',')" }),
    @(245, { Select-Ongoing 'prog' 1 }),
    @(248, { Check-Open 'qs centre' 'prog'; Write-Check 'qs centre: AI as left ball' ($script:leftKind -eq 'ai' -and (& $af ActBallL).Visibility -eq 'Visible') "left=$($script:leftKind)"
             Write-Check 'qs pill: no number' ($script:pgNum.Visibility -ne 'Visible'); Test-InPill $script:pgIcon 'qs pill icon' }),
    @(249, { Set-MouseOnPill }),
    @(253, { Check-Hover 'hover opens detail' 'prog-x'; Write-Check 'detail: no duplicate qs ball' ($script:leftKind -ne 'prog') "left=$($script:leftKind)"
             Write-Check 'detail: AI ball still beside' ((& $af ActBallL).Visibility -eq 'Visible' -and $script:leftKind -eq 'ai') "left=$($script:leftKind) vis=$((& $af ActBallL).Visibility)"
             Write-Check 'detail: name' ($script:pxName.Text -eq 'Quick Share') "'$($script:pxName.Text)'"; Write-Check 'detail: 30%' ($script:pxPct.Text -eq '30%') "'$($script:pxPct.Text)'"
             Test-InPill $script:pxIcon 'detail icon'; Test-InPill $script:pxPct 'detail %'; Test-InPill $script:pxFill.Parent 'detail bar' }),
    @(254, { Write-Qs 'kInProgress' 64 }),
    @(257, { Write-Check 'detail follows %' ($script:pxPct.Text -eq '64%') "'$($script:pxPct.Text)'"; Write-Check 'detail bar at 64%' ([math]::Abs($script:pxFill.RenderTransform.ScaleX - 0.64) -lt 0.03) "scale $($script:pxFill.RenderTransform.ScaleX)" }),
    @(258, { Show-Copied 'text' }), @(259, { Check-Open 'flash over detail' 'copy-text' }),
    @(262, { Write-Check 'flash ends: straight back, no empty notch' ($script:actOpen -and $script:actKind -like 'prog*') "open=$($script:actOpen) kind=$($script:actKind)" }),
    @(266, { Check-Open 'after flash: progress back' 'prog*' }),
    @(267, { Set-MouseAway }), @(270, { Check-Open 'leave: compact ring' 'prog' }),
    @(271, { Set-MouseOnPill }), @(275, { Check-Hover 'hover again' 'prog-x' }),
    @(276, { Show-Lock }), @(278, { Write-Check 'lock over detail: closed' (-not $script:actOpen) "open=$($script:actOpen) kind=$($script:actKind)" }),
    @(279, { Set-MouseAway; Unlock }), @(289, { Check-Unlocked 'unlock with qs'; Write-Check 'unlock with qs: something shown' $script:actOpen "kind=$($script:actKind)" }),
    @(290, { Write-Qs 'kComplete' 100 }), @(294, { Check-Seen 'qs done tick' 'prog-done-True' }),
    @(300, { $order = @(Update-OngoingOrder); Write-Check 'qs gone from ongoing' (-not ($order -contains 'prog')) "order $($order -join ',')" }),
    @(301, { Write-Qs 'kInProgress' 10 }), @(304, { Write-Qs 'kFailed' 10 }), @(307, { Check-Seen 'qs failed: grey x' 'prog-done-False' }),
    # ----- music player hover with AI working: left ball is AI, never music -----
    @(314, { $script:mdIcon = $progFolderImg; $script:mdPlaying = $true; Select-Ongoing 'media' 1 }),
    @(317, { Check-Open 'music centre' 'media' }), @(318, { Set-MouseOnPill }),
    @(322, { Check-Hover 'hover music player' 'media-x'; Write-Check 'player: no duplicate music ball' ($script:leftKind -ne 'media') "left=$($script:leftKind)" }),
    @(323, { Show-Level 'volume' ([string][char]0xE767) 0.5 }), @(324, { Check-Open 'volume over player' 'volume' }),
    @(330, { Set-MouseAway }), @(334, { Check-Open 'music back after volume' 'media*' }),
    @(335, { $script:mdPlaying = $false; Set-Content $sf 'done' }),
    @(337, { Show-Copied 'screenshot' }), @(338, { Check-Open 'screenshot flash' 'copy-screenshot' }),
    # ----- Silent / Ring through the real volume path, battery, Wi-Fi / VPN, privacy dots -----
    @(342, { [WinAudio]::VolMuted = $true; [WinAudio]::VolChanged = $true }), @(343, { Check-Open 'mute: silent' 'silent-on'; Test-InPill $script:actIcon 'silent bell' }),
    @(345, { [WinAudio]::VolMuted = $false; [WinAudio]::VolChanged = $true }), @(346, { Check-Open 'unmute: ring' 'silent-off' }),
    @(347, { [WinAudio]::VolLevel = 0.4; [WinAudio]::VolChanged = $true }), @(348, { Check-Open 'level change: volume bar, not bell' 'volume' }),
    @(354, { Show-Battery 'charging' 64 }), @(355, { Check-Open 'charging' 'battery-charging'; Test-InPill $script:btFill.Parent 'battery shape' }),
    @(361, { Show-Battery 'low' 18 }), @(362, { Check-Open 'low battery' 'battery-low'; Test-InPill $script:actRight 'low battery text' }),
    @(370, { Show-Net 'wifi' $true 'PutraFiber' }), @(371, { Check-Open 'wifi on' 'net-wifi-True'; Test-InPill $script:actRight 'wifi text' }),
    @(374, { Show-Net 'vpn' $true 'Tailscale' }), @(375, { Check-Open 'vpn on' 'net-vpn-True' }),
    @(378, { Show-Net 'wifi' $false '' }), @(379, { Check-Open 'wifi off' 'net-wifi-False' }),
    @(386, { $script:privMic = $true; $script:privCam = $false; Update-PrivDot }),
    @(387, { Write-Check 'mic: orange dot' ($privDot.Visibility -eq 'Visible' -and "$($privDot.Fill)" -match 'FF9F0A') "vis=$($privDot.Visibility) fill=$($privDot.Fill)"; Test-InPill $privDot 'privacy dot (idle)' }),
    @(388, { $script:privCam = $true; Update-PrivDot }), @(389, { Write-Check 'camera wins: green dot' ("$($privDot.Fill)" -match '30D158') "fill=$($privDot.Fill)" }),
    @(390, { Show-Copied 'text' }), @(391, { Test-InPill $privDot 'privacy dot (flash open)'; Write-Check 'dot clear of flash text' (($privDot.TranslatePoint((New-Object Windows.Point 0, 0), $actPill).X) -ge ($script:actRight.TranslatePoint((New-Object Windows.Point 0, 0), $actPill).X + $script:actRight.ActualWidth - 0.5)) }),
    @(396, { Start-Rec }), @(400, { Write-Check 'rec pill: dot shown' ($recPriv.Visibility -eq 'Visible') }),
    @(401, { Show-Lock }), @(403, { Update-PrivDot; Write-Check 'lock: dot hidden' ($privDot.Visibility -ne 'Visible') }),
    @(404, { Unlock }), @(414, { Update-PrivDot; Write-Check 'unlock: dot back' ($privDot.Visibility -eq 'Visible') }),
    @(415, { Stop-Rec; $script:privCam = $false; $script:privMic = $false; Update-PrivDot }), @(420, { Write-Check 'dot off' ($privDot.Visibility -ne 'Visible') }),
    @(428, { Check-Idle 'all done' }),
    @(430, { Write-Log ("AUDIT DONE: {0} pass, {1} fail" -f $script:auPass, $script:auFail); Remove-Item $agentDir -Recurse -Force -ErrorAction SilentlyContinue; [Environment]::Exit(0) })
  )
  $au = New-Object Windows.Threading.DispatcherTimer; $au.Interval = [TimeSpan]::FromMilliseconds(250)
  $au.Add_Tick({
    $script:auN += 0.5
    foreach ($st in $script:auSteps) { if ([double]$st[0] -eq $script:auN) { try { & $st[1] } catch { Write-Check "step $($st[0]) ran" $false "$_" } } }
  })
  $au.Start()
}
# self-test: FAKELOCK_RECMEDIATEST=1 recording + music playing through two lock / unlock cycles
if ($env:FAKELOCK_RECMEDIATEST) {
  $script:rmN = 0
  $rm = New-Object Windows.Threading.DispatcherTimer; $rm.Interval = [TimeSpan]::FromMilliseconds(500)
  $rm.Add_Tick({
    $script:rmN++
    switch ($script:rmN) {
      2 { Unlock }
      8 { $mdPoll.Stop(); $script:mdIcon = Get-AppIcon 'explorer.exe'; $script:mdPlaying = $true; Refresh-Ongoing }
      12 { Write-Log 'rm-test: rec'; Start-Rec }
      20 { Write-Log 'rm-test: Win+L'; Show-Lock }
      26 { Write-Log 'rm-test: face unlock'; Unlock -Face -Swipe }
      40 { Write-Log ("rm-test: after face unlock recWin={0} n={1} nPersist={2} open={3} kind={4} ball={5}" -f $recWin.IsVisible, $script:nOn, [bool]$script:nPersist, $script:actOpen, $script:actKind, (& $f BallRoot).Visibility) }
      42 { Write-Log 'rm-test: Win+L 2'; Show-Lock }
      48 { Write-Log 'rm-test: password unlock'; Unlock }
      60 { Write-Log ("rm-test: after pw unlock recWin={0} n={1} nPersist={2} open={3} kind={4}" -f $recWin.IsVisible, $script:nOn, [bool]$script:nPersist, $script:actOpen, $script:actKind) }
      62 { Stop-Rec }
      72 { Write-Log 'rm-test: end'; [Environment]::Exit(0) }
    }
  })
  $rm.Start()
}
# self-test: FAKELOCK_MEDIATEST=1 now-playing pill, hover player (opened directly), back to compact
if ($env:FAKELOCK_MEDIATEST) {
  $script:mtN = 0
  $mt = New-Object Windows.Threading.DispatcherTimer; $mt.Interval = [TimeSpan]::FromMilliseconds(500)
  $mt.Add_Tick({
    $script:mtN++
    switch ($script:mtN) {
      2 { Unlock }
      8 { $mdPoll.Stop(); $script:mdIcon = Get-AppIcon 'explorer.exe'; $script:mdTitle = 'Test Song Title That Is Long'; $script:mdArtist = 'Some Artist'; $script:mdPlaying = $true; Refresh-Ongoing }
      12 { Write-Log 'media-test: hover'; Show-MediaPlayer }
      14 { Write-Log ("media-test: player open={0} kind={1} w={2} h={3}" -f $script:actOpen, $script:actKind, [int]$actPill.ActualWidth, [int]$actPill.ActualHeight) }
      20 { Write-Log 'media-test: leave'; Show-Media $script:mdIcon }
      23 { Write-Log ("media-test: back kind={0} w={1}" -f $script:actKind, [int]$actPill.ActualWidth); [Environment]::Exit(0) }
    }
  })
  $mt.Start()
}
# self-test: FAKELOCK_LYTEST=<folder> lyrics: compact pill rolling lines (one long), player with lyrics, switch off; frames saved
if ($env:FAKELOCK_LYTEST) {
  $script:lyN = 0
  function Save-Ly($name) {
    $rtb = New-Object Windows.Media.Imaging.RenderTargetBitmap ([int]$actWin.ActualWidth), ([int]$actWin.ActualHeight), 96, 96, 'Pbgra32'
    $dv = New-Object Windows.Media.DrawingVisual; $dc = $dv.RenderOpen(); $dc.DrawRectangle((New-Brush '#2A6F7A'), $null, (New-Object Windows.Rect 0, 0, $actWin.ActualWidth, $actWin.ActualHeight))
    $dc.DrawRectangle((New-Object Windows.Media.VisualBrush $actWin.Content), $null, (New-Object Windows.Rect 0, 0, $actWin.ActualWidth, $actWin.ActualHeight)); $dc.Close()
    $rtb.Render($dv); $enc = New-Object Windows.Media.Imaging.PngBitmapEncoder; $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($rtb))
    $fs = [IO.File]::Create((Join-Path $env:FAKELOCK_LYTEST "$name.png")); $enc.Save($fs); $fs.Close()
  }
  $lyx = New-Object Windows.Threading.DispatcherTimer; $lyx.Interval = [TimeSpan]::FromMilliseconds(100)
  $lyx.Add_Tick({ $script:lyN++; $n = $script:lyN
    switch ($n) {
      5 { Unlock }
      30 { $mdPoll.Stop(); $script:lyOn = $true; $script:mdIcon = Get-AppIcon 'explorer.exe'; $script:mdTitle = 'Midnight Drive'; $script:mdArtist = 'Neon Coast'; $script:mdPlaying = $true
           $script:mdEnd = 200; $script:mdPos = 0; $script:mdPosAt = Get-Date
           $script:lyLines = ConvertFrom-Lrc "[00:00.50]First line here`n[00:03.00]This second line is much too long to fit inside the notch pill so it scrolls`n[00:09.00]我们的过去 分分合合太多`n[00:12.00]"
           Refresh-Ongoing }
      140 { Write-Log ("ly-test: compact kind={0} w={1} line='{2}'" -f $script:actKind, [int]$actPill.ActualWidth, $script:lyUi.T.Text); Show-MediaPlayer }
      160 { Write-Log ("ly-test: player kind={0} h={1} cur='{2}' next='{3}'" -f $script:actKind, [int]$actPill.ActualHeight, $script:lyX.C.Text, $script:lyX.N.Text) }
      170 { Switch-Lyrics } 185 { Write-Log ("ly-test: off h={0}" -f [int]$actPill.ActualHeight); $script:lyOn = $true; Remove-Item $lyFlag -ErrorAction SilentlyContinue; Show-Media $script:mdIcon }
      200 { Write-Log 'ly-test: end'; [Environment]::Exit(0) } }
    if ($n -ge 30 -and $n -le 198 -and $n % 3 -eq 0) { Save-Ly ('l{0:d3}' -f $n) } })
  $lyx.Start()
}
# self-test: FAKELOCK_PROGTEST=1 a real Explorer copy (temp files, deleted after) + a fake growing download
if ($env:FAKELOCK_PROGTEST) {
  $script:ptN = 0; $script:ptDir = Join-Path $env:TEMP 'fakelock-progtest'
  $pt = New-Object Windows.Threading.DispatcherTimer; $pt.Interval = [TimeSpan]::FromMilliseconds(500)
  $pt.Add_Tick({
    $script:ptN++
    switch ($script:ptN) {
      2 { Unlock; New-Item -ItemType Directory -Force "$($script:ptDir)\src", "$($script:ptDir)\dst" | Out-Null
          $fs = [IO.File]::Create("$($script:ptDir)\src\big.bin"); $fs.SetLength(2GB); $fs.Close() }
      4 { $script:ptN = 39 }
      6 { Write-Log 'prog-test: explorer copy'; $sh = New-Object -ComObject Shell.Application; $sh.NameSpace("$($script:ptDir)\dst").CopyHere("$($script:ptDir)\src\big.bin", 16) }
      40 { Write-Log 'prog-test: download'; $script:dlF = Join-Path $dlDir 'fakelock-test.zip.crdownload'; $script:dlS = [IO.File]::Create($script:dlF) }
      43 { Write-Log 'prog-test: swipe progress to centre'; Select-Ongoing 'prog' 1 }
      { $_ -ge 41 -and $_ -le 52 } { if ($script:dlS) { $script:dlS.Write((New-Object byte[] (6MB)), 0, 6MB); $script:dlS.Flush() } }
      53 { $script:dlS.Close(); $script:dlS = $null; Move-Item $script:dlF (Join-Path $dlDir 'fakelock-test.zip') -Force }
      64 { Remove-Item (Join-Path $dlDir 'fakelock-test.zip') -ErrorAction SilentlyContinue; Remove-Item $script:ptDir -Recurse -Force -ErrorAction SilentlyContinue; Write-Log 'prog-test: end'; [Environment]::Exit(0) }
    }
  })
  $pt.Start()
}
# self-test: FAKELOCK_QSTEST=1 (with FAKELOCK_QSLOG=<temp file>) writes Quick Share-style log lines: 0..100% then kComplete
if ($env:FAKELOCK_QSTEST) {
  $script:qtN = 0
  $qt = New-Object Windows.Threading.DispatcherTimer; $qt.Interval = [TimeSpan]::FromMilliseconds(500)
  $qt.Add_Tick({
    $script:qtN++
    $line = { param($st, $p) Add-Content $env:FAKELOCK_QSLOG "I1130 OnTransferUpdate: TransferMetadata<usage: Sharing, status: $st, is_final_status: 0, is_self_share: 0, progress: $p, is_original: 0, transferred_bytes: 0>, destination_directory=D:\" }
    switch ($script:qtN) {
      2 { Unlock }
      6 { Write-Log 'qs-test: connecting'; & $line 'kConnecting' '0.00' }
      { $_ -ge 8 -and $_ -le 20 } { & $line 'kInProgress' ('{0:F2}' -f (($script:qtN - 8) * 8.1)) }
      11 { Write-Log 'qs-test: swipe progress to centre'; Select-Ongoing 'prog' 1 }
      15 { Write-Log 'qs-test: hover detail'; Show-ProgressDetail }
      19 { Write-Log 'qs-test: leave detail'; Show-Progress }
      22 { Write-Log 'qs-test: complete'; & $line 'kComplete' '100.00' }
      32 { Write-Log 'qs-test: end'; [Environment]::Exit(0) }
    }
  })
  $qt.Start()
}
# demo: FAKELOCK_PROMOTEST=1 (+ FAKELOCK_QSLOG) plays every notch state once, for screen-recording a promo; logs "promo: <step>"
if ($env:FAKELOCK_PROMOTEST) {
  Enter-Quiet
  $script:prN = 0
  $pr = New-Object Windows.Threading.DispatcherTimer; $pr.Interval = [TimeSpan]::FromMilliseconds(500)
  $pr.Add_Tick({ $script:prN++
    $qs = { param($st, $p) if ($env:FAKELOCK_QSLOG) { Add-Content $env:FAKELOCK_QSLOG "I1130 OnTransferUpdate: TransferMetadata<usage: Sharing, status: $st, is_final_status: 0, is_self_share: 0, progress: $p, is_original: 0, transferred_bytes: 0>, destination_directory=D:\" } }
    $pm = { param($m) [void](New-Event -SourceIdentifier FakeLockPowerMode -MessageData $m) }
    $L = { param($s) Write-Log "promo: $s" }
    switch ($script:prN) {
      8 { & $L 'unlock'; Unlock }
      14 { & $L 'power'; & $pm 1 } 19 { & $pm 2 } 24 { & $pm 3 } 29 { & $pm 255 }
      36 { & $L 'silent'; Show-Silent $true } 42 { Show-Silent $false }
      48 { & $L 'charging'; Show-Battery 'charging' 64 }
      54 { & $L 'wifi'; Show-Net 'wifi' $true 'Home Wi-Fi' } 60 { & $L 'vpn'; Show-Net 'vpn' $true 'VPN' }
      66 { & $L 'copied'; Show-Copied 'text' }
      71 { & $L 'caps'; Show-Caps $true }
      76 { & $L 'buds'; Show-Buds $true 81 }
      84 { & $L 'media'; $mdPoll.Stop(); $script:mdIcon = Get-AppIcon 'chrome.exe'; $script:mdTitle = 'Midnight Drive'; $script:mdArtist = 'FakeLock Demo'; $script:mdPlaying = $true; Refresh-Ongoing }
      90 { & $L 'player'; Show-MediaPlayer } 100 { Show-Media $script:mdIcon }
      106 { & $L 'quickshare'; & $qs 'kConnecting' '0.00' }
      { $_ -ge 108 -and $_ -le 126 } { & $qs 'kInProgress' ('{0:F2}' -f (($script:prN - 108) * 5.5)) }
      110 { Select-Ongoing 'prog' 1 } 116 { & $L 'qs-detail'; Show-ProgressDetail } 124 { Show-Progress }
      128 { & $qs 'kComplete' '100.00' }
      138 { & $L 'rec'; Start-Rec } 144 { & $L 'mic'; $script:privMic = $true; Update-PrivDot } 150 { & $L 'cam'; $script:privCam = $true; Update-PrivDot }
      156 { $script:privCam = $false; $script:privMic = $false; Update-PrivDot } 160 { Stop-Rec; $script:mdPlaying = $false; Refresh-Ongoing }
      166 { & $L 'low'; Show-Battery 'low' 10 }
      176 { & $L 'lock'; Show-Lock }
      186 { & $L 'end'; if ($script:hdIn) { $script:hdIn.Close(); $script:hdIn = $null; [void]$script:hdP.WaitForExit(20000) }; [Environment]::Exit(0) }
    } })
  $pr.Start()
}
function Stop-PromoHD { if ($script:hdIn) { $script:hdIn.Close(); $script:hdIn = $null; [void]$script:hdP.WaitForExit(20000) } }
  # FAKELOCK_PROMOHD=<file.mov>: the notch windows (and the lock screen's island) re-rendered at high res (alpha, 30 fps,
  # wall-clock timed) piped to ffmpeg, so the promo close-ups are sharp instead of an upscaled screen recording.
  # FAKELOCK_PROMOHDBOX="w,h,scale" = DIP box at the top centre (default 480,120,4)
  if ($env:FAKELOCK_PROMOHD) {
    $bxs = if ($env:FAKELOCK_PROMOHDBOX) { $env:FAKELOCK_PROMOHDBOX -split ',' } else { @(480, 120, 4) }
    $script:hdW = [int]$bxs[0]; $script:hdH = [int]$bxs[1]; $script:hdS = [int]$bxs[2]; $script:hdX = ($W - $script:hdW) / 2
    $hpw = $script:hdW * $script:hdS; $hph = $script:hdH * $script:hdS   # not $pw: that is the password box
    # the island is drawn at its offset in the lock window: render it alone into a canvas that reaches the box, then crop
    $script:hdIslRtb = New-Object Windows.Media.Imaging.RenderTargetBitmap ([int](($script:hdX + $script:hdW) * $script:hdS)), $hph, (96 * $script:hdS), (96 * $script:hdS), ([Windows.Media.PixelFormats]::Pbgra32)
    $script:hdIslCrop = New-Object Windows.Int32Rect ([int]($script:hdX * $script:hdS)), 0, $hpw, $hph
    $psi = New-Object Diagnostics.ProcessStartInfo 'ffmpeg', "-y -v error -f rawvideo -pix_fmt bgra -s ${hpw}x${hph} -r 30 -i - -c:v utvideo -pred left `"$env:FAKELOCK_PROMOHD`""   # utvideo keeps up at big sizes (qtrle blocked the UI thread)
    $psi.UseShellExecute = $false; $psi.RedirectStandardInput = $true; $psi.CreateNoWindow = $true
    $script:hdP = [Diagnostics.Process]::Start($psi); $script:hdIn = $script:hdP.StandardInput.BaseStream
    $script:hdBuf = New-Object byte[] ($hpw * $hph * 4); $script:hdStride = $hpw * 4; $script:hdT0 = $null; $script:hdN = 0
    $script:hdRtb = New-Object Windows.Media.Imaging.RenderTargetBitmap $hpw, $hph, (96 * $script:hdS), (96 * $script:hdS), ([Windows.Media.PixelFormats]::Pbgra32)
    [Windows.Media.CompositionTarget]::add_Rendering({
      if (-not $script:hdIn) { return }
      $now = [Diagnostics.Stopwatch]::GetTimestamp()
      if (-not $script:hdT0) { $script:hdT0 = $now; Write-Log ("promo: hd start {0:HH:mm:ss.fff}" -f (Get-Date)) }
      $want = [int][math]::Floor(($now - $script:hdT0) / [Diagnostics.Stopwatch]::Frequency * 30)
      if ($want -lt $script:hdN) { return }
      $dv = New-Object Windows.Media.DrawingVisual; $dc = $dv.RenderOpen()
      if ($win.IsVisible) {
        $script:hdIslRtb.Clear(); $script:hdIslRtb.Render($isl)
        $dc.PushOpacity($win.Opacity); $dc.DrawImage((New-Object Windows.Media.Imaging.CroppedBitmap $script:hdIslRtb, $script:hdIslCrop), (New-Object Windows.Rect 0, 0, $script:hdW, $script:hdH)); $dc.Pop()
      }
      foreach ($w in @($actWin, $recWin)) {   # screen z-order: the recording pill sits over the notch
        $c = $w.Content; if (-not $w.IsVisible -or -not $c -or $c.ActualWidth -lt 1) { continue }
        # render each window itself (brushes drop the pill's spring stretch / go stale), then place it in the frame
        $ww = [int]($w.ActualWidth * $script:hdS); $wh = [int]($w.ActualHeight * $script:hdS); $key = "hdWin$($w.GetHashCode())"
        $wr = Get-Variable -Scope Script -Name $key -ValueOnly -ErrorAction SilentlyContinue
        if (-not $wr -or $wr.PixelWidth -ne $ww -or $wr.PixelHeight -ne $wh) { $wr = New-Object Windows.Media.Imaging.RenderTargetBitmap $ww, $wh, (96 * $script:hdS), (96 * $script:hdS), ([Windows.Media.PixelFormats]::Pbgra32); Set-Variable -Scope Script -Name $key -Value $wr }
        $wr.Clear(); $wr.Render($w)
        $dc.PushOpacity($w.Opacity); $dc.DrawImage($wr, (New-Object Windows.Rect ($w.Left - $script:hdX), $w.Top, $w.ActualWidth, $w.ActualHeight)); $dc.Pop()
      }
      $dc.Close(); $script:hdRtb.Clear(); $script:hdRtb.Render($dv); $script:hdRtb.CopyPixels($script:hdBuf, $script:hdStride, 0)
      while ($script:hdN -le $want) { $script:hdIn.Write($script:hdBuf, 0, $script:hdBuf.Length); $script:hdN++ }   # repeat a frame if rendering fell behind
    })
  }
# demo: FAKELOCK_PROMOTEST2=1 the notch states PROMOTEST doesn't cover (volume, brightness, copies,
# notification, Claude Code agent, download), for the promo; logs "promo2: <step>"
if ($env:FAKELOCK_PROMOTEST2) {
  Enter-Quiet
  $script:p2N = 0
  $p2 = New-Object Windows.Threading.DispatcherTimer ([Windows.Threading.DispatcherPriority]::Normal); $p2.Interval = [TimeSpan]::FromMilliseconds(500)
  $p2.Add_Tick({ $script:p2N++
    $L = { param($s) Write-Log "promo2: $s" }; $sf = Join-Path $agentDir 'claude.state'
    try {
      switch ($script:p2N) {
        8 { & $L 'unlock'; Unlock }
        14 { & $L 'volume'; Show-Level 'volume' ([string][char]0xE767) 0.62 }  20 { & $L 'brightness'; Show-Level 'brightness' ([string][char]0xE706) 0.8 }
        26 { & $L 'copied-file'; Show-Copied 'file' }  32 { & $L 'screenshot'; Show-Copied 'screenshot' }
        46 { & $L 'notif'; Show-NotifBall (Get-AppIcon 'chrome.exe') }
        58 { & $L 'agent-working'; Set-Content $sf 'working' }  70 { & $L 'agent-approval'; Set-Content $sf 'approval' }
        80 { & $L 'agent-working2'; Set-Content $sf 'working' }  88 { & $L 'agent-done'; Set-Content $sf 'done' }
        98 { & $L 'agent-usage'; Set-Content (Join-Path $agentDir 'claude-usage.json') '{"cost":{"total_cost_usd":0.42},"context_window":{"used_percentage":63}}'; Show-AgentUsage }
        110 { & $L 'download'; Remove-Item $sf -ErrorAction SilentlyContinue; $script:p2F = Join-Path $dlDir 'fakelock-demo.zip.crdownload'; $script:p2S = [IO.File]::Create($script:p2F) }
        { $_ -ge 111 -and $_ -le 124 } { if ($script:p2S) { $script:p2S.Write((New-Object byte[] (6MB)), 0, 6MB); $script:p2S.Flush() } }
        126 { & $L 'download-done'; $script:p2S.Close(); $script:p2S = $null; Move-Item $script:p2F (Join-Path $dlDir 'fakelock-demo.zip') -Force }
        138 { Remove-Item (Join-Path $dlDir 'fakelock-demo.zip'), (Join-Path $agentDir 'claude-usage.json') -ErrorAction SilentlyContinue; & $L 'end'; Stop-PromoHD; [Environment]::Exit(0) }
      }
    } catch { Write-Log "promo2 error at $($script:p2N): $_" }
  })
  $p2.Start()
}
# self-test: FAKELOCK_BALLTEST=1 (+ FAKELOCK_QSLOG) the liquid side ball: Quick Share takes the centre so music buds
# off as a ball, music stops (ball travels back and merges), music again (buds off again), Quick Share completes
if ($env:FAKELOCK_BALLTEST) {
  Enter-Quiet
  $script:btN = 0
  $bt = New-Object Windows.Threading.DispatcherTimer ([Windows.Threading.DispatcherPriority]::Normal); $bt.Interval = [TimeSpan]::FromMilliseconds(500)
  $bt.Add_Tick({ $script:btN++
    $qs = { param($st, $pc) Add-Content $env:FAKELOCK_QSLOG "I1201 OnTransferUpdate: TransferMetadata<usage: Sharing, status: $st, is_final_status: 0, is_self_share: 0, progress: $pc, is_original: 0, transferred_bytes: 0>, destination_directory=D:\" }
    switch ($script:btN) {
      4 { Unlock }
      12 { Write-Log 'balltest: music'; $mdPoll.Stop(); $script:mdIcon = New-IconImage ([string][char]0xE8D6) '#FFFFFF'; $script:mdTitle = 'Midnight Drive'; $script:mdArtist = 'FakeLock Demo'; $script:mdPlaying = $true; Refresh-Ongoing }
      16 { Write-Log 'balltest: quickshare'; & $qs 'kConnecting' '0.00' }
      { $_ -ge 17 -and $_ -le 48 } { & $qs 'kInProgress' ('{0:F2}' -f (($script:btN - 17) * 3)) }
      19 { Write-Log 'balltest: music centre (Quick Share buds off)'; Select-Ongoing 'media' 1 }
      28 { Write-Log 'balltest: music stops (ball merges)'; $script:mdPlaying = $false; Refresh-Ongoing }
      36 { Write-Log 'balltest: music again (buds off)'; $script:mdPlaying = $true; Refresh-Ongoing }
      50 { Write-Log 'balltest: qs complete'; & $qs 'kComplete' '100.00' }
      60 { Write-Log 'balltest: end'; Stop-PromoHD; [Environment]::Exit(0) }
    } })
  $bt.Start()
}
# self-test: FAKELOCK_INPUTTEST=1 the input indicator without touching the real keyboard: English, Pinyin, Pinyin's
# English mode while still open (glyph roll), back to English after it closed
if ($env:FAKELOCK_INPUTTEST) {
  Enter-Quiet
  $script:itN = 0
  $it = New-Object Windows.Threading.DispatcherTimer ([Windows.Threading.DispatcherPriority]::Normal); $it.Interval = [TimeSpan]::FromMilliseconds(500)
  $it.Add_Tick({ $script:itN++
    switch ($script:itN) {
      8 { Unlock }
      14 { Write-Log 'inputtest: pinyin'; Show-Input (Get-InputInfo 0x0804 1) }
      16 { Write-Log 'inputtest: english mode (roll)'; Show-Input (Get-InputInfo 0x0804 0) }
      18 { Write-Log 'inputtest: pinyin (roll)'; Show-Input (Get-InputInfo 0x0804 1) }
      26 { Write-Log 'inputtest: english'; Show-Input (Get-InputInfo 0x0409 -1) }
      34 { Write-Log 'inputtest: end'; Stop-PromoHD; [Environment]::Exit(0) }
    } })
  $it.Start()
}
# demo: FAKELOCK_PROMOTEST3=1 (+ FAKELOCK_QSLOG) the promo v3 story at a relaxed pace, every animation left to finish;
# logs "promo3: <step>". Music plays throughout the first half so flashes interrupt it (music steps aside as a ball).
if ($env:FAKELOCK_PROMOTEST3) {
  Enter-Quiet; $mdPoll.Stop()
  # a cover for the demo song: drawn here (gradient + soft discs), no outside artwork
  $dv = New-Object Windows.Media.DrawingVisual; $dc = $dv.RenderOpen()
  $lg = New-Object Windows.Media.LinearGradientBrush ([Windows.Media.Color]::FromRgb(255, 94, 98)), ([Windows.Media.Color]::FromRgb(98, 54, 255)), 45
  $dc.DrawRectangle($lg, $null, (New-Object Windows.Rect 0, 0, 256, 256))
  $dc.DrawEllipse((New-Brush '#55FFC371'), $null, (New-Object Windows.Point 70, 190), 120, 120)
  $dc.DrawEllipse((New-Brush '#4400E5FF'), $null, (New-Object Windows.Point 210, 60), 90, 90)
  $dc.DrawEllipse((New-Brush '#EEFFFFFF'), $null, (New-Object Windows.Point 128, 128), 16, 16); $dc.Close()
  $cvr = New-Object Windows.Media.Imaging.RenderTargetBitmap 256, 256, 96, 96, ([Windows.Media.PixelFormats]::Pbgra32); $cvr.Render($dv); $cvr.Freeze()
  $script:p3N = 0
  $p3 = New-Object Windows.Threading.DispatcherTimer ([Windows.Threading.DispatcherPriority]::Normal); $p3.Interval = [TimeSpan]::FromMilliseconds(500)
  $p3.Add_Tick({ $script:p3N++; $n = $script:p3N
    $qs = { param($st, $pc) Add-Content $env:FAKELOCK_QSLOG "I1202 OnTransferUpdate: TransferMetadata<usage: Sharing, status: $st, is_final_status: 0, is_self_share: 0, progress: $pc, is_original: 0, transferred_bytes: 0>, destination_directory=D:\" }
    $pm = { param($m) [void](New-Event -SourceIdentifier FakeLockPowerMode -MessageData $m) }
    $L = { param($s) Write-Log "promo3: $s" }
    try {
      switch ($n) {
        8 { & $L 'unlock'; Unlock }
        14 { & $L 'music'; $script:mdCover = $cvr; $script:mdIcon = $cvr; $script:mdTitle = 'Midnight Drive'; $script:mdArtist = 'Neon Coast'
             $script:mdEnd = 215; $script:mdPos = 41; $script:mdPosAt = Get-Date; $script:mdPlaying = $true; Refresh-Ongoing }
        22 { & $L 'volume'; Show-Level 'volume' ([string][char]0xE767) 0.62 }  23 { Show-Level 'volume' ([string][char]0xE767) 0.7 }  24 { Show-Level 'volume' ([string][char]0xE767) 0.78 }
        32 { & $L 'input'; Show-Input (Get-InputInfo 0x0804 1) }  36 { Show-Input (Get-InputInfo 0x0409 -1) }
        44 { & $L 'power-over-music'; & $pm 3 }
        54 { & $L 'player'; Show-MediaPlayer }  70 { & $L 'player-close'; Show-Media $script:mdIcon }
        76 { & $L 'quickshare'; & $qs 'kConnecting' '0.00' }
        { $_ -ge 78 -and $_ -le 110 } { & $qs 'kInProgress' ('{0:F2}' -f (($n - 78) * 3.1)) }
        82 { & $L 'qs-centre'; Select-Ongoing 'prog' 1 }  88 { & $L 'qs-detail'; Show-ProgressDetail }
        112 { & $L 'qs-complete'; & $qs 'kComplete' '100.00' }
        124 { & $L 'music-stop'; $script:mdPlaying = $false; Refresh-Ongoing }
        130 { & $L 'lang'; Show-Input (Get-InputInfo 0x0804 1) }  134 { Show-Input (Get-InputInfo 0x0804 0) }  137 { Show-Input (Get-InputInfo 0x0804 1) }
        146 { & $L 'lang-en'; Show-Input (Get-InputInfo 0x0409 -1) }
        154 { & $L 'quiet'; & $pm 1 }  160 { & $L 'balance'; & $pm 2 }  166 { & $L 'performance'; & $pm 3 }  172 { & $L 'custom'; & $pm 255 }
        180 { & $L 'rec'; Start-Rec }  186 { & $L 'mic'; $script:privMic = $true; Update-PrivDot }  192 { & $L 'cam'; $script:privCam = $true; Update-PrivDot }
        200 { $script:privCam = $false; $script:privMic = $false; Update-PrivDot }  204 { & $L 'rec-stop'; Stop-Rec }
        214 { & $L 'end'; Stop-PromoHD; [Environment]::Exit(0) }
      }
    } catch { Write-Log "promo3 error at ${n}: $_" }
  })
  $p3.Start()
}
# demo: FAKELOCK_LOCKDEMO=1 the lock screen story without the camera, for the promo (logs "lockdemo: <step>"):
# Face ID scan fails, scan again and unlock, Win+L, Face ID setup (ticks fill, done), Face ID unlock, Win+L, password unlock
if ($env:FAKELOCK_LOCKDEMO) {
  Enter-Quiet
  $script:ldN = 0
  $ld = New-Object Windows.Threading.DispatcherTimer ([Windows.Threading.DispatcherPriority]::Normal); $ld.Interval = [TimeSpan]::FromMilliseconds(100)
  $ld.Add_Tick({ $script:ldN++
    $L = { param($s) Write-Log "lockdemo: $s" }
    try {
      switch ($script:ldN) {
        20 { & $L 'scan'; $script:cardOpen = $true; Open-Card }  35 { Show-Face }  48 { & $L 'fail'; Show-CardFail 'test' }
        80 { & $L 'scan2'; $script:cardOpen = $true; Open-Card }  92 { Show-Face }  104 { & $L 'match'; Show-CardSuccess }  116 { & $L 'unlock'; if ($env:FAKELOCK_FRAMELOG) { $script:frT = New-Object System.Collections.Generic.List[double]; $script:frSw = [Diagnostics.Stopwatch]::StartNew()
                [Windows.Media.CompositionTarget]::add_Rendering([EventHandler]{ if ($null -ne $script:frT -and $script:frSw.ElapsedMilliseconds -lt 1500) { $script:frT.Add($script:frSw.Elapsed.TotalMilliseconds) } }) }
              Unlock -Face -Swipe }
        125 { if ($null -ne $script:frT) { $t = @($script:frT); $dd = for ($i = 1; $i -lt $t.Count; $i++) { [int]($t[$i] - $t[$i-1]) }; Write-Log ("lockdemo: frames {0} in 1.5 s, gaps(ms) {1}" -f $t.Count, ($dd -join ' ')) } }
        170 { & $L 'winl'; Show-Lock }
        210 { & $L 'setup'; Reset-Card; Build-Ticks; (& $f Enroll).Visibility = 'Visible'; (& $f Enroll).Opacity = 1; (& $f IslandLock).Opacity = 0
              $isl.BeginAnimation([Windows.FrameworkElement]::WidthProperty, (New-Anim $islW $enW 1)); $isl.BeginAnimation([Windows.FrameworkElement]::HeightProperty, (New-Anim $islH $enH 1)) }
        216 { Update-Ticks 1 }  222 { Update-Ticks 3 }  228 { Update-Ticks 7 }  234 { Update-Ticks 15 }
        240 { & $L 'setup-done'; Finish-Enroll $true }
        330 { & $L 'scan3'; $script:cardOpen = $true; Open-Card }  340 { Show-Face }  350 { Show-CardSuccess }  362 { & $L 'unlock2'; Unlock -Face -Swipe }
        410 { & $L 'winl2'; Show-Lock }
        { $_ -ge 436 -and $_ -le 446 -and $_ % 2 -eq 0 } { if ($pw -is [Windows.Controls.PasswordBox]) { $pw.Password += 'x' } }
        452 { & $L 'pw-unlock'; Unlock }
        505 { & $L 'end'; Stop-PromoHD; [Environment]::Exit(0) }
      }
    } catch { Write-Log "lockdemo error at $($script:ldN): $_" }
  })
  $ld.Start()
}
# self-test: FAKELOCK_PMTEST=1 Fn+Q modes through the real event queue: Quiet, Balance, Performance, Custom, then a quick double press
if ($env:FAKELOCK_PMTEST) {
  $script:pmN = 0
  $pmx = New-Object Windows.Threading.DispatcherTimer; $pmx.Interval = [TimeSpan]::FromMilliseconds(500)
  $pmx.Add_Tick({ $script:pmN++
    $send = { param($m) [void](New-Event -SourceIdentifier FakeLockPowerMode -MessageData $m) }
    switch ($script:pmN) { 2 { Unlock } 6 { & $send 1 } 12 { & $send 2 } 18 { & $send 3 } 24 { & $send 255 } 30 { & $send 1 } 31 { & $send 2 } 40 { Write-Log 'pm-test: end'; [Environment]::Exit(0) } } })
  $pmx.Start()
}
# self-test: FAKELOCK_FNTEST=<folder> Fn+R (one real refresh step, put back at the end), then keyboard light presets 1 and 6; frames saved
if ($env:FAKELOCK_FNTEST) {
  $script:fnHz0 = [Disp]::Current; $script:fnN = 0
  function Save-Fn($name) { Write-Log "fn-test: $name body=$([math]::Round($actBody.Opacity,2))/$($actBody.Children.Count) kind=$($script:actKind) open=$($script:actOpen) lock=$($win.IsVisible) fs=$($script:fsHidden)"
    $rtb = New-Object Windows.Media.Imaging.RenderTargetBitmap ([int]$actWin.ActualWidth), ([int]$actWin.ActualHeight), 96, 96, 'Pbgra32'
    $dv = New-Object Windows.Media.DrawingVisual; $dc = $dv.RenderOpen(); $dc.DrawRectangle((New-Brush '#2A6F7A'), $null, (New-Object Windows.Rect 0, 0, $actWin.ActualWidth, $actWin.ActualHeight))
    $dc.DrawRectangle((New-Object Windows.Media.VisualBrush $actWin.Content), $null, (New-Object Windows.Rect 0, 0, $actWin.ActualWidth, $actWin.ActualHeight)); $dc.Close()
    $rtb.Render($dv); $enc = New-Object Windows.Media.Imaging.PngBitmapEncoder; $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($rtb))
    $fs = [IO.File]::Create((Join-Path $env:FAKELOCK_FNTEST "$name.png")); $enc.Save($fs); $fs.Close()
  }
  $fnx = New-Object Windows.Threading.DispatcherTimer; $fnx.Interval = [TimeSpan]::FromMilliseconds(100)
  $fnx.Add_Tick({ $script:fnN++; $n = $script:fnN; $send = { param($m) [void](New-Event -SourceIdentifier FakeLockFnKey -MessageData $m) }
    switch ($n) { 5 { Unlock } 30 { Show-AgentDone 'claude' } 60 { Show-Caps $true } 76 { $fnx.Interval = [TimeSpan]::FromMilliseconds(40) } 110 { $fnx.Interval = [TimeSpan]::FromMilliseconds(100) }
      140 { Write-Log 'fn-test: end'; [Environment]::Exit(0) } }
    if ($n -ge 70 -and $n -le 108) { Save-Fn ('f{0:d3}' -f $n) } })
  $fnx.Start()
}
# self-test: FAKELOCK_PRIVTEST=1 recording with the mic dot, then camera, then off
if ($env:FAKELOCK_PRIVTEST) {
  $privT.Stop(); $script:pvN = 0
  $pv = New-Object Windows.Threading.DispatcherTimer; $pv.Interval = [TimeSpan]::FromMilliseconds(500)
  $pv.Add_Tick({ $script:pvN++
    switch ($script:pvN) {
      2 { Unlock } 8 { Start-Rec } 12 { $script:privMic = $true; Update-PrivDot } 18 { $script:privCam = $true; Update-PrivDot }
      24 { $script:privCam = $false; $script:privMic = $false; Update-PrivDot } 28 { Stop-Rec } 36 { Write-Log 'priv-test: end'; [Environment]::Exit(0) }
    } })
  $pv.Start()
}
# self-test: FAKELOCK_SWIPETEST=1 recording + Claude working + music, then swipe through them
if ($env:FAKELOCK_SWIPETEST) {
  $script:swN = 0
  $sw = New-Object Windows.Threading.DispatcherTimer; $sw.Interval = [TimeSpan]::FromMilliseconds(500)
  $sw.Add_Tick({
    $script:swN++; $sf = Join-Path $agentDir 'claude.state'
    switch ($script:swN) {
      2 { Unlock }
      8 { $mdPoll.Stop(); $script:mdIcon = Get-AppIcon 'explorer.exe'; $script:mdPlaying = $true; Write-Log 'swipe-test: music'; Refresh-Ongoing }
      12 { Write-Log 'swipe-test: rec'; Start-Rec }
      18 { Write-Log 'swipe-test: claude working'; Set-Content $sf 'working' }
      24 { Write-Log 'swipe-test: wheel 1'; Step-Ongoing 1 }
      30 { Write-Log 'swipe-test: wheel 2'; Step-Ongoing 1 }
      36 { Write-Log 'swipe-test: wheel 3'; Step-Ongoing 1 }
      42 { Write-Log 'swipe-test: caps flash'; Show-Caps $true }
      50 { Write-Log 'swipe-test: click red ball'; Select-Ongoing 'rec' -1 }
      58 { Write-Log 'swipe-test: stop'; Set-Content $sf 'done'; Stop-Rec }
      70 { Remove-Item $sf -ErrorAction SilentlyContinue; Write-Log 'swipe-test: end'; [Environment]::Exit(0) }
    }
  })
  $sw.Start()
}
# self-test: FAKELOCK_AITEST=1 Claude Code working -> approval -> working -> done, with music, then usage
if ($env:FAKELOCK_AITEST) {
  $script:aiN = 0
  $ai = New-Object Windows.Threading.DispatcherTimer; $ai.Interval = [TimeSpan]::FromMilliseconds(500)
  $ai.Add_Tick({
    $script:aiN++; $sf = Join-Path $agentDir 'claude.state'
    switch ($script:aiN) {
      2 { Unlock }
      8 { Write-Log 'ai-test: buds'; Show-Buds $true 81 }
      14 { Write-Log 'ai-test: working'; Set-Content $sf 'working' }
      20 { if (Test-Path $env:FAKELOCK_AITEST -PathType Container) {   # FAKELOCK_AITEST=<folder>: save the pill, then click it
             $rtb = New-Object Windows.Media.Imaging.RenderTargetBitmap ([int]$actWin.ActualWidth), ([int]$actWin.ActualHeight), 96, 96, 'Pbgra32'; $rtb.Render($actWin.Content)
             $enc = New-Object Windows.Media.Imaging.PngBitmapEncoder; $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($rtb))
             $fs = [IO.File]::Create((Join-Path $env:FAKELOCK_AITEST 'work.png')); $enc.Save($fs); $fs.Close()
             Write-Log "ai-test: pill $([int]$actPill.ActualWidth) px wide, click opens: $(Open-ActivitySource)" } }
      22 { Write-Log "ai-test: front app after click: $([WinWindow]::FgProcess())" }
      24 { Write-Log 'ai-test: approval'; Set-Content $sf 'approval' }
      32 { Write-Log 'ai-test: working again'; Set-Content $sf 'working' }
      38 { Write-Log 'ai-test: flash over AI'; Show-Caps $true }
      48 { Write-Log 'ai-test: done'; Set-Content $sf 'done' }
      58 { Write-Log 'ai-test: usage'; Set-Content (Join-Path $agentDir 'claude-usage.json') '{"cost":{"total_cost_usd":0.42},"context_window":{"used_percentage":63}}'; Show-AgentUsage }
      68 { Remove-Item $sf, (Join-Path $agentDir 'claude-usage.json') -ErrorAction SilentlyContinue; Write-Log 'ai-test: done all'; [Environment]::Exit(0) }
    }
  })
  $ai.Start()
}
# self-test: FAKELOCK_NOTCHTEST=1 recording + lock/unlock notch flow (camera off): unlock, record, Win+L,
# Face ID card, Face ID unlock, Win+L, password unlock, stop, exit. Record the screen top to check it.
if ($env:FAKELOCK_NOTCHTEST) {
  $script:ntN = 0
  $nt = New-Object Windows.Threading.DispatcherTimer; $nt.Interval = [TimeSpan]::FromMilliseconds(250)
  $nt.Add_Tick({
    $script:ntN++
    switch ($script:ntN) {
      2 { Write-Log 'notch-test: unlock'; Unlock }
      10 { Write-Log 'notch-test: start rec'; Start-Rec }
      22 { Write-Log 'notch-test: Win+L'; Show-Lock }
      34 { Write-Log 'notch-test: card'; $script:cardOpen = $true; Open-Card }
      42 { Show-CardSuccess }
      46 { Write-Log 'notch-test: face unlock'; Unlock -Face -Swipe }
      70 { Write-Log 'notch-test: Win+L 2'; Show-Lock }
      82 { Write-Log 'notch-test: password unlock'; Unlock }
      104 { Write-Log 'notch-test: stop rec'; Stop-Rec }
      124 { Write-Log 'notch-test: done'; [Environment]::Exit(0) }
    }
  })
  $nt.Start()
}
# self-test: FAKELOCK_FACETEST=<folder> plays the Face ID card states without the camera, saves notch snapshots there
# self-test: FAKELOCK_CLEANTEST=<folder> early space -> clean scan -> face seen -> no match -> password back (no camera)
if ($env:FAKELOCK_CLEANTEST) {
  $script:ctN = 0
  function Save-Win($name) {
    $c = $win.Content; $w = [int]($c.ActualWidth / 2); $h = [int]($c.ActualHeight / 2)
    $rtb = New-Object Windows.Media.Imaging.RenderTargetBitmap $w, $h, 48, 48, 'Pbgra32'; $rtb.Render($c)
    $enc = New-Object Windows.Media.Imaging.PngBitmapEncoder; $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($rtb))
    $fs = [IO.File]::Create((Join-Path $env:FAKELOCK_CLEANTEST "$name.png")); $enc.Save($fs); $fs.Close()
  }
  $ct = New-Object Windows.Threading.DispatcherTimer; $ct.Interval = [TimeSpan]::FromMilliseconds(100)
  $ct.Add_Tick({ $script:ctN++
    try { switch ($script:ctN) {
      15 { Save-Win 'a-lock' }
      16 { $script:faceUi = 'looking'; $script:cardOpen = $true; Open-Card; Enter-Clean }
      26 { Save-Win 'b-clean' }  27 { Show-Face }  34 { Save-Win 'c-face-scanning' }
      35 { $script:faceUi = 'failed'; Show-CardFail 'test'; Fail-Clean }  38 { Save-Win 'd-fail-shake' }  56 { Save-Win 'e-password-back' }
      58 { Write-Log "clean-test: end clean=$($script:clean)"; [Environment]::Exit(0) }
    } } catch { Write-Log "clean-test: $_"; [Environment]::Exit(1) } })
  $ct.Start()
}
if ($env:FAKELOCK_FACETEST) {
  $script:ftN = 0
  function Save-Isl($name) {
    $rtb = New-Object Windows.Media.Imaging.RenderTargetBitmap ([int]$isl.ActualWidth + 2), ([int]$isl.ActualHeight + 2), 96, 96, 'Pbgra32'
    $dv = New-Object Windows.Media.DrawingVisual; $dc = $dv.RenderOpen(); $dc.DrawRectangle((New-Object Windows.Media.VisualBrush $isl), $null, (New-Object Windows.Rect 1, 1, $isl.ActualWidth, $isl.ActualHeight)); $dc.Close()
    $rtb.Render($dv); $enc = New-Object Windows.Media.Imaging.PngBitmapEncoder; $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($rtb))
    $fs = [IO.File]::Create((Join-Path $env:FAKELOCK_FACETEST "$name.png")); $enc.Save($fs); $fs.Close()
  }
  $ft = New-Object Windows.Threading.DispatcherTimer; $ft.Interval = [TimeSpan]::FromMilliseconds(100)
  $ft.Add_Tick({
    $script:ftN++
    try {
      switch ($script:ftN) {
        10 { $script:cardOpen = $true; Open-Card }  18 { Save-Isl 'a-scanning' }  22 { Close-Card }  26 { Save-Isl 'b-shrinking' }
        35 { Open-Card }  42 { Show-Face }  48 { Save-Isl 'c-face' }  50 { Show-CardFail 'test' }  53 { Save-Isl 'd-fail-shake' }
        70 { Open-Card }  76 { Show-Face }  86 { Show-CardSuccess; Unlock -Face -Swipe }   # match: 1 s scan, then tick and open at once (Face-Poll state 3)
        150 { Write-Log "face-test: done, faceOk=$faceOk"; [Environment]::Exit(0) }      }
      if ($script:ftN -ge 80 -and $script:ftN -le 120 -and $script:ftN % 2 -eq 0) { Save-Isl ('u{0:d3}' -f $script:ftN) }
    } catch { Write-Log "face-test error at $($script:ftN): $_"; [Environment]::Exit(1) }
  })
  $ft.Start()
}
# self-test: FAKELOCK_ENROLLTEST=<folder> opens Face ID setup for ~8 s, saves snapshots, exits (back up face.dat first!)
if ($env:FAKELOCK_ENROLLTEST) {
  $script:etN = 0
  $et = New-Object Windows.Threading.DispatcherTimer; $et.Interval = [TimeSpan]::FromMilliseconds(100)
  $et.Add_Tick({
    $script:etN++
    try {
      if ($script:etN -eq 15) { Start-Enroll }
      if ($script:etN -in 22, 45, 80) {
        $rtb = New-Object Windows.Media.Imaging.RenderTargetBitmap ([int]$isl.ActualWidth + 2), ([int]$isl.ActualHeight + 2), 96, 96, 'Pbgra32'
        $dv = New-Object Windows.Media.DrawingVisual; $dc = $dv.RenderOpen(); $dc.DrawRectangle((New-Object Windows.Media.VisualBrush $isl), $null, (New-Object Windows.Rect 1, 1, $isl.ActualWidth, $isl.ActualHeight)); $dc.Close()
        $rtb.Render($dv); $enc = New-Object Windows.Media.Imaging.PngBitmapEncoder; $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($rtb))
        $fs = [IO.File]::Create((Join-Path $env:FAKELOCK_ENROLLTEST "enroll-$($script:etN).png")); $enc.Save($fs); $fs.Close()
      }
      if ($script:etN -eq 90) { Write-Log "enroll-test: state $([FaceCam]::State) centre $([FaceCam]::CenterDone) dirs $([FaceCam]::Dirs) frames $([FaceCam]::Frames) err '$([FaceCam]::Error)'"; [FaceCam]::Stop(); [Environment]::Exit(0) }
    } catch { Write-Log "enroll-test error: $_"; [Environment]::Exit(1) }
  })
  $et.Start()
}# self-test: FAKELOCK_DONETEST=<folder> shows the setup card and plays the "set up" finish (no camera)
if ($env:FAKELOCK_DONETEST) {
  $script:dtN = 0
  $dt = New-Object Windows.Threading.DispatcherTimer; $dt.Interval = [TimeSpan]::FromMilliseconds(100)
  $dt.Add_Tick({
    $script:dtN++
    try {
      if ($script:dtN -eq 10) { Reset-Card; Build-Ticks; (& $f Enroll).Visibility = 'Visible'; (& $f Enroll).Opacity = 1; (& $f IslandLock).Opacity = 0
        $isl.BeginAnimation([Windows.FrameworkElement]::WidthProperty, (New-Anim $islW $enW 1)); $isl.BeginAnimation([Windows.FrameworkElement]::HeightProperty, (New-Anim $islH $enH 1)) }
      if ($script:dtN -eq 15) { Update-Ticks 7 }
      if ($script:dtN -eq 20) { Finish-Enroll $true }
      if ($script:dtN -in 23, 28, 33, 36, 46, 49) {
        $rtb = New-Object Windows.Media.Imaging.RenderTargetBitmap ([int]$isl.ActualWidth + 2), ([int]$isl.ActualHeight + 2), 96, 96, 'Pbgra32'
        $dv = New-Object Windows.Media.DrawingVisual; $dc = $dv.RenderOpen(); $dc.DrawRectangle((New-Object Windows.Media.VisualBrush $isl), $null, (New-Object Windows.Rect 1, 1, $isl.ActualWidth, $isl.ActualHeight)); $dc.Close()
        $rtb.Render($dv); $enc = New-Object Windows.Media.Imaging.PngBitmapEncoder; $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($rtb))
        $fs = [IO.File]::Create((Join-Path $env:FAKELOCK_DONETEST ("done-{0:00}.png" -f $script:dtN))); $enc.Save($fs); $fs.Close()
      }
      if ($script:dtN -eq 60) { Write-Log 'done-test: ok'; [Environment]::Exit(0) }
    } catch { Write-Log "done-test error: $_"; [Environment]::Exit(1) }
  })
  $dt.Start()
}
# self-test: FAKELOCK_NOTIFTEST=<folder> notification pill when idle, ball beside music, VPN shield; frames saved
if ($env:FAKELOCK_NOTIFTEST) {
  function Save-NT($name) {
    $rtb = New-Object Windows.Media.Imaging.RenderTargetBitmap ([int]$actWin.ActualWidth), ([int]$actWin.ActualHeight), 96, 96, 'Pbgra32'
    $dv = New-Object Windows.Media.DrawingVisual; $dc = $dv.RenderOpen(); $dc.DrawRectangle((New-Brush '#2A6F7A'), $null, (New-Object Windows.Rect 0, 0, $actWin.ActualWidth, $actWin.ActualHeight))
    $dc.DrawRectangle((New-Object Windows.Media.VisualBrush $actWin.Content), $null, (New-Object Windows.Rect 0, 0, $actWin.ActualWidth, $actWin.ActualHeight)); $dc.Close()
    $rtb.Render($dv); $enc = New-Object Windows.Media.Imaging.PngBitmapEncoder; $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($rtb))
    $fs = [IO.File]::Create((Join-Path $env:FAKELOCK_NOTIFTEST "$name.png")); $enc.Save($fs); $fs.Close()
  }
  $script:ntN = 0; $nt = New-Object Windows.Threading.DispatcherTimer; $nt.Interval = [TimeSpan]::FromMilliseconds(50)
  $nt.Add_Tick({ if ($win.IsVisible) { $script:ntW++; if ($script:ntW % 60 -eq 0) { Unlock }; return }   # count only once unlocked
    $script:ntN++; $n = $script:ntN
    if ($n -eq 160) { $script:nApp = 'WhatsApp'; $script:nText = 'x'; Show-NotifBall $script:storeIcon }
    if ($n -ge 160 -and $n -le 176 -and $n % 4 -eq 0) { Save-NT ('a{0:d2}' -f $n) }
    if ($n -eq 180) { Write-Log "notiftest: kind=$($script:actKind) w=$([int]$actPill.ActualWidth) ball=$($script:nOn)" }
    if ($n -eq 225) { $im = Get-AgentImage 'claude'; if (-not $im) { $im = Get-AppIcon 'chrome.exe' }; Show-NotifBall $im -Persist }
    if ($n -eq 237) { Save-NT 'c-ball'; $script:nPersist = $null; Hide-NotifBall }
    if ($n -eq 240) { $script:vpnOn = $true; Update-VpnMark }
    if ($n -eq 241) { Save-NT 'b-vpn'; Write-Log "notiftest: vpn=$($vpnMark.Visibility)" }
    if ($n -eq 252) { $script:vpnOn = $false; Update-VpnMark; [Environment]::Exit(0) }
  })
  $nt.Start()
}
# self-test: FAKELOCK_DROPTEST=<folder> the drop zone opens, then a drop morphs to "Sharing" (no real send); frames saved
if ($env:FAKELOCK_DROPTEST) {
  function Save-Act($name) {
    $rtb = New-Object Windows.Media.Imaging.RenderTargetBitmap ([int]$actWin.ActualWidth), ([int]$actWin.ActualHeight), 96, 96, 'Pbgra32'
    $dv = New-Object Windows.Media.DrawingVisual; $dc = $dv.RenderOpen(); $dc.DrawRectangle((New-Brush '#2A6F7A'), $null, (New-Object Windows.Rect 0, 0, $actWin.ActualWidth, $actWin.ActualHeight))
    $dc.DrawRectangle((New-Object Windows.Media.VisualBrush $actWin.Content), $null, (New-Object Windows.Rect 0, 0, $actWin.ActualWidth, $actWin.ActualHeight)); $dc.Close()
    $rtb.Render($dv); $enc = New-Object Windows.Media.Imaging.PngBitmapEncoder; $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($rtb))
    $fs = [IO.File]::Create((Join-Path $env:FAKELOCK_DROPTEST "$name.png")); $enc.Save($fs); $fs.Close()
  }
  $script:dtN = 0
  $dt = New-Object Windows.Threading.DispatcherTimer; $dt.Interval = [TimeSpan]::FromMilliseconds(50)
  $dt.Add_Tick({ $script:dtN++; $n = $script:dtN
    if ($n -eq 2) { Unlock }
    if ($n -eq 40) { Write-Log 'droptest: zone'; Show-DropZone }
    if ($n -ge 40 -and $n -le 56 -and $n % 2 -eq 0) { Save-Act ('a{0:d2}' -f $n) }
    if ($n -eq 70) { Write-Log "droptest: zone kind=$($script:actKind) h=$([int]$actPill.ActualHeight)"; Save-Act 'b-zone' }
    if ($n -eq 72) { Write-Log 'droptest: drop'; Send-QuickShare @("$env:TEMP\a.pdf", "$env:TEMP\b.pdf") }
    if ($n -ge 72 -and $n -le 86 -and $n % 2 -eq 0) { Save-Act ('c{0:d2}' -f $n) }
    if ($n -eq 100) { Write-Log "droptest: sent kind=$($script:actKind)"; Save-Act 'd-sent' }
    if ($n -eq 110) { Show-ProgressDone $script:qsIcon $true }
    if ($n -ge 110 -and $n -le 124) { Save-Act ('t{0:d3}' -f $n) }
    if ($n -eq 150) { Write-Log "droptest: done kind=$($script:actKind) open=$($script:actOpen)"; Save-Act 'e-closed'; [Environment]::Exit(0) }
  }); $dt.Start()
}
# self-test: FAKELOCK_DROPREAL=1 unlocks and waits 20 s for a real drag (no send)
if ($env:FAKELOCK_DROPREAL) { $script:drN = 0; $drT = New-Object Windows.Threading.DispatcherTimer; $drT.Interval = [TimeSpan]::FromSeconds(1)
  $drT.Add_Tick({ $script:drN++; if ($script:drN -eq 1) { Unlock }; if ($script:drN -eq 20) { [Environment]::Exit(0) } }); $drT.Start() }
# self-test: FAKELOCK_RECTEST=1 records ~4 s, stops, logs memory use and exits
if ($env:FAKELOCK_RECTEST) {
  $script:rtN = 0
  $rt = New-Object Windows.Threading.DispatcherTimer; $rt.Interval = [TimeSpan]::FromSeconds(1)
  $rt.Add_Tick({
    $script:rtN++
    if ($script:rtN -eq 1) { Unlock; Start-Rec }
    if ($script:rtN -eq 4 -and $script:rec) {
      $ffMb = [int]((Get-Process -Id $script:rec.Id).WorkingSet64 / 1MB)
      Write-Log "rec-test: ffmpeg RAM $ffMb MB, lock app RAM $([int]([Diagnostics.Process]::GetCurrentProcess().WorkingSet64 / 1MB)) MB"
    }
    if ($script:rtN -eq 5) { Stop-Rec }
    if ($script:rtN -eq 8) { Write-Log 'rec-test: done'; [Environment]::Exit(0) }
  })
  $rt.Start()
}
# self-test: FAKELOCK_AIDONE=<folder> "Done" stays until dismissed (click opens it, its Done button or a double-click
# dismisses it), steps aside for a timer and comes back, right-click shows usage, the narrow compact pill, and a
# 12 s lock with "Done" open (for the lock-icon blink check, recorded from outside). Clicks are raised as synthetic
# WPF events, so the real pointer is never moved. Frames saved; results logged as "aidone: ...".
if ($env:FAKELOCK_AIDONE) {
  $agentDir = Join-Path $env:TEMP 'fakelock-aidone-agents'; New-Item -ItemType Directory -Force $agentDir | Out-Null   # away from the real agents\ folder
  @{ rate_limits = @{ five_hour = @{ used_percentage = 42; resets_at = [DateTimeOffset]::Now.AddHours(2).ToUnixTimeSeconds() }
                      seven_day = @{ used_percentage = 81; resets_at = [DateTimeOffset]::Now.AddDays(3).ToUnixTimeSeconds() } } } |
    ConvertTo-Json -Depth 4 | Set-Content (Join-Path $agentDir 'claude-usage.json')
  # Copilot CLI and Antigravity snapshots, as agentsgent-usage.ps1 writes them (for the Ctrl+Alt+U all-agents pill)
  Set-Content (Join-Path $agentDir 'copilot-usage.json') "{`"rows`":[{`"label`":`"Premium`",`"left`":51.9,`"resets_at`":$([DateTimeOffset]::Now.AddDays(23).ToUnixTimeSeconds())}]}"
  Set-Content (Join-Path $agentDir 'antigravity-usage.json') '{"rows":[{"label":"Gemini 3 P…","left":80,"note":"Refreshes in 4h"},{"label":"Claude Son…","left":8,"note":"Refreshes in 2h"}]}'
  function Save-AD($name) {
    $rtb = New-Object Windows.Media.Imaging.RenderTargetBitmap ([int]$actWin.ActualWidth), ([int]$actWin.ActualHeight), 96, 96, 'Pbgra32'
    $dv = New-Object Windows.Media.DrawingVisual; $dc = $dv.RenderOpen(); $dc.DrawRectangle((New-Brush '#2A6F7A'), $null, (New-Object Windows.Rect 0, 0, $actWin.ActualWidth, $actWin.ActualHeight))
    $dc.DrawRectangle((New-Object Windows.Media.VisualBrush $actWin.Content), $null, (New-Object Windows.Rect 0, 0, $actWin.ActualWidth, $actWin.ActualHeight)); $dc.Close()
    $rtb.Render($dv); $enc = New-Object Windows.Media.Imaging.PngBitmapEncoder; $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($rtb))
    $fs = [IO.File]::Create((Join-Path $env:FAKELOCK_AIDONE "$name.png")); $enc.Save($fs); $fs.Close()
  }
  function Send-Click($el, [string]$what, [int]$count = 1) {
    $ev = switch ($what) { 'down' { [Windows.UIElement]::MouseLeftButtonDownEvent } 'up' { [Windows.UIElement]::MouseLeftButtonUpEvent } 'rup' { [Windows.UIElement]::MouseRightButtonUpEvent } }
    $btn = if ($what -eq 'rup') { 'Right' } else { 'Left' }
    $e = New-Object Windows.Input.MouseButtonEventArgs ([Windows.Input.Mouse]::PrimaryDevice), 0, $btn
    [Windows.Input.MouseButtonEventArgs].GetProperty('ClickCount').SetValue($e, $count); $e.RoutedEvent = $ev; $el.RaiseEvent($e)
  }
  function Find-Tip($root, [string]$tip) {
    if ($root -is [Windows.FrameworkElement] -and $root.ToolTip -eq $tip) { return $root }
    for ($i = 0; $i -lt [Windows.Media.VisualTreeHelper]::GetChildrenCount($root); $i++) { $r = Find-Tip ([Windows.Media.VisualTreeHelper]::GetChild($root, $i)) $tip; if ($r) { return $r } }
    $null
  }
  function Say([string]$step, [bool]$ok, [string]$info) { Write-Log ("aidone: {0} {1} - {2}" -f $(if ($ok) { 'PASS' } else { 'FAIL' }), $step, $info) }
  $script:adN = 0; $script:adW = 0
  $ad = New-Object Windows.Threading.DispatcherTimer; $ad.Interval = [TimeSpan]::FromMilliseconds(100)
  $ad.Add_Tick({
    if ($win.IsVisible -and $script:adN -lt 400) { $script:adW++; if ($script:adW % 20 -eq 0) { Unlock }; return }
    $script:adN++; $n = $script:adN; $k = $script:actKind
    try {
      switch ($n) {
        5   { Enter-Quiet; $mdPoll.Stop(); Write-Log "aidone: widths compact=$([int]$cmpW) old=$([int]($islWA * 1.27)) idle=$([int]$islW)" }
        10  { Show-AgentDone 'claude' }
        30  { Save-AD '1-done'; Say 'done shows' ($k -eq 'ai-done-claude') "kind=$k" }
        180 { Save-AD '2-done-18s'; Say 'done stays past 15 s' ($k -eq 'ai-done-claude' -and $script:actOpen) "kind=$k open=$($script:actOpen)" }
        182 { Send-Click $actPill 'down' 1; Send-Click $actPill 'up' 1 }   # one click: waits out a double-click, then opens
        192 { Save-AD '3-done-x'; Say 'click opens it' ($k -eq 'ai-fin-x') "kind=$k" }
        195 { $bt = Find-Tip $actBody 'Dismiss'; if ($bt) { Send-Click $bt 'up' 1 } else { Say 'Done button found' $false 'no Dismiss button' } }
        205 { Say 'Done button dismisses' (-not (Test-AgentDone) -and -not $script:actOpen) "kind=$k open=$($script:actOpen) waiting=$(Test-AgentDone)" }
        215 { Show-AgentDone 'claude' }
        235 { Send-Click $actPill 'down' 1; Send-Click $actPill 'up' 1; Send-Click $actPill 'down' 2; Send-Click $actPill 'up' 2 }   # double-click
        245 { Say 'double-click dismisses' (-not (Test-AgentDone) -and -not $script:actOpen) "kind=$k open=$($script:actOpen)" }
        250 { Say 'no app focus or expand after double-click' ($k -ne 'ai-fin-x') "kind=$k" }
        260 { Show-AgentDone 'claude' }
        280 { Start-NotchTimer 600 }
        295 { Save-AD '4-timer-tick'; Say 'timer takes the centre, Done as tick ball' ($k -eq 'timer' -and $script:nTick) "kind=$k tick=$($script:nTick)" }
        300 { Stop-NotchTimer }
        325 { Save-AD '5-done-back'; Say 'Done comes back' ($k -eq 'ai-done-claude') "kind=$k tick=$($script:nTick)" }
        330 { Send-Click $actPill 'rup' }
        345 { Save-AD '6-usage'; Say 'right-click shows usage' ($k -eq 'ai-usage') "kind=$k rows=$($script:usRows.Count) note=$($script:usNote)" }
        350 { Send-Click $actPill 'rup' }
        368 { Say 'usage closes, Done back' ($k -eq 'ai-done-claude') "kind=$k" }
        372 { Show-Media $null }
        382 { Save-AD '7-media-compact'; Say 'compact media is narrow' ([math]::Abs($actPill.ActualWidth - $cmpW) -lt 2) "w=$([int]$actPill.ActualWidth)" }
        384 { Show-AgentUsage }   # Ctrl+Alt+U
        392 { Save-AD '7b-usage-all'; Say 'usage shows every agent' ($k -eq 'ai-usage' -and $script:usSecs.Count -eq 3 -and $script:usRows.Count -eq 5) "kind=$k secs=$($script:usSecs.Count) rows=$($script:usRows.Count)" }
        395 { Show-AgentDone 'claude' }
        400 { Write-Log 'aidone: lock-start'; Show-Lock }
        520 { Write-Log 'aidone: lock-end'; Unlock }
        560 { Say 'Done still waiting after unlock' ((Test-AgentDone) -and $k -like 'ai-done-*') "kind=$k" }
        570 { Write-Log 'aidone: end'; [Environment]::Exit(0) }
      }
    } catch { Write-Log "aidone error at $n : $_"; [Environment]::Exit(1) }
  })
  $ad.Start()
}
# self-test: FAKELOCK_MUSICTEST=<folder> lock-screen music: the cover flies out of the card (album), album -> lyrics,
# back into the card, then the card's lyrics button and back; lock window frames saved as <step>-<ms>.png
if ($env:FAKELOCK_MUSICTEST) {
  Enter-Quiet; $mdPoll.Stop()
  $dv = New-Object Windows.Media.DrawingVisual; $dc = $dv.RenderOpen()
  $lg = New-Object Windows.Media.LinearGradientBrush ([Windows.Media.Color]::FromRgb(255, 94, 98)), ([Windows.Media.Color]::FromRgb(98, 54, 255)), 45
  $dc.DrawRectangle($lg, $null, (New-Object Windows.Rect 0, 0, 256, 256))
  $dc.DrawEllipse((New-Brush '#EEFFFFFF'), $null, (New-Object Windows.Point 128, 128), 16, 16); $dc.Close()
  $script:mtCvr = New-Object Windows.Media.Imaging.RenderTargetBitmap 256, 256, 96, 96, ([Windows.Media.PixelFormats]::Pbgra32); $script:mtCvr.Render($dv); $script:mtCvr.Freeze()
  $script:mtN = 0; $script:mtCap = $null; $script:mtShots = New-Object System.Collections.Generic.List[object]; $script:mtSw = [Diagnostics.Stopwatch]::StartNew(); $script:musicTestFailed = $false
  [Windows.Media.CompositionTarget]::add_Rendering([EventHandler]{ if ($script:mtCap) { $c = $win.Content; $s = 0.3
    $rtb = New-Object Windows.Media.Imaging.RenderTargetBitmap ([int]($c.ActualWidth * $s)), ([int]($c.ActualHeight * $s)), (96 * $s), (96 * $s), ([Windows.Media.PixelFormats]::Pbgra32)
    $rtb.Render($c); $rtb.Freeze(); $script:mtShots.Add(@($script:mtCap, ($script:mtSw.ElapsedMilliseconds - $script:mtAt), $rtb)) } })
  $mt = New-Object Windows.Threading.DispatcherTimer ([Windows.Threading.DispatcherPriority]::Normal); $mt.Interval = [TimeSpan]::FromMilliseconds(100)
  $mt.Add_Tick({ $script:mtN++
    $cap = { param($s) $script:mtAt = $script:mtSw.ElapsedMilliseconds; $script:mtCap = $s }
    try {
      switch ($script:mtN) {
        5 { $script:lyOn = $true; $script:media.Cover = $script:mtCvr; $script:media.Icon = $script:mtCvr; $script:media.Title = 'Midnight Drive'; $script:media.Artist = 'Neon Coast'
            $script:media.End = 215; $script:media.Pos = 41; $script:media.PosAt = Get-Date; $script:media.Playing = $true
            $script:lyLines = ConvertFrom-Lrc "[00:00.50]First line here`n[00:40.00]Second line now`n[00:44.00]Third line`n[01:00.00]"; Refresh-Ongoing }
        25 { Write-Log "music-test: card=$([bool]$script:lkUi.media)"; & $cap 'a-open'; Set-MusicMode 1 }
        35 { & $cap 'b-lyrics'; Set-MusicMode 2 }
        45 { & $cap 'c-close'; Set-MusicMode 0 }
        55 { & $cap 'd-lybtn'; Set-MusicMode 2 }
        65 { & $cap 'e-close'; Set-MusicMode 0 }
        75 { $script:mtCap = $null; Write-Log "music-test: cover thumb opacity=$($script:lkUi.media.CV.Opacity) music=$((& $f Music).Visibility) shots=$($script:mtShots.Count)"
             foreach ($x in $script:mtShots) { $enc = New-Object Windows.Media.Imaging.PngBitmapEncoder; $enc.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($x[2]))
               $fs = [IO.File]::Create((Join-Path $env:FAKELOCK_MUSICTEST ('{0}-{1:D4}.png' -f $x[0], [int]$x[1]))); $enc.Save($fs); $fs.Close() }
             $restored = -not $script:muActOff -and [math]::Abs([double]$actWin.Opacity - 1) -lt 0.001
             Write-Log $(if ($restored) { 'music-test: PASS activity restored after returning to lock screen' } else { 'music-test: FAIL activity opacity after returning to lock screen' })
             if (-not $restored) { $script:musicTestFailed = $true } }
        80 { $script:media.Title = 'Midnight Drive'; $script:media.Artist = 'Neon Coast'; $script:media.Playing = $true; $script:media.Icon = $script:mtCvr
             Sync-LkCards -Intro; Set-MusicMode 1 }
        84 { $script:media.Title = $null; $script:media.Playing = $false; Sync-LkCards -Intro }
        92 { $restored = $script:muMode -eq 0 -and -not $script:muActOff -and [math]::Abs([double]$actWin.Opacity - 1) -lt 0.001
             Write-Log $(if ($restored) { 'music-test: PASS activity restored after media stops' } else { "music-test: FAIL activity opacity after media stops (mode=$script:muMode off=$script:muActOff opacity=$($actWin.Opacity))" })
             if (-not $restored) { $script:musicTestFailed = $true }
             $script:media.Title = 'Midnight Drive'; $script:media.Artist = 'Neon Coast'; $script:media.Playing = $true; $script:media.Icon = $script:mtCvr
             Sync-LkCards -Intro; Set-MusicMode 1; Unlock
             $restored = -not $script:muActOff -and [math]::Abs([double]$actWin.Opacity - 1) -lt 0.001
             Write-Log $(if ($restored) { 'music-test: PASS activity restored on unlock' } else { 'music-test: FAIL activity opacity on unlock' })
             if (-not $restored) { $script:musicTestFailed = $true }
             Write-Log 'music-test: end'; [Environment]::Exit([int]$script:musicTestFailed) }
      }
    } catch { Write-Log "music-test error at $($script:mtN): $_" }
  })
  $mt.Start()
}
