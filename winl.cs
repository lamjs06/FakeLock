using System; using System.Runtime.InteropServices; using System.Diagnostics;
public static class WinHook {
  delegate IntPtr Proc(int n, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern IntPtr SetWindowsHookEx(int id, Proc fn, IntPtr mod, uint tid);
  [DllImport("user32.dll")] static extern IntPtr CallNextHookEx(IntPtr h, int n, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern short GetAsyncKeyState(int vk);
  [DllImport("kernel32.dll")] static extern IntPtr GetModuleHandle(string name);
  [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  static Proc keep; static IntPtr hook;
  public static volatile bool Pressed, RecPressed, CapsPressed, NumPressed, VolPressed, UsagePressed;
  public static bool Start() {
    var ready = new System.Threading.ManualResetEvent(false);
    var t = new System.Threading.Thread(() => {
      keep = Hook;
      hook = SetWindowsHookEx(13, keep, GetModuleHandle(Process.GetCurrentProcess().MainModule.ModuleName), 0);
      ready.Set();
      MSG m; while (GetMessage(out m, IntPtr.Zero, 0, 0) > 0) { }
    });
    t.IsBackground = true; t.Priority = System.Threading.ThreadPriority.Highest; t.Start();
    ready.WaitOne(3000);
    return hook != IntPtr.Zero;
  }
  static IntPtr Hook(int n, IntPtr w, IntPtr l) {
    if (n >= 0 && (w == (IntPtr)0x100 || w == (IntPtr)0x104) && Marshal.ReadInt32(l) == 0x4C
        && ((GetAsyncKeyState(0x5B) | GetAsyncKeyState(0x5C)) & 0x8000) != 0) {
      keybd_event(0xE8, 0, 0, UIntPtr.Zero); keybd_event(0xE8, 0, 2, UIntPtr.Zero);
      Pressed = true; return (IntPtr)1;
    }
    if (n >= 0 && (w == (IntPtr)0x100 || w == (IntPtr)0x104)) {
      int vk = Marshal.ReadInt32(l);
      if (vk == 0x14) CapsPressed = true;
      if (vk == 0x90) NumPressed = true;
      if (vk >= 0xAD && vk <= 0xAF) VolPressed = true;   // mute / down / up
    }
    // Ctrl+Alt+R: start/stop screen recording
    if (n >= 0 && (w == (IntPtr)0x100 || w == (IntPtr)0x104) && Marshal.ReadInt32(l) == 0x52
        && (GetAsyncKeyState(0x11) & 0x8000) != 0 && (GetAsyncKeyState(0x12) & 0x8000) != 0) {
      RecPressed = true; return (IntPtr)1;
    }
    // Ctrl+Alt+U: AI usage
    if (n >= 0 && (w == (IntPtr)0x100 || w == (IntPtr)0x104) && Marshal.ReadInt32(l) == 0x55
        && (GetAsyncKeyState(0x11) & 0x8000) != 0 && (GetAsyncKeyState(0x12) & 0x8000) != 0) {
      UsagePressed = true; return (IntPtr)1;
    }
    return CallNextHookEx(hook, n, w, l);
  }
  [DllImport("user32.dll")] static extern int GetMessage(out MSG m, IntPtr h, uint a, uint b);
  [StructLayout(LayoutKind.Sequential)] struct MSG { public IntPtr h; public uint msg; public IntPtr w, l; public uint t; public int x, y; }
}
// OsdHide.Start(): Lenovo Utility (utility.exe) shows its own Fn-key pop-ups (camera key, keyboard light 1-6...)
// under our pills. They're caption-less popups it keeps hidden and shows on each key: hide them the moment they show.
public static class OsdHide {
  delegate void Proc(IntPtr hook, uint ev, IntPtr h, int obj, int child, uint thread, uint time);
  [DllImport("user32.dll")] static extern IntPtr SetWinEventHook(uint min, uint max, IntPtr mod, Proc fn, uint pid, uint tid, uint flags);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr h, int i);
  [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] static extern int GetMessage(out MSG m, IntPtr h, uint a, uint b);
  [StructLayout(LayoutKind.Sequential)] struct MSG { public IntPtr h; public uint msg; public IntPtr w, l; public uint t; public int x, y; }
  static Proc keep; static IntPtr hook;
  static readonly System.Collections.Generic.Dictionary<uint, bool> Lenovo = new System.Collections.Generic.Dictionary<uint, bool>();
  public static volatile int Hidden;
  public static bool Start() {
    var ready = new System.Threading.ManualResetEvent(false);
    var t = new System.Threading.Thread(() => {
      keep = On;
      hook = SetWinEventHook(0x8002, 0x8002, IntPtr.Zero, keep, 0, 0, 0x0002);   // EVENT_OBJECT_SHOW, out of context, skip own process
      ready.Set();
      MSG m; while (GetMessage(out m, IntPtr.Zero, 0, 0) > 0) { }
    });
    t.IsBackground = true; t.Start();
    ready.WaitOne(3000);
    return hook != IntPtr.Zero;
  }
  static void On(IntPtr hk, uint ev, IntPtr h, int obj, int child, uint thread, uint time) {
    if (obj != 0 || h == IntPtr.Zero) return;   // OBJID_WINDOW only
    int st = GetWindowLong(h, -16);
    if ((st & unchecked((int)0x80000000)) == 0 || (st & 0x00C00000) == 0x00C00000) return;   // popups without a caption: the app's own window stays
    uint pid; GetWindowThreadProcessId(h, out pid);
    bool len;
    if (!Lenovo.TryGetValue(pid, out len)) {
      try { len = Process.GetProcessById((int)pid).ProcessName.Equals("utility", StringComparison.OrdinalIgnoreCase); } catch { len = false; }
      Lenovo[pid] = len;
    }
    if (len) { ShowWindow(h, 0); Hidden++; }
  }
}
public static class WinWindow {
  [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  // Windows refuses focus to background apps; a synthetic Alt tap lifts that block.
  public static IntPtr Fg() { return GetForegroundWindow(); }
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  // name of the app that owns the foreground window ("" if unknown)
  static IntPtr lastFgHwnd; static int lastFgTick; static string lastFgName = "";
  public static string FgProcess() {
    IntPtr h = GetForegroundWindow();
    if (h == IntPtr.Zero) return "";
    int now = Environment.TickCount;
    if (h == lastFgHwnd && unchecked(now - lastFgTick) < 250) return lastFgName;
    uint pid; GetWindowThreadProcessId(h, out pid);
    string name = "";
    try { using (var p = Process.GetProcessById((int)pid)) name = p.ProcessName; } catch { }
    lastFgHwnd = h; lastFgTick = now; lastFgName = name;
    return name;
  }
  [DllImport("psapi.dll")] static extern bool EmptyWorkingSet(IntPtr h);
  public static void Trim() { EmptyWorkingSet(Process.GetCurrentProcess().Handle); }
  public static void ForceFocus(IntPtr h) {
    if (h == IntPtr.Zero) return;
    if (GetForegroundWindow() == h) return;
    keybd_event(0x12, 0, 0, UIntPtr.Zero); keybd_event(0x12, 0, 2, UIntPtr.Zero);
    SetForegroundWindow(h);
  }
  [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll", EntryPoint = "ShowWindow")] static extern bool ShowWin(IntPtr h, int cmd);
  [DllImport("user32.dll")] static extern bool IsZoomed(IntPtr h);
  // the foreground window is maximized (a player filling the screen: its notch pill steps aside)
  public static bool FgZoomed() { return IsZoomed(GetForegroundWindow()); }
  // click the notch: bring the first running app (by process name, in order) to the front, restoring it if minimised
  public static bool FocusApp(string[] names) {
    foreach (var n in names) foreach (var p in Process.GetProcessesByName(n)) {
      var h = p.MainWindowHandle; if (h == IntPtr.Zero) continue;
      if (IsIconic(h)) ShowWin(h, 9);
      ForceFocus(h); return true;
    }
    return false;
  }
  [DllImport("user32.dll")] static extern bool AddClipboardFormatListener(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr GetClipboardOwner();
  public static bool ClipListen(IntPtr h) { return AddClipboardFormatListener(h); }
  [DllImport("shell32.dll")] static extern int SHQueryUserNotificationState(out int s);
  // 3 fullscreen Direct3D game, 4 presentation mode. Not 2 (busy): Windows can report it nonstop with no fullscreen app
  // in front (seen under WacOS), which hid the island all day; real fullscreen apps are caught by FgCoversMonitor
  public static bool FullScreen() { int st; if (SHQueryUserNotificationState(out st) == 0 && (st == 3 || st == 4)) return true; return FgCoversMonitor(); }
  // borderless-window games and F11 browsers report "accepts notifications": also count a foreground window that covers its whole monitor
  [StructLayout(LayoutKind.Sequential)] struct FsRect { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] struct FsMon { public int cb; public FsRect rc, work; public int flags; }
  [DllImport("user32.dll", EntryPoint = "GetWindowRect")] static extern bool FsWinRect(IntPtr h, out FsRect r);
  [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr h, uint f);
  [DllImport("user32.dll")] static extern bool GetMonitorInfo(IntPtr m, ref FsMon mi);
  [DllImport("user32.dll")] static extern IntPtr GetShellWindow();
  [DllImport("user32.dll")] static extern IntPtr GetDesktopWindow();
  static bool FgCoversMonitor() {
    IntPtr h = GetForegroundWindow(); if (h == IntPtr.Zero || h == GetShellWindow() || h == GetDesktopWindow()) return false;
    FsRect r; if (!FsWinRect(h, out r)) return false;
    var mi = new FsMon(); mi.cb = Marshal.SizeOf(typeof(FsMon)); if (!GetMonitorInfo(MonitorFromWindow(h, 2), ref mi)) return false;
    return r.L <= mi.rc.L && r.T <= mi.rc.T && r.R >= mi.rc.R && r.B >= mi.rc.B;
  }
  public static string ClipOwner() {
    uint pid; GetWindowThreadProcessId(GetClipboardOwner(), out pid);
    try { return Process.GetProcessById((int)pid).ProcessName; } catch { return ""; }
  }
  // 48 px shell icon (ExtractAssociatedIcon only gives 32 px, blurry once scaled up in the notch)
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct SHFI { public IntPtr hIcon; public int iIcon; public uint attr;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string name; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 80)] public string type; }
  [DllImport("shell32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SHGetFileInfo(string p, uint a, ref SHFI f, uint cb, uint fl);
  [DllImport("shell32.dll")] static extern int SHGetImageList(int i, ref Guid riid, out IntPtr ppv);
  [DllImport("comctl32.dll")] static extern IntPtr ImageList_GetIcon(IntPtr himl, int i, int fl);
  [DllImport("user32.dll")] static extern bool DestroyIcon(IntPtr h);
  public static System.Windows.Media.Imaging.BitmapSource BigIcon(string path) {
    var f = new SHFI(); if (SHGetFileInfo(path, 0, ref f, (uint)Marshal.SizeOf(f), 0x4000) == IntPtr.Zero) return null;   // SHGFI_SYSICONINDEX
    var iid = new Guid("46EB5926-582E-4017-9FDF-E8998DAA0950"); IntPtr il;
    if (SHGetImageList(2, ref iid, out il) != 0) return null;   // SHIL_EXTRALARGE = 48 px
    var h = ImageList_GetIcon(il, f.iIcon, 1); if (h == IntPtr.Zero) return null;   // ILD_TRANSPARENT
    try { var b = System.Windows.Interop.Imaging.CreateBitmapSourceFromHIcon(h, System.Windows.Int32Rect.Empty, System.Windows.Media.Imaging.BitmapSizeOptions.FromEmptyOptions()); b.Freeze(); return b; }
    finally { DestroyIcon(h); }
  }
  // seconds since the last mouse / keyboard input (are you at the laptop?)
  [StructLayout(LayoutKind.Sequential)] struct LASTINPUT { public uint cb; public uint t; }
  [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LASTINPUT li);
  // seconds the PC was awake (stops counting while asleep / hibernated)
  [DllImport("kernel32.dll")] static extern bool QueryUnbiasedInterruptTime(out ulong t);
  public static double AwakeSeconds() { ulong t; QueryUnbiasedInterruptTime(out t); return t / 1e7; }
  public static double IdleSeconds() { var li = new LASTINPUT(); li.cb = 8; GetLastInputInfo(ref li); return ((uint)Environment.TickCount - li.t) / 1000.0; }
  [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr h, int i);
  [DllImport("user32.dll")] static extern int SetWindowLong(IntPtr h, int i, int v);
  // tool window that never takes focus (for the recording pill)
  public static void NoActivate(IntPtr h) { SetWindowLong(h, -20, GetWindowLong(h, -20) | 0x08000000 | 0x80); }
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint f);
  // move to the very top of the always-on-top windows without stealing focus or moving
  public static void Raise(IntPtr h) { SetWindowPos(h, new IntPtr(-1), 0, 0, 0, 0, 0x0013); }
  // move + resize in one call (device px): separate Left / Width sets showed one frame half-way
  public static void Place(IntPtr h, int x, int y, int w, int ht) { SetWindowPos(h, IntPtr.Zero, x, y, w, ht, 0x0014); }
  // input language of a window's thread (low word of its keyboard layout, e.g. 0x0409 en-US, 0x0804 zh-CN)
  [DllImport("user32.dll", EntryPoint = "GetWindowThreadProcessId")] static extern uint WinThread(IntPtr h, IntPtr pid);
  [DllImport("user32.dll", EntryPoint = "GetKeyboardLayout")] static extern IntPtr KbLayout(uint thread);
  public static int KbLang(IntPtr h) { return (int)((long)KbLayout(WinThread(h, IntPtr.Zero)) & 0xFFFF); }
  // IME mode of that window: 1 native (e.g. Pinyin Chinese), 0 alphanumeric (Pinyin's English mode / IME off), null unknown
  [DllImport("imm32.dll")] static extern IntPtr ImmGetDefaultIMEWnd(IntPtr h);
  [DllImport("user32.dll", EntryPoint = "SendMessageTimeoutW")] static extern IntPtr SendTo(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint ms, out IntPtr r);
  public static int? ImeMode(IntPtr h) {
    IntPtr ime = ImmGetDefaultIMEWnd(h); if (ime == IntPtr.Zero) return null; IntPtr r;
    if (SendTo(ime, 0x283, new IntPtr(5), IntPtr.Zero, 2, 40, out r) == IntPtr.Zero) return null;   // WM_IME_CONTROL, IMC_GETOPENSTATUS
    if (r == IntPtr.Zero) return 0;
    if (SendTo(ime, 0x283, new IntPtr(1), IntPtr.Zero, 2, 40, out r) == IntPtr.Zero) return null;   // IMC_GETCONVERSIONMODE
    return ((long)r & 1) != 0 ? 1 : 0;                                                             // IME_CMODE_NATIVE
  }
  [DllImport("user32.dll")] static extern IntPtr FindWindow(string cls, string title);
  [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int cmd);
  // WacOS's own notch ("Ilha Dinamica"): hidden while ours animates, so it never peeks out or jumps in front
  public static void WacNotch(bool show) { var h = FindWindow("ShellIlha", null); if (h != IntPtr.Zero) ShowWindow(h, show ? 8 : 0); }
  [StructLayout(LayoutKind.Sequential)] struct WRECT { public int L, T, R, B; }
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out WRECT r);
  [DllImport("user32.dll")] static extern int GetSystemMetrics(int i);
  // WacOS menu bar height as a fraction of the screen height (0 if WacOS is not running); same pixel space for both
  public static double MenuBarRatio() { var h = FindWindow("ShellBarraDeMenus", null); WRECT r; if (h == IntPtr.Zero || !GetWindowRect(h, out r)) return 0; int cy = GetSystemMetrics(1); return cy > 0 ? (r.B - r.T) / (double)cy : 0; }
}
// PinTop.Attach(hwnd): the lock window always starts at the screen's top edge. Something outside FakeLock pushed it
// down by the WacOS menu bar's height (38 px) as it opened, so any move off the top edge is corrected before it happens.
public static class PinTop {
  [StructLayout(LayoutKind.Sequential)] struct WPOS { public IntPtr h, after; public int x, y, cx, cy; public uint flags; }
  public static string Blocked;   // last push that was stopped, for the log (null = none)
  public static void Attach(IntPtr h) { System.Windows.Interop.HwndSource.FromHwnd(h).AddHook(Hook); }
  static IntPtr Hook(IntPtr h, int msg, IntPtr w, IntPtr l, ref bool handled) {
    if (msg != 0x46) return IntPtr.Zero;   // WM_WINDOWPOSCHANGING
    var p = (WPOS)Marshal.PtrToStructure(l, typeof(WPOS));
    if ((p.flags & 2) != 0 || p.y == 0) return IntPtr.Zero;   // SWP_NOMOVE
    Blocked = p.x + "," + p.y + " " + p.cx + "x" + p.cy + " flags " + p.flags.ToString("x");
    p.y = 0; Marshal.StructureToPtr(p, l, false);
    return IntPtr.Zero;
  }
}
static class WinDiagnostics {
  public static void Note(string what, Exception e) { Trace.WriteLine("FakeLock Win32 " + what + ": " + e.Message); }
}
// NetworkAddressChanged fires on a thread-pool thread: a PowerShell scriptblock there has no runspace and kills
// the process (VPN, Quick Share, phone tethering, wake). This C# handler only raises a flag the UI timer reads.
public static class NetWatch {
  public static volatile bool Dirty = true;
  static bool started;
  public static void Start() {
    if (started) return; started = true;
    System.Net.NetworkInformation.NetworkChange.NetworkAddressChanged += (s, e) => { Dirty = true; };
  }
}
public enum QuickShareState { Idle, InProgress, Completed, Failed }
public sealed class QuickShareUpdate {
  public QuickShareState State { get; private set; }
  public int? Percent { get; private set; }
  public QuickShareUpdate(QuickShareState state, int? percent) { State = state; Percent = percent; }
}
public static class WinProgress {
  public static volatile QuickShareState QsState = QuickShareState.Idle;
  public static volatile int QsPercent;
  public static volatile bool QsWatch, QsFailed;
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc p, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, System.Text.StringBuilder s, int n);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  public static string[] ProgressTitles() {
    var o = new System.Collections.Generic.List<string>();
    EnumWindows((h, l) => {
      var t = new System.Text.StringBuilder(256); GetWindowText(h, t, 256); var ts = t.ToString();
      if (ts.IndexOf('%') >= 0 && System.Text.RegularExpressions.Regex.IsMatch(ts, @"\d{1,3}\s?%")) {
        var c = new System.Text.StringBuilder(128); GetClassName(h, c, 128); uint pid; GetWindowThreadProcessId(h, out pid);
        o.Add(pid + "|" + c + "|" + ts);
      }
      return true; }, IntPtr.Zero);
    return o.ToArray();
  }
  [DllImport("winsqlite3.dll")] static extern int sqlite3_open_v2(byte[] f, out IntPtr db, int flags, IntPtr vfs);
  [DllImport("winsqlite3.dll")] static extern int sqlite3_prepare_v2(IntPtr db, byte[] sql, int n, out IntPtr st, IntPtr tail);
  [DllImport("winsqlite3.dll")] static extern int sqlite3_bind_text16(IntPtr st, int i, [MarshalAs(UnmanagedType.LPWStr)] string s, int n, IntPtr d);
  [DllImport("winsqlite3.dll")] static extern int sqlite3_step(IntPtr st);
  [DllImport("winsqlite3.dll")] static extern long sqlite3_column_int64(IntPtr st, int i);
  [DllImport("winsqlite3.dll")] static extern int sqlite3_finalize(IntPtr st);
  [DllImport("winsqlite3.dll")] static extern int sqlite3_close(IntPtr db);
  public static long DlTotal(string partPath, string finalPath) {
    var la = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
    foreach (var h in new[] { @"Microsoft\Edge\User Data\Default\History", @"Google\Chrome\User Data\Default\History" }) {
      string src = System.IO.Path.Combine(la, h), tmp = System.IO.Path.Combine(System.IO.Path.GetTempPath(), "fakelock-hist.db");
      if (!System.IO.File.Exists(src)) continue;
      try {
        using (var i = new System.IO.FileStream(src, System.IO.FileMode.Open, System.IO.FileAccess.Read, System.IO.FileShare.ReadWrite | System.IO.FileShare.Delete))
        using (var o = System.IO.File.Create(tmp)) i.CopyTo(o);
        IntPtr db, st; long r = 0;
        if (sqlite3_open_v2(System.Text.Encoding.UTF8.GetBytes(tmp + "\0"), out db, 1, IntPtr.Zero) != 0) { sqlite3_close(db); continue; }
        if (sqlite3_prepare_v2(db, System.Text.Encoding.UTF8.GetBytes("select total_bytes from downloads where state = 0 and (current_path = ?1 collate nocase or target_path = ?2 collate nocase) order by id desc limit 1\0"), -1, out st, IntPtr.Zero) == 0) {
          sqlite3_bind_text16(st, 1, partPath, -1, new IntPtr(-1)); sqlite3_bind_text16(st, 2, finalPath, -1, new IntPtr(-1));
          if (sqlite3_step(st) == 100) r = sqlite3_column_int64(st, 0);
          sqlite3_finalize(st);
        }
        sqlite3_close(db);
        if (r > 0) return r;
      } catch (Exception e) { WinDiagnostics.Note("download size from " + h, e); }
    }
    return 0;
  }
  [DllImport("user32.dll")] static extern IntPtr FindWindow(string cls, string title);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  public static bool QsVisible() { var h = FindWindow("Google.Windows.NearbyShare", null); return h != IntPtr.Zero && IsWindowVisible(h); }
  static readonly System.Text.RegularExpressions.Regex QsRx = new System.Text.RegularExpressions.Regex(@"status: (k\w+), is_final_status: \d+, is_self_share: \d+, progress: ([\d.]+)");
  public static QuickShareUpdate ParseQuickShare(string text) {
    var ms = QsRx.Matches(text); if (ms.Count == 0) return null;
    var m = ms[ms.Count - 1]; string status = m.Groups[1].Value;
    if (status == "kInProgress" || status == "kConnecting" || status == "kAwaitingRemoteAcceptance" || status == "kAwaitingLocalConfirmation")
      return new QuickShareUpdate(QuickShareState.InProgress, Math.Min(99, (int)double.Parse(m.Groups[2].Value, System.Globalization.CultureInfo.InvariantCulture)));
    return new QuickShareUpdate(status == "kComplete" ? QuickShareState.Completed : QuickShareState.Failed, null);
  }
  public static void StartQuickShareProbe() {
    var t = new System.Threading.Thread(() => {
      string log = Environment.GetEnvironmentVariable("FAKELOCK_QSLOG") ?? System.IO.Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), @"Google\Nearby\Sharing\Logs\nearby_share.log");
      long pos = -1; DateTime lastHit = DateTime.MinValue;
      while (true) {
        System.Threading.Thread.Sleep(300);
        try {
          if (!System.IO.File.Exists(log)) { QsState = QuickShareState.Idle; pos = -1; continue; }
          using (var f = new System.IO.FileStream(log, System.IO.FileMode.Open, System.IO.FileAccess.Read, System.IO.FileShare.ReadWrite | System.IO.FileShare.Delete)) {
            long len = f.Length;
            if (pos < 0 || len < pos) pos = len;
            if (len > pos) {
              f.Seek(pos, System.IO.SeekOrigin.Begin); var buf = new byte[len - pos]; int n = f.Read(buf, 0, buf.Length); pos += n;
              var update = ParseQuickShare(System.Text.Encoding.UTF8.GetString(buf, 0, n));
              if (update != null) {
                QsFailed = update.State == QuickShareState.Failed;
                if (update.Percent.HasValue) QsPercent = update.Percent.Value;
                QsState = update.State;
                lastHit = DateTime.Now;
              }
            }
          }
          if (QsState == QuickShareState.InProgress && ((DateTime.Now - lastHit).TotalMinutes > 10 || Process.GetProcessesByName("nearby_share").Length == 0))
            QsState = QuickShareState.Idle;
        } catch (Exception e) { WinDiagnostics.Note("Quick Share log", e); }
      }
    });
    t.IsBackground = true; t.Start();
  }
}
public static class WinAudio {
  public static volatile bool VolChanged, VolMuted, MicChanged; public static volatile float VolLevel;
  static object volKeep, volCb, micKeep, micCb;
  public static bool WatchVolume() {
    try {
      var en = (IMMDeviceEnumerator)new MMDeviceEnumerator(); IMMDevice dev; en.GetDefaultAudioEndpoint(0, 1, out dev);
      var iid = typeof(IAudioEndpointVolume).GUID; object o; dev.Activate(ref iid, 23, IntPtr.Zero, out o);
      var cb = new VolCallback(); ((IAudioEndpointVolume)o).RegisterControlChangeNotify(cb);
      volKeep = o; volCb = cb;
      Marshal.ReleaseComObject(dev); Marshal.ReleaseComObject(en);
      return true;
    } catch { return false; }
  }
  public static bool WatchMic() {
    try {
      var en = (IMMDeviceEnumerator)new MMDeviceEnumerator(); IMMDevice dev; en.GetDefaultAudioEndpoint(1, 1, out dev);
      var iid = typeof(IAudioEndpointVolume).GUID; object o; dev.Activate(ref iid, 23, IntPtr.Zero, out o);
      var cb = new MicCallback(); ((IAudioEndpointVolume)o).RegisterControlChangeNotify(cb);
      micKeep = o; micCb = cb;
      Marshal.ReleaseComObject(dev); Marshal.ReleaseComObject(en);
      return true;
    } catch { return false; }
  }
  public static bool SetVolume(float v) { var o = VolEp(); if (o == null) return false; try { o.SetMute(false, IntPtr.Zero); return o.SetMasterVolumeLevelScalar(Math.Max(0f, Math.Min(1f, v)), IntPtr.Zero) >= 0; } finally { Marshal.ReleaseComObject(o); } }
  public static bool SetMuted(bool m) { var o = VolEp(); if (o == null) return false; try { return o.SetMute(m, IntPtr.Zero) >= 0; } finally { Marshal.ReleaseComObject(o); } }
  static IAudioEndpointVolume VolEp() {
    try { var en = (IMMDeviceEnumerator)new MMDeviceEnumerator(); IMMDevice dev; en.GetDefaultAudioEndpoint(0, 1, out dev);
      var iid = typeof(IAudioEndpointVolume).GUID; object o; dev.Activate(ref iid, 23, IntPtr.Zero, out o);
      Marshal.ReleaseComObject(dev); Marshal.ReleaseComObject(en);
      return (IAudioEndpointVolume)o; } catch { return null; }
  }
  public static bool TryGetVolume(out float level, out bool mute) {
    level = 0; mute = false;
    try {
      var en = (IMMDeviceEnumerator)new MMDeviceEnumerator(); IMMDevice dev; en.GetDefaultAudioEndpoint(0, 1, out dev);
      var iid = typeof(IAudioEndpointVolume).GUID; object o; dev.Activate(ref iid, 23, IntPtr.Zero, out o);
      var v = (IAudioEndpointVolume)o; v.GetMasterVolumeLevelScalar(out level); v.GetMute(out mute);
      Marshal.ReleaseComObject(o); Marshal.ReleaseComObject(dev); Marshal.ReleaseComObject(en);
      return true;
    } catch { return false; }
  }
  public static bool? MicMuted() {
    try {
      var en = (IMMDeviceEnumerator)new MMDeviceEnumerator(); IMMDevice dev; en.GetDefaultAudioEndpoint(1, 1, out dev);
      var iid = typeof(IAudioEndpointVolume).GUID; object o; dev.Activate(ref iid, 23, IntPtr.Zero, out o);
      bool m; ((IAudioEndpointVolume)o).GetMute(out m);
      Marshal.ReleaseComObject(o); Marshal.ReleaseComObject(dev); Marshal.ReleaseComObject(en);
      return m;
    } catch { return null; }
  }
}
public static class WinDisplay {
  public static int Brightness; public static volatile bool BriChanged;
  static object keepW;
  public static void WatchBrightness() {
    try {
      var w = new System.Management.ManagementEventWatcher(new System.Management.ManagementScope("root\\WMI"),
        new System.Management.EventQuery("SELECT * FROM WmiMonitorBrightnessEvent"));
      w.EventArrived += (s, e) => { Brightness = Convert.ToInt32(e.NewEvent["Brightness"]); BriChanged = true; };
      w.Start(); keepW = w;
    } catch (Exception e) { WinDiagnostics.Note("brightness events (no brightness pill)", e); }
  }
}
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMDeviceEnumerator { }
[ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDeviceEnumerator { int NotImpl1(); int GetDefaultAudioEndpoint(int flow, int role, out IMMDevice dev); }
[ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IMMDevice { int Activate(ref Guid iid, int ctx, IntPtr p, [MarshalAs(UnmanagedType.IUnknown)] out object o); }
[ComImport, Guid("657804FA-D6AD-4496-8A60-352752AF4F89"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioEndpointVolumeCallback { [PreserveSig] int OnNotify(IntPtr data); }
class VolCallback : IAudioEndpointVolumeCallback {
  public int OnNotify(IntPtr data) {
    // AUDIO_VOLUME_NOTIFICATION_DATA: GUID (16 bytes), BOOL muted, float master volume
    WinAudio.VolMuted = Marshal.ReadInt32(data, 16) != 0;
    WinAudio.VolLevel = BitConverter.ToSingle(BitConverter.GetBytes(Marshal.ReadInt32(data, 20)), 0);
    WinAudio.VolChanged = true; return 0;
  }
}
class MicCallback : IAudioEndpointVolumeCallback {
  public int OnNotify(IntPtr data) {
    WinAudio.MicChanged = true; return 0;
  }
}
[ComImport, Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAudioEndpointVolume {
  int RegisterControlChangeNotify(IAudioEndpointVolumeCallback cb);
  int b(); int c(); int d();
  int SetMasterVolumeLevelScalar(float level, IntPtr ctx);
  int f();
  int GetMasterVolumeLevelScalar(out float level);
  int g(); int h(); int i(); int j();
  int SetMute([MarshalAs(UnmanagedType.Bool)] bool mute, IntPtr ctx);
  int GetMute(out bool mute);
}
// Apple-style spring curves (damped harmonic oscillator, like SwiftUI .spring), normalised to t=0..1.
// Damping is hard-coded per class because WPF clones easing objects and would drop plain fields.
public abstract class SpringBase : System.Windows.Media.Animation.EasingFunctionBase {
  protected abstract double Z { get; }
  // EaseIn = use the curve as written (WPF's default EaseOut would mirror it)
  protected SpringBase() { EasingMode = System.Windows.Media.Animation.EasingMode.EaseIn; }
  protected override double EaseInCore(double t) {
    double w = 10, z = Z, wd = w * Math.Sqrt(1 - z * z);
    return 1 - Math.Exp(-z * w * t) * (Math.Cos(wd * t) + (z * w / wd) * Math.Sin(wd * t));
  }
}
public class Spring : SpringBase { protected override double Z { get { return 0.82; } }
  protected override System.Windows.Freezable CreateInstanceCore() { return new Spring(); } }
public class SpringPop : SpringBase { protected override double Z { get { return 0.7; } }
  protected override System.Windows.Freezable CreateInstanceCore() { return new SpringPop(); } }
// critically damped spring from rest: zero start velocity (no first-frame pop), long soft landing, no overshoot
public class SpringSettle : System.Windows.Media.Animation.EasingFunctionBase {
  public SpringSettle() { EasingMode = System.Windows.Media.Animation.EasingMode.EaseIn; }
  protected override double EaseInCore(double t) { double w = 8; return (1 - (1 + w * t) * Math.Exp(-w * t)) / (1 - 9 * Math.Exp(-8)); }
  protected override System.Windows.Freezable CreateInstanceCore() { return new SpringSettle(); } }
// Apple-style continuous corners (Figma corner smoothing): each corner eases out of the straight edge with a
// cubic, a shorter circular arc, then a cubic back. Smoothing is cut back when the side is too short for it, so a
// pill (r = h/2) stays a stadium, like iOS. rTop 0 = square top (notch).
public static class Squircle {
  static double Rad(double deg) { return deg * Math.PI / 180; }
  static void Corner(System.Windows.Media.PathSegmentCollection segs, System.Windows.Point c, System.Windows.Vector u, System.Windows.Vector v, double r, double s, double budget) {
    if (r <= 0.01) { segs.Add(new System.Windows.Media.LineSegment(c, true)); return; }
    r = Math.Min(r, budget);
    s = Math.Max(0, Math.Min(s, budget / r - 1)); double p = Math.Min((1 + s) * r, budget);
    double arcM = 90 * (1 - s), L = Math.Sin(Rad(arcM / 2)) * r * Math.Sqrt(2);
    double alpha = (90 - arcM) / 2, p34 = r * Math.Tan(Rad(alpha / 2)), beta = 45 * s;
    double cc = p34 * Math.Cos(Rad(beta)), d = cc * Math.Tan(Rad(beta));
    double b = (p - L - cc - d) / 3, a = 2 * b;
    System.Windows.Point S = c - u * p;
    Func<double, double, System.Windows.Point> P = (x, y) => S + u * x + v * y;
    double x0 = a + b + cc + L, y0 = d + L;
    segs.Add(new System.Windows.Media.LineSegment(S, true));
    segs.Add(new System.Windows.Media.BezierSegment(P(a, 0), P(a + b, 0), P(a + b + cc, d), true));
    segs.Add(new System.Windows.Media.ArcSegment(P(x0, y0), new System.Windows.Size(r, r), 0, false, System.Windows.Media.SweepDirection.Clockwise, true));
    segs.Add(new System.Windows.Media.BezierSegment(P(x0 + d, y0 + cc), P(x0 + d, y0 + b + cc), P(x0 + d, y0 + a + b + cc), true));
  }
  public static System.Windows.Media.Geometry Make(double w, double h, double rTop, double rBottom, double smooth) {
    if (w <= 0 || h <= 0) return System.Windows.Media.Geometry.Empty;
    double budget = Math.Min(w, h) / 2;
    var segs = new System.Windows.Media.PathSegmentCollection();
    Corner(segs, new System.Windows.Point(w, 0), new System.Windows.Vector(1, 0), new System.Windows.Vector(0, 1), rTop, smooth, budget);
    Corner(segs, new System.Windows.Point(w, h), new System.Windows.Vector(0, 1), new System.Windows.Vector(-1, 0), rBottom, smooth, budget);
    Corner(segs, new System.Windows.Point(0, h), new System.Windows.Vector(-1, 0), new System.Windows.Vector(0, -1), rBottom, smooth, budget);
    Corner(segs, new System.Windows.Point(0, 0), new System.Windows.Vector(0, -1), new System.Windows.Vector(1, 0), rTop, smooth, budget);
    var f = new System.Windows.Media.PathFigure(new System.Windows.Point(w / 2, 0), segs, true);
    var g = new System.Windows.Media.PathGeometry(new[] { f }); g.Freeze(); return g;
  }
}
// SqBorder.Attach(border, smoothing, clipKids): the Border keeps its CornerRadius, Background and BorderBrush as
// set by the script (and as later changed), but they're painted as a squircle: background + stroke go into one
// DrawingBrush sized to the border, the stroke's thickness moves into Padding so the layout stays the same.
// Opacity / transforms of the border or its parents apply as before. Hooks drop on Unloaded (no leaks).
public static class SqBorder {
  class St { public System.Windows.Media.Brush Bg, Bb, Mine, LBg, LBb; public double T, Sm, LW, LH, LT, LB, LTh; public bool Busy, ClipKids, On; public EventHandler Ch; }
  static readonly System.Windows.DependencyProperty[] Props = {
    System.Windows.Controls.Border.BackgroundProperty, System.Windows.Controls.Border.BorderBrushProperty,
    System.Windows.Controls.Border.CornerRadiusProperty, System.Windows.Controls.Border.BorderThicknessProperty };
  static readonly System.Runtime.CompilerServices.ConditionalWeakTable<System.Windows.Controls.Border, St> Map = new System.Runtime.CompilerServices.ConditionalWeakTable<System.Windows.Controls.Border, St>();
  public static void Attach(System.Windows.Controls.Border b, double smooth, bool clipKids) {
    St s; if (Map.TryGetValue(b, out s)) return;
    s = new St(); s.Sm = smooth; s.ClipKids = clipKids; Map.Add(b, s);
    s.Ch = delegate { if (!s.Busy) { Take(b, s); Update(b, s); } };
    b.SizeChanged += delegate { Update(b, s); };
    b.Loaded += delegate { Hook(b, s, true); Take(b, s); Update(b, s); };
    b.Unloaded += delegate { Hook(b, s, false); };
    if (b.IsLoaded) Hook(b, s, true);
    Take(b, s); Update(b, s);
  }
  static void Hook(System.Windows.Controls.Border b, St s, bool on) {
    if (s.On == on) return; s.On = on;
    foreach (var dp in Props) {
      var d = System.ComponentModel.DependencyPropertyDescriptor.FromProperty(dp, typeof(System.Windows.Controls.Border));
      if (on) d.AddValueChanged(b, s.Ch); else d.RemoveValueChanged(b, s.Ch);
    }
  }
  // adopt whatever the script set since last time
  static void Take(System.Windows.Controls.Border b, St s) {
    s.Busy = true;
    try {
      if (b.Background != s.Mine) s.Bg = b.Background;
      if (b.BorderBrush != null) s.Bb = b.BorderBrush;
      var t = b.BorderThickness;
      if (t.Left > 0 || t.Top > 0) {
        s.T = Math.Max(t.Left, t.Top); var p = b.Padding;
        b.Padding = new System.Windows.Thickness(p.Left + t.Left, p.Top + t.Top, p.Right + t.Right, p.Bottom + t.Bottom);
        b.BorderThickness = new System.Windows.Thickness(0);
      }
    } finally { s.Busy = false; }
  }
  static void Update(System.Windows.Controls.Border b, St s) {
    // quarter-pixel steps: the slow tail of a spring stops rebuilding every frame; the edge is off by at most 0.125 px
    double w = Math.Round(b.ActualWidth * 4) / 4, h = Math.Round(b.ActualHeight * 4) / 4; if (w <= 0 || h <= 0) return;
    var cr = b.CornerRadius; double rT = Math.Max(cr.TopLeft, cr.TopRight), rB = Math.Max(cr.BottomLeft, cr.BottomRight);
    // nothing changed since the last paint (SizeChanged and the radius hook often fire for the same frame): skip
    if (w == s.LW && h == s.LH && rT == s.LT && rB == s.LB && s.T == s.LTh && s.Bg == s.LBg && s.Bb == s.LBb && b.Background == s.Mine) return;
    s.LW = w; s.LH = h; s.LT = rT; s.LB = rB; s.LTh = s.T; s.LBg = s.Bg; s.LBb = s.Bb;
    var g = Squircle.Make(w, h, rT, rB, s.Sm);
    var dg = new System.Windows.Media.DrawingGroup();
    if (s.Bg != null) dg.Children.Add(new System.Windows.Media.GeometryDrawing(s.Bg, null, g));
    if (s.T > 0 && s.Bb != null) {
      var gi = Squircle.Make(w - s.T, h - s.T, Math.Max(0, rT - s.T / 2), Math.Max(0, rB - s.T / 2), s.Sm).Clone();
      gi.Transform = new System.Windows.Media.TranslateTransform(s.T / 2, s.T / 2);
      dg.Children.Add(new System.Windows.Media.GeometryDrawing(null, new System.Windows.Media.Pen(s.Bb, s.T), gi));
    }
    if (dg.Children.Count == 0) {   // nothing to paint: stay null, so a background-less border stays click-through
      s.Busy = true; try { s.Mine = null; b.Background = null; if (s.ClipKids) b.Clip = g; } finally { s.Busy = false; } return; }
    var br = new System.Windows.Media.DrawingBrush(dg);
    br.ViewboxUnits = System.Windows.Media.BrushMappingMode.Absolute; br.Viewbox = new System.Windows.Rect(0, 0, w, h);
    br.ViewportUnits = System.Windows.Media.BrushMappingMode.Absolute; br.Viewport = new System.Windows.Rect(0, 0, w, h);
    br.Stretch = System.Windows.Media.Stretch.Fill;
    s.Busy = true;
    try { s.Mine = br; b.Background = br; if (s.ClipKids) b.Clip = g; } finally { s.Busy = false; }
  }
}
// main display refresh rate (Fn+R): the rates the panel offers at the current resolution, and switching between them (no admin)
public static class Disp {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct DM {
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Name; public short SpecV, DrvV, Size, DrvExtra; public int Fields;
    public int PosX, PosY, Orient, Fixed; public short Color, Duplex, YRes, TTOpt, Collate;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Form; public short LogPx; public int Bits, W, H, Flags, Freq;
    public int ICM1, ICM2, Media, Dither, R1, R2, PanW, PanH; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettings(string dev, int mode, ref DM dm);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsEx(string dev, ref DM dm, IntPtr hwnd, int flags, IntPtr p);
  static DM Cur() { var d = new DM(); d.Size = (short)Marshal.SizeOf(typeof(DM)); EnumDisplaySettings(null, -1, ref d); return d; }
  public static int Current { get { return Cur().Freq; } }
  public static int[] Rates() {
    var c = Cur(); var l = new System.Collections.Generic.SortedSet<int>(); var d = new DM(); d.Size = c.Size;
    for (int i = 0; EnumDisplaySettings(null, i, ref d); i++) if (d.W == c.W && d.H == c.H && d.Bits == c.Bits && d.Freq > 1) l.Add(d.Freq);
    return new System.Collections.Generic.List<int>(l).ToArray(); }
  public static int Set(int hz) { var d = Cur(); d.Freq = hz; d.Fields = 0x400000; return ChangeDisplaySettingsEx(null, ref d, IntPtr.Zero, 1, IntPtr.Zero); }   // DM_DISPLAYFREQUENCY, CDS_UPDATEREGISTRY; 0 = ok
}
// Legion Spectrum RGB keyboard (ITE 048D, vendor page FF89, 960-byte feature report 7): read the profile, read/set brightness 0-9.
// No admin needed (Lenovo's WMI lighting calls are admin-only). Path = the HID collection's device interface.
public static class Kb {
  [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)] static extern Microsoft.Win32.SafeHandles.SafeFileHandle CreateFile(string n, uint a, uint s, IntPtr sa, uint c, uint f, IntPtr t);
  [DllImport("hid.dll")] static extern bool HidD_SetFeature(Microsoft.Win32.SafeHandles.SafeFileHandle h, byte[] b, int n);
  [DllImport("hid.dll")] static extern bool HidD_GetFeature(Microsoft.Win32.SafeHandles.SafeFileHandle h, byte[] b, int n);
  public static string Path;
  static int Op(byte op, byte v) {
    if (Path == null) return -1;
    using (var h = CreateFile(Path, 0xC0000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero)) {
      if (h.IsInvalid) return -1;
      var b = new byte[960]; b[0] = 7; b[1] = op; b[2] = 0xC0; b[3] = 3; b[4] = v;
      if (!HidD_SetFeature(h, b, 960)) return -1;
      var r = new byte[960]; r[0] = 7; if (!HidD_GetFeature(h, r, 960)) return -1; return r[4]; } }
  public static int Profile { get { return Op(0xCA, 0); } }
  public static int Brightness { get { return Op(0xCD, 0); } }
  public static void SetBrightness(int v) { Op(0xCE, (byte)Math.Max(0, Math.Min(9, v))); }
}

namespace FakeLockFx {
  using System.IO;
  using System.Runtime.InteropServices;
  using System.Windows;
  using System.Windows.Media;
  using System.Windows.Media.Effects;
  using System.Windows.Media.Media3D;
// Liquid glass refraction for the lock screen (look tuned to match Apple / glisse). Applied to a layer that holds the
// blurred wallpaper copy, 'Pad' DIPs larger than the card on every side: near the card's rounded edge it bends the
// picture (samples from further out, so the edge looks like a thick lens), adds a faint colour fringe and a lit rim.
// The HLSL is compiled at first use by d3dcompiler_47.dll, which ships with Windows 10/11 (no SDK needed).
public class GlassFx : ShaderEffect {
  [DllImport("d3dcompiler_47.dll", CharSet = CharSet.Ansi)]
  static extern int D3DCompile(string src, IntPtr len, string name, IntPtr defs, IntPtr inc, string entry, string target, uint f1, uint f2, out IntPtr code, out IntPtr err);
  [ComImport, Guid("8BA5FB08-5195-40e2-AC58-0D989C3A0102"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface ID3DBlob { [PreserveSig] IntPtr GetBufferPointer(); [PreserveSig] IntPtr GetBufferSize(); }
  const string Src = @"
sampler2D s0 : register(s0);
float4 geo : register(c0);   // layer width, layer height, pad, corner radius (DIPs)
float4 opt : register(c1);   // edge band, bend strength, rim strength, colour fringe
float dim : register(c2);    // how dark the middle gets so text reads (0 = not at all); the bent edge stays clear
float4 main(float2 uv : TEXCOORD) : COLOR {
  float2 sz = geo.xy; float2 p = uv * sz; float2 c = sz * 0.5;
  float2 hs = c - geo.z; float r = min(geo.w, min(hs.x, hs.y));
  float2 dp = p - c; float2 sg = sign(dp); float2 q = abs(dp) - (hs - r);
  float d = length(max(q, 0)) + min(max(q.x, q.y), 0) - r;            // signed distance to the card edge, <0 inside
  float2 nc = (q.x > 0 && q.y > 0) ? normalize(q) : (q.x > q.y ? float2(1, 0) : float2(0, 1));
  float2 n = nc * sg;                                                  // outward normal
  float t = saturate(1 + d / opt.x);                                   // 0 in the middle, 1 at the edge
  float b = 1 - sqrt(1 - t * t);                                       // round lens profile: steep right at the edge
  float2 off = n * b * opt.y / sz;
  float2 at = uv + off; float2 fr = off * opt.w;                       // red bends a little more, blue a little less
  float4 col = tex2D(s0, at);
  col.r = tex2D(s0, at + fr).r;
  col.b = tex2D(s0, at - fr).b;
  col.rgb *= 1 - dim * col.g * saturate(d * -0.1);                     // tames bright parts (green = brightness), full from 10 DIPs in
  float l = dot(n, float2(-0.7071, -0.7071)); 
  float lit = l * (0.8 * l + 0.2 * abs(l));                        // diagonal light: full on the top left, 0.6 on the bottom right
  col.rgb = col.rgb + pow(t, 8) * lit * opt.z * col.a;
  return col;
}";
  static PixelShader shader;
  static PixelShader Load() { if (shader == null) shader = Compile(Src); return shader; }
  internal static PixelShader Compile(string Src) {
    IntPtr code, err;
    int hr = D3DCompile(Src, (IntPtr)Src.Length, "glass", IntPtr.Zero, IntPtr.Zero, "main", "ps_2_0", 1u << 15, 0, out code, out err);
    if (hr < 0) { string m = "D3DCompile failed"; if (err != IntPtr.Zero) { var e = (ID3DBlob)Marshal.GetObjectForIUnknown(err); m = Marshal.PtrToStringAnsi(e.GetBufferPointer()); Marshal.Release(err); } throw new Exception(m); }
    var b = (ID3DBlob)Marshal.GetObjectForIUnknown(code);
    var bytes = new byte[(int)b.GetBufferSize()]; Marshal.Copy(b.GetBufferPointer(), bytes, 0, bytes.Length); Marshal.Release(code);
    var ps = new PixelShader(); ps.SetStreamSource(new MemoryStream(bytes)); return ps;
  }
  public static readonly DependencyProperty InputProperty = RegisterPixelShaderSamplerProperty("Input", typeof(GlassFx), 0);
  public static readonly DependencyProperty GeoProperty = DependencyProperty.Register("Geo", typeof(Point4D), typeof(GlassFx), new UIPropertyMetadata(new Point4D(100, 100, 0, 20), PixelShaderConstantCallback(0)));
  public static readonly DependencyProperty OptProperty = DependencyProperty.Register("Opt", typeof(Point4D), typeof(GlassFx), new UIPropertyMetadata(new Point4D(28, 34, 0.9, 0.25), PixelShaderConstantCallback(1)));
  public static readonly DependencyProperty DimProperty = DependencyProperty.Register("Dim", typeof(double), typeof(GlassFx), new UIPropertyMetadata(0.0, PixelShaderConstantCallback(2)));
  public GlassFx() { PixelShader = Load(); UpdateShaderValue(InputProperty); UpdateShaderValue(GeoProperty); UpdateShaderValue(OptProperty); UpdateShaderValue(DimProperty); }
  public double Dim { get { return (double)GetValue(DimProperty); } set { SetValue(DimProperty, value); } }
  public Brush Input { get { return (Brush)GetValue(InputProperty); } set { SetValue(InputProperty, value); } }
  public Point4D Geo { get { return (Point4D)GetValue(GeoProperty); } set { SetValue(GeoProperty, value); } }
  public Point4D Opt { get { return (Point4D)GetValue(OptProperty); } set { SetValue(OptProperty, value); } }
  // the layer's size, how much of it hangs past the card, and the card's corner radius
  public void SetGeo(double w, double h, double pad, double r) { Geo = new Point4D(w, h, pad, r); }
}

// Liquid Glass clock: the light on the bevelled digit edges, as a see-through picture laid over the frosted digits.
// Worked out from each pixel's distance to the outline, on the CPU: it only changes with the time, font or size.
public static class ClockBevel {
  public static ImageSource Render(Geometry geo, double w, double h, double scale, double bevel) {
    int W = (int)Math.Ceiling(w * scale), H = (int)Math.Ceiling(h * scale);
    var dv = new DrawingVisual(); using (var dc = dv.RenderOpen()) dc.DrawGeometry(Brushes.White, null, geo);
    var rtb = new System.Windows.Media.Imaging.RenderTargetBitmap(W, H, 96 * scale, 96 * scale, PixelFormats.Pbgra32); rtb.Render(dv);
    var px = new byte[W * H * 4]; rtb.CopyPixels(px, W * 4, 0);
    var d = new float[W * H]; for (int i = 0; i < d.Length; i++) d[i] = px[i * 4 + 3] > 127 ? 1e9f : 0;
    Distance(d, W, H); for (int k = 0; k < 2; k++) Smooth(d, W, H);
    float bw = (float)(bevel * scale), rim = (float)(0.9 * scale);
    for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) {
      int i = y * W + x; float cov = px[i * 4 + 3] / 255f, white = 0, dark = 0;
      if (cov > 0) {
        float gx = d[y * W + Math.Min(x + 1, W - 1)] - d[y * W + Math.Max(x - 1, 0)], gy = d[Math.Min(y + 1, H - 1) * W + x] - d[Math.Max(y - 1, 0) * W + x];
        float len = (float)Math.Sqrt(gx * gx + gy * gy), lit = len < 1e-4 ? 0 : (gx * 0.5f + gy * 0.866f) / len;   // 1 = edge faces the light (top left)
        float t = Math.Max(0, 1 - d[i] / bw), line = (float)Math.Exp(-Math.Pow(d[i] / rim, 2));
        white = t * t * 0.8f * Math.Max(0, lit) + line * (0.6f + 0.4f * Math.Abs(lit));
        dark = t * t * 0.30f * Math.Max(0, -lit) + t * 0.05f;
      }
      white = Math.Min(1, white) * cov; dark = Math.Min(1, dark) * cov;
      byte v = (byte)(white * 255), a = (byte)((white + dark * (1 - white)) * 255);   // white over dark, premultiplied
      px[i * 4] = px[i * 4 + 1] = px[i * 4 + 2] = v; px[i * 4 + 3] = a;
    }
    var bmp = System.Windows.Media.Imaging.BitmapSource.Create(W, H, 96 * scale, 96 * scale, PixelFormats.Pbgra32, null, px, W * 4); bmp.Freeze(); return bmp;
  }
  // exact distance to the nearest 0 (Felzenszwalb and Huttenlocher), columns then rows
  static void Distance(float[] f, int W, int H) {
    for (int x = 0; x < W; x++) Line(f, x, W, H);
    for (int y = 0; y < H; y++) Line(f, y * W, 1, W);
    for (int i = 0; i < f.Length; i++) f[i] = (float)Math.Sqrt(f[i]);
  }
  static void Line(float[] f, int start, int step, int n) {
    var g = new double[n]; var v = new int[n]; var z = new double[n + 1]; int k = 0;
    for (int q = 0; q < n; q++) g[q] = f[start + q * step];
    z[0] = double.NegativeInfinity; z[1] = double.PositiveInfinity;
    for (int q = 1; q < n; q++) {
      double s; while ((s = (g[q] + (double)q * q - g[v[k]] - (double)v[k] * v[k]) / (2.0 * (q - v[k]))) <= z[k]) k--;
      v[++k] = q; z[k] = s; z[k + 1] = double.PositiveInfinity;
    }
    k = 0; for (int q = 0; q < n; q++) { while (z[k + 1] < q) k++; f[start + q * step] = (float)((double)(q - v[k]) * (q - v[k]) + g[v[k]]); }
  }
  static void Smooth(float[] f, int W, int H) {
    var s = (float[])f.Clone();
    for (int y = 1; y < H - 1; y++) for (int x = 1; x < W - 1; x++) { int i = y * W + x;
      f[i] = (s[i - W - 1] + s[i - W] + s[i - W + 1] + s[i - 1] + s[i] + s[i + 1] + s[i + W - 1] + s[i + W] + s[i + W + 1]) / 9; }
  }
}
}

// global namespace: lock.ps1 calls it as [PasswordKdf]
public static class PasswordKdf {
  const string Kind = "pbkdf2-sha256";
  const int Iterations = 600000;
  static byte[] Derive(string kind, string password, byte[] salt, int iterations) {
    var alg = kind == "pbkdf2-sha1" ? System.Security.Cryptography.HashAlgorithmName.SHA1 : System.Security.Cryptography.HashAlgorithmName.SHA256;
    using (var derive = new System.Security.Cryptography.Rfc2898DeriveBytes(password, salt, iterations, alg)) return derive.GetBytes(32);
  }
  public sealed class CheckResult {
    public readonly bool Valid;
    public readonly string UpgradeHash;
    public CheckResult(bool valid, string upgradeHash) { Valid = valid; UpgradeHash = upgradeHash; }
  }
  public static string Hash(string password) {
    byte[] salt = new byte[16];
    using (var random = System.Security.Cryptography.RandomNumberGenerator.Create()) random.GetBytes(salt);
    return Kind + "$" + Iterations.ToString(System.Globalization.CultureInfo.InvariantCulture) + "$" +
      Convert.ToBase64String(salt) + "$" + Convert.ToBase64String(Derive(Kind, password, salt, Iterations));
  }
  static string LegacyHash(string password) {
    using (var sha = System.Security.Cryptography.SHA256.Create())
      return BitConverter.ToString(sha.ComputeHash(System.Text.Encoding.UTF8.GetBytes(password))).Replace("-", "");
  }
  static bool IsLegacyHash(string stored) {
    return stored != null && System.Text.RegularExpressions.Regex.IsMatch(stored, "^[A-Fa-f0-9]{64}$");
  }
  static bool FixedTimeEquals(string left, string right) {
    if (left == null || right == null || left.Length != right.Length) return false;
    int diff = 0;
    for (int i = 0; i < left.Length; i++) diff |= left[i] ^ right[i];
    return diff == 0;
  }
  static bool FixedTimeEquals(byte[] left, byte[] right) {
    if (left == null || right == null || left.Length != right.Length) return false;
    int diff = 0;
    for (int i = 0; i < left.Length; i++) diff |= left[i] ^ right[i];
    return diff == 0;
  }
  public static bool VerifyHash(string password, string stored) {
    if (password == null || stored == null) return false;
    if (IsLegacyHash(stored)) return FixedTimeEquals(LegacyHash(password), stored.ToUpperInvariant());
    string[] parts = stored.Split('$');
    int iterations;
    if (parts.Length != 4 || (parts[0] != Kind && parts[0] != "pbkdf2-sha1") ||
        !int.TryParse(parts[1], System.Globalization.NumberStyles.None, System.Globalization.CultureInfo.InvariantCulture, out iterations) ||
        iterations < 100000 || iterations > 1000000) return false;
    byte[] salt, expected;
    try { salt = Convert.FromBase64String(parts[2]); expected = Convert.FromBase64String(parts[3]); }
    catch (FormatException) { return false; }
    if (salt.Length != 16 || expected.Length != 32) return false;
    return FixedTimeEquals(Derive(parts[0], password, salt, iterations), expected);
  }
  static CheckResult Check(string password, string stored) {
    bool valid = VerifyHash(password, stored);
    int rounds; string[] p = (stored ?? "").Split('$'); bool current = p.Length == 4 && p[0] == Kind && int.TryParse(p[1], out rounds) && rounds >= Iterations;
    return new CheckResult(valid, valid && !current ? Hash(password) : null);
  }
  public static System.Threading.Tasks.Task<CheckResult> CheckAsync(string password, string stored) {
    return System.Threading.Tasks.Task.Run(() => Check(password, stored));
  }
}
