// FakeLock Settings window (WPF, inside FakeLock.exe). Edits style.json, name.txt, avatar.jpg,
// wallpaper.*, password.txt next to lock.ps1; the running lock.ps1 picks changes up within a second
// (Sync-Settings). Face ID / lock actions go to it as one-word requests in request.txt.
// C# 5 only (built with the .NET Framework csc).
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Management;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Microsoft.Win32;
using IOPath = System.IO.Path;
using Ellipse = System.Windows.Shapes.Ellipse;

static class Sys
{
    public static string Root;
    public static string P(string name) { return IOPath.Combine(Root, name); }
    public static string InstallDir = IOPath.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "FakeLock");
    static string System32 = Environment.GetFolderPath(Environment.SpecialFolder.System);

    public static string Hash(string s)
    {
        using (var h = SHA256.Create()) return BitConverter.ToString(h.ComputeHash(Encoding.UTF8.GetBytes(s))).Replace("-", "");
    }
    public static bool HasPassword() { return File.Exists(P("password.txt")); }
    public static bool CheckPassword(string pw) { return !HasPassword() || Hash(pw) == File.ReadAllText(P("password.txt")).Trim(); }

    public static List<int> LockPids()
    {
        var r = new List<int>();
        try
        {
            using (var q = new ManagementObjectSearcher("SELECT ProcessId, CommandLine FROM Win32_Process WHERE Name='powershell.exe'"))
                foreach (ManagementObject p in q.Get())
                    if ((p["CommandLine"] ?? "").ToString().IndexOf("lock.ps1", StringComparison.OrdinalIgnoreCase) >= 0) r.Add(Convert.ToInt32(p["ProcessId"]));
        }
        catch { }
        return r;
    }
    public static bool Off;   // "Use FakeLock" switched off: nothing may start the lock
    [System.Runtime.InteropServices.DllImport("user32.dll")] static extern IntPtr FindWindow(string cls, string title);
    [System.Runtime.InteropServices.DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int cmd);
    // lock.ps1 hides the WacOS notch ("Ilha Dinamica") and draws its own; give it back when FakeLock stops
    public static void WacNotch(bool show) { var h = FindWindow("ShellIlha", null); if (h != IntPtr.Zero) ShowWindow(h, show ? 8 : 0); }
    public static void StartLock() { Process.Start(IOPath.Combine(System32, "wscript.exe"), "\"" + P("launcher.vbs") + "\""); }
    public static void StopLock()
    {
        foreach (int id in LockPids()) try { Process.GetProcessById(id).Kill(); } catch { }
        System.Threading.Thread.Sleep(400);
    }
    public static void Request(string r)
    {
        if (Off) return;
        if (LockPids().Count == 0) StartLock();   // lock.ps1 reads request.txt once it is up
        File.WriteAllText(P("request.txt"), r, Encoding.ASCII);
    }

    public static string Ffmpeg()
    {
        string path = Environment.GetEnvironmentVariable("Path", EnvironmentVariableTarget.Machine) + ";" + Environment.GetEnvironmentVariable("Path", EnvironmentVariableTarget.User);
        foreach (string d in path.Split(';'))
        {
            try { string f = IOPath.Combine(Environment.ExpandEnvironmentVariables(d.Trim().Trim('"')), "ffmpeg.exe"); if (d.Trim().Length > 0 && File.Exists(f)) return f; }
            catch { }
        }
        return null;
    }
    public static List<string> Cameras()
    {
        var r = new List<string>(); string ff = Ffmpeg(); if (ff == null) return r;
        try
        {
            var psi = new ProcessStartInfo(ff, "-hide_banner -list_devices true -f dshow -i dummy");
            psi.UseShellExecute = false; psi.CreateNoWindow = true; psi.RedirectStandardError = true; psi.RedirectStandardOutput = true;
            using (var p = Process.Start(psi))
            {
                string all = p.StandardError.ReadToEnd(); p.WaitForExit(5000);
                foreach (Match m in Regex.Matches(all, "\"([^\"]+)\" \\(video\\)")) r.Add(m.Groups[1].Value);
            }
        }
        catch { }
        return r;
    }

    static string StartLnk { get { return IOPath.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Startup), "FakeLock.lnk"); } }
    static bool Run(string exe, string args, bool admin)
    {
        try
        {
            var psi = new ProcessStartInfo(exe, args); psi.WindowStyle = ProcessWindowStyle.Hidden;
            if (admin) { psi.Verb = "runas"; psi.UseShellExecute = true; } else { psi.UseShellExecute = false; psi.CreateNoWindow = true; }
            using (var p = Process.Start(psi)) { p.WaitForExit(); return p.ExitCode == 0; }
        }
        catch { return false; }
    }
    static bool HasTask() { return Run("schtasks.exe", "/query /tn FakeLock", false); }   // set up by the old fix.ps1
    public static bool StartsWithWindows() { return File.Exists(StartLnk) || HasTask(); }
    public static void SetStartup(bool on)
    {
        if (on && !HasTask())
        {
            // FakeLock.exe --logon starts the lock and, with Show FakeLock at logon, covers the desktop until it is up
            Shortcut(StartLnk, System.Windows.Forms.Application.ExecutablePath, "--logon", Root);
            // Windows holds Startup-folder apps back a few seconds after sign-in: no wait for this user
            try { using (var k = Registry.CurrentUser.CreateSubKey(@"Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize")) k.SetValue("StartupDelayInMSec", 0, RegistryValueKind.DWord); } catch { }
        }
        else { try { File.Delete(StartLnk); } catch { } if (HasTask()) Run("schtasks.exe", "/delete /tn FakeLock /f", true); }
    }
    const string PolKey = @"Software\Microsoft\Windows\CurrentVersion\Policies\System";
    public static bool WinL()
    {
        using (var k = Registry.CurrentUser.OpenSubKey(PolKey)) { return k != null && Convert.ToInt32(k.GetValue("DisableLockWorkstation", 0)) == 1; }
    }
    public static void SetWinL(bool on)
    {
        try { using (var k = Registry.CurrentUser.CreateSubKey(PolKey)) k.SetValue("DisableLockWorkstation", on ? 1 : 0, RegistryValueKind.DWord); }
        catch { Run("reg.exe", "add \"HKCU\\" + PolKey + "\" /v DisableLockWorkstation /t REG_DWORD /d " + (on ? 1 : 0) + " /f", true); }   // policy key can need admin
    }

    public static void Shortcut(string lnk, string target, string arguments, string workDir)
    {
        Type t = Type.GetTypeFromProgID("WScript.Shell");
        object sh = Activator.CreateInstance(t);
        object sc = t.InvokeMember("CreateShortcut", BindingFlags.InvokeMethod, null, sh, new object[] { lnk });
        Type st = sc.GetType();
        st.InvokeMember("TargetPath", BindingFlags.SetProperty, null, sc, new object[] { target });
        st.InvokeMember("Arguments", BindingFlags.SetProperty, null, sc, new object[] { arguments });
        st.InvokeMember("WorkingDirectory", BindingFlags.SetProperty, null, sc, new object[] { workDir });
        st.InvokeMember("Save", BindingFlags.InvokeMethod, null, sc, null);
    }

    public static bool Uninstall()
    {
        if (MessageBox.Show("Remove FakeLock from this PC?\n\nThis stops it, turns Windows' own Win + L lock back on and deletes your FakeLock password, Face ID data and pictures.",
                "Uninstall FakeLock", MessageBoxButton.YesNo, MessageBoxImage.Warning) != MessageBoxResult.Yes) return false;
        StopLock(); SetStartup(false); if (WinL()) SetWinL(false);
        foreach (string l in new[] { IOPath.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "FakeLock.lnk"),
                                     IOPath.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "FakeLock.lnk") })
            try { File.Delete(l); } catch { }
        try { Registry.CurrentUser.DeleteSubKeyTree(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\FakeLock", false); } catch { }
        // only ever delete the installed copy, never a dev / git folder
        if (string.Equals(Root.TrimEnd('\\'), InstallDir.TrimEnd('\\'), StringComparison.OrdinalIgnoreCase))
        {
            var psi = new ProcessStartInfo("cmd.exe", "/c timeout /t 2 /nobreak >nul & rmdir /s /q \"" + InstallDir + "\"");
            psi.CreateNoWindow = true; psi.UseShellExecute = false; Process.Start(psi);
        }
        MessageBox.Show("FakeLock was removed.", "FakeLock");
        return true;
    }
}

class SettingsUi
{
    [System.Runtime.InteropServices.DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr hwnd, int attr, ref int value, int size);
    Window win;
    Dictionary<string, object> style;
    JavaScriptSerializer json = new JavaScriptSerializer();
    FontFamily glyphFont = new FontFamily("Segoe Fluent Icons, Segoe MDL2 Assets");
    Dictionary<string, ScrollViewer> pages = new Dictionary<string, ScrollViewer>();
    Dictionary<string, RadioButton> navs = new Dictionary<string, RadioButton>();
    StackPanel nav; Grid pageHost;
    string version;

    static readonly string[][] Fonts = {
        new[] { "Rounded", "SF Pro Rounded, Segoe UI Variable Display" }, new[] { "Display", "SF Pro Display, Segoe UI Variable Display" },
        new[] { "Serif", "New York, Georgia" }, new[] { "Mono", "SF Mono, Cascadia Mono, Consolas" } };
    static readonly string[][] Colors = {
        new[] { "Glass", "" }, new[] { "White", "#FFFFFF" }, new[] { "Pink", "#FF7AB8" }, new[] { "Orange", "#FFA24D" },
        new[] { "Yellow", "#FFD95A" }, new[] { "Green", "#63E68C" }, new[] { "Blue", "#64BCFF" }, new[] { "Purple", "#BC94FF" } };

    public static void Run(string version)
    {
        var app = new Application();
        var ui = new SettingsUi(); ui.version = version; ui.Build();
        app.Run(ui.win);
    }

    // ---------------- small helpers ----------------
    static Brush Br(string hex) { var b = (Brush)new BrushConverter().ConvertFrom(hex); b.Freeze(); return b; }
    static string G(int code) { return ((char)code).ToString(); }
    object Res(string k) { return win.FindResource(k); }
    string S(string k) { object v; return style.TryGetValue(k, out v) && v != null ? v.ToString() : ""; }
    bool On(string k) { object v; return !(style.TryGetValue(k, out v) && v is bool && !(bool)v); }   // missing = on
    void Save()
    {
        File.WriteAllText(Sys.P("style.json"), json.Serialize(style), new UTF8Encoding(true));
        UpdatePreview();
    }
    T F<T>(string n) { return (T)win.FindName(n); }

    static TextBlock Tx(string text, double size, string color, FontWeight weight)
    {
        var t = new TextBlock(); t.Text = text; t.FontSize = size; t.FontWeight = weight; t.TextWrapping = TextWrapping.Wrap;
        if (!string.IsNullOrEmpty(color)) t.Foreground = Br(color);
        return t;
    }
    static TextBlock Tx(string text, double size, string color) { return Tx(text, size, color, FontWeights.Normal); }
    static TextBlock Tx(string text, double size) { return Tx(text, size, null, FontWeights.Normal); }
    Button Btn(string text, Action click, string kind)
    {
        var b = new Button(); b.Content = text; b.Style = (Style)Res(kind); b.Click += delegate { click(); }; return b;
    }
    Button Btn(string text, Action click) { return Btn(text, click, "Btn"); }
    CheckBox Switch(bool on, Action<CheckBox> click)
    {
        var c = new CheckBox(); c.Style = (Style)Res("Switch"); c.IsChecked = on; c.Click += delegate { click(c); }; return c;
    }
    static StackPanel HStack(params UIElement[] els)
    {
        var s = new StackPanel(); s.Orientation = Orientation.Horizontal; foreach (var e in els) s.Children.Add(e); return s;
    }
    Border Icon(int glyph, string bg)
    {
        var b = new Border(); b.Width = 28; b.Height = 28; b.CornerRadius = new CornerRadius(7); b.Background = Br(bg);
        var t = Tx(G(glyph), 14, "#FFFFFF"); t.FontFamily = glyphFont; t.HorizontalAlignment = HorizontalAlignment.Center; t.VerticalAlignment = VerticalAlignment.Center;
        b.Child = t; return b;
    }
    StackPanel Page(string key, int glyph, string label, string title, string sub)
    {
        var rb = new RadioButton(); rb.Style = (Style)Res("Nav"); rb.GroupName = "nav";
        var g = Tx(G(glyph), 14); g.FontFamily = glyphFont; g.Margin = new Thickness(0, 1, 10, 0); g.Width = 18;
        rb.Content = HStack(g, Tx(label, 13, null, FontWeights.Medium));
        rb.Checked += delegate { ShowPage(key); }; nav.Children.Add(rb); navs[key] = rb;
        var sv = new ScrollViewer(); sv.VerticalScrollBarVisibility = ScrollBarVisibility.Auto; sv.Visibility = Visibility.Collapsed;
        var sp = new StackPanel(); sp.Margin = new Thickness(32, 30, 32, 36); sv.Content = sp;
        sp.Children.Add(Tx(title, 26, "#FFFFFF", FontWeights.Bold));
        var s = Tx(sub, 13, "#8E8E93"); s.Margin = new Thickness(0, 4, 0, 4); sp.Children.Add(s);
        pageHost.Children.Add(sv); pages[key] = sv; return sp;
    }
    void ShowPage(string key)
    {
        foreach (var kv in pages) kv.Value.Visibility = kv.Key == key ? Visibility.Visible : Visibility.Collapsed;
        if (navs[key].IsChecked != true) navs[key].IsChecked = true;
    }
    static StackPanel Card(StackPanel page, string title)
    {
        if (!string.IsNullOrEmpty(title)) { var h = Tx(title.ToUpper(), 11, "#8E8E93", FontWeights.SemiBold); h.Margin = new Thickness(6, 22, 0, 7); page.Children.Add(h); }
        var b = new Border(); b.Background = Br("#2A2A2C"); b.CornerRadius = new CornerRadius(10); b.BorderBrush = Br("#333336"); b.BorderThickness = new Thickness(1);
        if (string.IsNullOrEmpty(title)) b.Margin = new Thickness(0, 18, 0, 0);
        var sp = new StackPanel(); b.Child = sp; page.Children.Add(b); return sp;
    }
    static void Sep(StackPanel card)
    {
        if (card.Children.Count == 0) return;
        var s = new Border(); s.Height = 1; s.Background = Br("#363639"); s.Margin = new Thickness(14, 0, 0, 0); card.Children.Add(s);
    }
    class Row { public Grid Grid; public TextBlock Hint; }
    static Row AddRow(StackPanel card, string title, string hint, FrameworkElement control, FrameworkElement icon)
    {
        Sep(card);
        var g = new Grid(); g.Margin = new Thickness(14, 11, 14, 11); g.MinHeight = 28;
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        if (icon != null) { icon.Margin = new Thickness(0, 0, 12, 0); icon.VerticalAlignment = VerticalAlignment.Center; g.Children.Add(icon); }
        var tx = new StackPanel(); tx.VerticalAlignment = VerticalAlignment.Center; Grid.SetColumn(tx, 1);
        tx.Children.Add(Tx(title, 13));
        var h = Tx(hint ?? "", 11.5, "#8E8E93"); h.Margin = new Thickness(0, 2, 0, 0); if (string.IsNullOrEmpty(hint)) h.Visibility = Visibility.Collapsed;
        tx.Children.Add(h); g.Children.Add(tx);
        if (control != null) { control.VerticalAlignment = VerticalAlignment.Center; control.Margin = new Thickness(16, 0, 0, 0); Grid.SetColumn(control, 2); g.Children.Add(control); }
        card.Children.Add(g);
        return new Row { Grid = g, Hint = h };
    }
    static void AddBlock(StackPanel card, string title, FrameworkElement control)
    {
        Sep(card);
        var sp = new StackPanel(); sp.Margin = new Thickness(14, 11, 14, 8);
        sp.Children.Add(Tx(title, 13)); control.Margin = new Thickness(0, 9, 0, 0); sp.Children.Add(control); card.Children.Add(sp);
    }
    WrapPanel Pills(string key, IEnumerable<string> options)
    {
        var w = new WrapPanel();
        foreach (string o in options)
        {
            var r = new RadioButton(); r.Style = (Style)Res("Pill"); r.GroupName = key; r.Content = o; r.IsChecked = S(key) == o;
            string opt = o; r.Checked += delegate { style[key] = opt; Save(); };
            w.Children.Add(r);
        }
        return w;
    }
    void Say(string t)
    {
        F<TextBlock>("ToastText").Text = t;
        var a = new DoubleAnimationUsingKeyFrames();
        foreach (var k in new[] { new[] { 0.0, 0 }, new[] { 150.0, 1 }, new[] { 2400.0, 1 }, new[] { 2800.0, 0 } })
            a.KeyFrames.Add(new LinearDoubleKeyFrame(k[1], KeyTime.FromTimeSpan(TimeSpan.FromMilliseconds(k[0]))));
        F<Border>("Toast").BeginAnimation(UIElement.OpacityProperty, a);
    }
    static BitmapImage ReadBmp(string path, int w)
    {
        try
        {
            var b = new BitmapImage(); b.BeginInit(); b.CacheOption = BitmapCacheOption.OnLoad; b.CreateOptions = BitmapCreateOptions.IgnoreImageCache;
            b.UriSource = new Uri(path); if (w > 0) b.DecodePixelWidth = w; b.EndInit(); b.Freeze(); return b;
        }
        catch { return null; }
    }
    static string PickFile(string filter)
    {
        var d = new OpenFileDialog(); d.Filter = filter;
        return d.ShowDialog() == true ? d.FileName : null;
    }
    static Brush GlassBrush()
    {
        var g = new LinearGradientBrush(); g.StartPoint = new Point(0, 0); g.EndPoint = new Point(0, 1);
        g.GradientStops.Add(new GradientStop(Color.FromArgb(250, 255, 255, 255), 0));
        g.GradientStops.Add(new GradientStop(Color.FromArgb(170, 230, 236, 255), 1)); return g;
    }
    static string Name() { string f = Sys.P("name.txt"); return File.Exists(f) ? File.ReadAllText(f).Trim() : Environment.UserName; }
    static string Initials(string n)
    {
        var p = n.Split(new[] { ' ', '\t' }, StringSplitOptions.RemoveEmptyEntries); if (p.Length == 0) return "?";
        return (p[0].Substring(0, 1) + (p.Length > 1 ? p[p.Length - 1].Substring(0, 1) : "")).ToUpper();
    }
    List<Grid> avatars = new List<Grid>();
    Grid Avatar(double size)
    {
        var g = new Grid(); g.Width = size; g.Height = size; g.Children.Add(new Ellipse());
        var t = Tx("", size * 0.38, "#FFFFFF", FontWeights.SemiBold); t.HorizontalAlignment = HorizontalAlignment.Center; t.VerticalAlignment = VerticalAlignment.Center;
        g.Children.Add(t); avatars.Add(g); return g;
    }
    void UpdateAvatars()
    {
        var img = File.Exists(Sys.P("avatar.jpg")) ? ReadBmp(Sys.P("avatar.jpg"), 160) : null;
        foreach (var g in avatars)
        {
            var e = (Ellipse)g.Children[0]; var t = (TextBlock)g.Children[1];
            if (img != null) { e.Fill = new ImageBrush(img) { Stretch = Stretch.UniformToFill }; t.Text = ""; }
            else { e.Fill = Br("#66FFFFFF"); t.Text = Initials(Name()); }
        }
    }

    // ---------------- build ----------------
    Border prev; TextBlock pDate, pTime, pName; Border pBox;
    Dictionary<string, Border> dots = new Dictionary<string, Border>();
    Dictionary<string, Button> stepBtns = new Dictionary<string, Button>();
    TextBlock faceHint, wallHint; WrapPanel camWrap; Grid oldRow, facePwRow; Button removePwBtn;
    PasswordBox oldPw, newPw, newPw2, facePw;
    bool camsLoaded;

    void Build()
    {
        style = new Dictionary<string, object> { { "font", "Rounded" }, { "weight", "SemiBold" }, { "color", "Glass" }, { "box", "Frosted" } };
        try
        {
            var loaded = json.Deserialize<Dictionary<string, object>>(File.ReadAllText(Sys.P("style.json")));
            foreach (var kv in loaded) style[kv.Key] = kv.Value;
        }
        catch { }

        using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream("Settings.xaml")) win = (Window)XamlReader.Load(s);
        win.SourceInitialized += delegate {   // Windows 11 rounded corners + shadow (ignored on Windows 10)
            int round = 2; DwmSetWindowAttribute(new System.Windows.Interop.WindowInteropHelper(win).Handle, 33, ref round, 4); };
        nav = F<StackPanel>("Nav"); pageHost = F<Grid>("Pages");
        F<Ellipse>("CloseBtn").MouseLeftButtonUp += delegate { win.Close(); };
        F<Ellipse>("MinBtn").MouseLeftButtonUp += delegate { win.WindowState = WindowState.Minimized; };
        F<Border>("Side").MouseLeftButtonDown += (o, e) => { if (!(e.OriginalSource is Ellipse)) try { win.DragMove(); } catch { } };
        F<TextBlock>("Ver").Text = "Version " + version.Split('+')[0];
        try
        {
            var ico = new BitmapImage(); ico.BeginInit(); ico.StreamSource = Assembly.GetExecutingAssembly().GetManifestResourceStream("icon.png"); ico.CacheOption = BitmapCacheOption.OnLoad; ico.EndInit();
            F<Image>("Logo").Source = ico; win.Icon = ico;
        }
        catch { }

        Sys.Off = !On("enabled");
        BuildStart(); bootSw.IsEnabled = winlSw.IsEnabled = !Sys.Off; BuildLook(); BuildFace(); BuildIsland(); BuildPassword(); BuildUpdates(); BuildAbout();
        UpdateWall(); UpdateAvatars(); UpdatePreview();
        var tm = new DispatcherTimer(); tm.Interval = TimeSpan.FromSeconds(3);
        tm.Tick += delegate { RefreshStatus(); pTime.Text = DateTime.Now.ToString("HH:mm"); }; tm.Start();
        bool done = Sys.LockPids().Count > 0 && Sys.HasPassword() && Sys.StartsWithWindows();
        ShowPage(done ? "look" : "start");
        RefreshStatus();
    }

    static Border Dot()
    {
        var b = new Border(); b.Width = 24; b.Height = 24; b.CornerRadius = new CornerRadius(12); b.BorderThickness = new Thickness(1.5);
        var t = Tx(G(0xE73E), 12, "#FFFFFF"); t.FontFamily = new FontFamily("Segoe Fluent Icons, Segoe MDL2 Assets");
        t.HorizontalAlignment = HorizontalAlignment.Center; t.VerticalAlignment = VerticalAlignment.Center; b.Child = t; return b;
    }
    static void SetDot(Border d, bool ok)
    {
        d.Background = ok ? Br("#34C759") : Brushes.Transparent; d.BorderBrush = ok ? Br("#34C759") : Br("#636366");
        d.Child.Visibility = ok ? Visibility.Visible : Visibility.Hidden;
    }

    void BuildStart()
    {
        var p = Page("start", 0xE768, "Get started", "Welcome to FakeLock", "A Mac-style lock screen and Dynamic Island for Windows. Finish these steps and you are set.");
        var c = Card(p, null);
        enabledSw = Switch(On("enabled"), sw => SetEnabled(sw.IsChecked == true));
        AddRow(c, "Use FakeLock", "Off stops FakeLock, gives Win + L back to the Windows lock screen, stops it starting with Windows and brings back the WacOS notch. On puts it all back.", enabledSw, Icon(0xE7E8, "#FF9F0A"));
        c = Card(p, "Setup");
        Action<string, string, string, Button> step = (key, title, hint, btn) => { var d = Dot(); AddRow(c, title, hint, btn, d); dots[key] = d; stepBtns[key] = btn; };
        step("run", "FakeLock is running", "It waits quietly in the background and appears when you lock.", Btn("Start", () => {
            if (Sys.Off) { Say("Turn on Use FakeLock first"); return; }
            if (Sys.LockPids().Count > 0) { Sys.StopLock(); Say("Restarting FakeLock..."); } else Say("Starting FakeLock...");
            Sys.StartLock(); RefreshStatus(); }));
        step("pw", "Set a lock password", "Without a password, any key opens the lock.", Btn("Set password", () => { ShowPage("password"); newPw.Focus(); }));
        step("ff", "Install ffmpeg", "Needed for Face ID, screen recording and video wallpapers. About 100 MB.", Btn("Install", () => {
            try
            {
                Process.Start("cmd.exe", "/c title Installing ffmpeg & winget install --id Gyan.FFmpeg -e --accept-source-agreements --accept-package-agreements & echo. & echo Done. Close this window and press Restart in FakeLock. & pause");
                Say("Installing ffmpeg in a new window...");
            }
            catch { Process.Start("https://ffmpeg.org/download.html"); Say("Download ffmpeg and add it to PATH."); }
        }, "Accent"));
        step("face", "Set up Face ID", "Unlock by looking at your webcam.", Btn("Set up", () => ShowPage("face")));

        c = Card(p, "Startup");
        AddRow(c, "Start with Windows", "Run FakeLock in the background when you sign in.", bootSw = Switch(Sys.StartsWithWindows(), sw => {
            Sys.SetStartup(sw.IsChecked == true); sw.IsChecked = Sys.StartsWithWindows(); Say("Start with Windows: " + (sw.IsChecked == true ? "on" : "off")); }), Icon(0xE7E8, "#30D158"));
        AddRow(c, "Use Win + L for FakeLock", "Turns off Windows' own lock so Win + L shows FakeLock instead. Restart FakeLock after changing.", winlSw = Switch(Sys.WinL(), sw => {
            Sys.SetWinL(sw.IsChecked == true); sw.IsChecked = Sys.WinL(); Say("Win + L: " + (sw.IsChecked == true ? "FakeLock" : "Windows lock")); }), Icon(0xE765, "#0A84FF"));
        AddRow(c, "FakeLock lock screen", "Off keeps only the Dynamic Island: Win + L and waking from sleep show the Windows lock screen (or WacOS's Mac one) instead.", Switch(On("lockScreen"), sw => {
            bool on = sw.IsChecked == true; style["lockScreen"] = on; Save();
            if (!on && Sys.WinL()) { Sys.SetWinL(false); winlSw.IsChecked = false; }   // give Win + L back to the real lock screen
            Say("Lock screen: " + (on ? "FakeLock" : "Windows / WacOS")); }), Icon(0xE72E, "#FF9F0A"));
        AddRow(c, "Show FakeLock at logon", "Locks right after Windows signs you in. With Windows auto sign-in this makes FakeLock the only screen at restart, but it is cosmetic: Ctrl + Alt + Del still gets past it. Needs Start with Windows.", Switch(style.ContainsKey("logonLock") && style["logonLock"] is bool && (bool)style["logonLock"], sw => {
            bool on = sw.IsChecked == true; style["logonLock"] = on; Save();
            if (on) { Sys.SetStartup(true); bootSw.IsChecked = Sys.StartsWithWindows(); }   // also moves an older shortcut to FakeLock.exe --logon
            Say("Show FakeLock at logon: " + (on ? "on" : "off")); }), Icon(0xE7E8, "#5E5CE6"));
        var lockBtn = Btn("Lock now", () => { if (Sys.Off) { Say("Turn on Use FakeLock first"); return; } Sys.Request("lock"); Say("Locking..."); }, "Accent");
        lockBtn.Margin = new Thickness(0, 22, 0, 0); lockBtn.Padding = new Thickness(22, 9, 22, 9); lockBtn.HorizontalAlignment = HorizontalAlignment.Left;
        p.Children.Add(lockBtn);
    }

    CheckBox enabledSw, bootSw, winlSw;
    // off: remember what was on, then undo everything FakeLock changed; on: put it back (missing = on)
    void SetEnabled(bool on)
    {
        if (!on)
        {
            style["wasStartup"] = Sys.StartsWithWindows(); style["wasWinL"] = Sys.WinL(); style["enabled"] = false; Save();
            Sys.Off = true; Sys.StopLock(); Sys.SetStartup(false); if (Sys.WinL()) Sys.SetWinL(false); Sys.WacNotch(true);
            Say("FakeLock is off. Win + L uses the Windows lock screen.");
        }
        else
        {
            style["enabled"] = true; Save(); Sys.Off = false;
            if (On("wasStartup")) Sys.SetStartup(true);
            if (On("wasWinL")) Sys.SetWinL(true);
            if (Sys.LockPids().Count == 0) Sys.StartLock();
            Say("FakeLock is on.");
        }
        enabledSw.IsChecked = on; bootSw.IsChecked = Sys.StartsWithWindows(); winlSw.IsChecked = Sys.WinL();
        bootSw.IsEnabled = winlSw.IsEnabled = on;
        RefreshStatus();
    }

    void BuildLook()
    {
        var p = Page("look", 0xE72E, "Lock Screen", "Lock Screen", "Your name, picture, clock and wallpaper.");
        prev = new Border(); prev.Height = 270; prev.CornerRadius = new CornerRadius(12); prev.Margin = new Thickness(0, 18, 0, 0); prev.ClipToBounds = true;
        var pg = new Grid(); prev.Child = pg;
        pg.Children.Add(new System.Windows.Shapes.Rectangle { Fill = Br("#26000000") });
        pg.Children.Add(new Border { Width = 92, Height = 22, CornerRadius = new CornerRadius(11), Background = Brushes.Black, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, 8, 0, 0) });
        var top = new StackPanel { VerticalAlignment = VerticalAlignment.Top, HorizontalAlignment = HorizontalAlignment.Center, Margin = new Thickness(0, 38, 0, 0) };
        pDate = Tx("", 13, null, FontWeights.SemiBold); pDate.HorizontalAlignment = HorizontalAlignment.Center;
        pTime = Tx("", 66); pTime.HorizontalAlignment = HorizontalAlignment.Center; pTime.Margin = new Thickness(0, -6, 0, 0);
        top.Children.Add(pDate); top.Children.Add(pTime); pg.Children.Add(top);
        var bot = new StackPanel { VerticalAlignment = VerticalAlignment.Bottom, HorizontalAlignment = HorizontalAlignment.Center, Margin = new Thickness(0, 0, 0, 18) };
        bot.Children.Add(Avatar(44));
        pName = Tx("", 12, "#FFFFFF", FontWeights.SemiBold); pName.HorizontalAlignment = HorizontalAlignment.Center; pName.Margin = new Thickness(0, 6, 0, 8); bot.Children.Add(pName);
        pBox = new Border { Width = 150, Height = 26, CornerRadius = new CornerRadius(13) };
        var ph = Tx("Enter Password", 11, "#CCFFFFFF"); ph.HorizontalAlignment = HorizontalAlignment.Center; ph.VerticalAlignment = VerticalAlignment.Center; pBox.Child = ph;
        bot.Children.Add(pBox); pg.Children.Add(bot); p.Children.Add(prev);

        var c = Card(p, "Profile");
        var nameBox = new TextBox(); nameBox.Text = Name();
        Action saveName = () => { string t = nameBox.Text.Trim(); if (t.Length > 0 && t != Name()) { File.WriteAllText(Sys.P("name.txt"), t, new UTF8Encoding(true)); UpdatePreview(); UpdateAvatars(); Say("Name saved"); } };
        nameBox.LostFocus += delegate { saveName(); };
        nameBox.KeyDown += (o, e) => { if (e.Key == System.Windows.Input.Key.Return) saveName(); };
        AddRow(c, "Name", "Shown under your picture.", nameBox, Icon(0xE77B, "#8E8E93"));
        AddRow(c, "Picture", "A photo, or your initials.", HStack(
            Btn("Choose photo...", () => { string f = PickFile("Pictures|*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.webp"); if (f != null) { File.Copy(f, Sys.P("avatar.jpg"), true); UpdateAvatars(); Say("Picture saved"); } }),
            Btn("Use initials", () => { try { File.Delete(Sys.P("avatar.jpg")); } catch { } UpdateAvatars(); Say("Using initials"); })), Avatar(28));

        c = Card(p, "Clock");
        AddBlock(c, "Font", Pills("font", Fonts.Select(f => f[0])));
        AddBlock(c, "Thickness", Pills("weight", new[] { "Light", "Regular", "SemiBold", "Bold" }));
        var sw = new WrapPanel();
        foreach (var col in Colors)
        {
            var r = new RadioButton(); r.Style = (Style)Res("Swatch"); r.GroupName = "color"; r.ToolTip = col[0];
            r.Background = col[1].Length > 0 ? Br(col[1]) : GlassBrush(); r.IsChecked = S("color") == col[0];
            string name = col[0]; r.Checked += delegate { style["color"] = name; Save(); }; sw.Children.Add(r);
        }
        AddBlock(c, "Colour", sw);
        AddBlock(c, "Password box", Pills("box", new[] { "Frosted", "Clear", "Dark" }));

        c = Card(p, "Wallpaper");
        var wr = AddRow(c, "Wallpaper", WallText(), HStack(
            Btn("Picture...", () => { string f = PickFile("Pictures|*.jpg;*.jpeg;*.png;*.bmp"); if (f != null) { File.Copy(f, Sys.P("wallpaper.jpg"), true); Del("wallpaper.mp4"); UpdateWall(); Say("Wallpaper saved"); } }),
            Btn("Video...", () => { string f = PickFile("Videos|*.mp4"); if (f != null) { File.Copy(f, Sys.P("wallpaper.mp4"), true); Del("wallpaper.jpg"); UpdateWall(); Say("Video wallpaper saved"); } }),
            Btn("Desktop", () => { Del("wallpaper.jpg"); Del("wallpaper.mp4"); UpdateWall(); Say("Using your desktop wallpaper"); })), Icon(0xE91B, "#FF9F0A"));
        wallHint = wr.Hint;
        AddRow(c, "Play video wallpaper", "Turn off to save battery; the first frame is shown instead.", Switch(On("liveWallpaper"), s => { style["liveWallpaper"] = s.IsChecked == true; Save(); }), Icon(0xE714, "#FF375F"));
    }
    static void Del(string n) { try { File.Delete(Sys.P(n)); } catch { } }
    static string WallText() { return File.Exists(Sys.P("wallpaper.mp4")) ? "Video: wallpaper.mp4" : File.Exists(Sys.P("wallpaper.jpg")) ? "Your picture" : "Same as your desktop"; }
    static string WallSrc()
    {
        if (File.Exists(Sys.P("wallpaper.jpg"))) return Sys.P("wallpaper.jpg");
        try { using (var k = Registry.CurrentUser.OpenSubKey(@"Control Panel\Desktop")) { string w = k == null ? null : k.GetValue("WallPaper") as string; if (!string.IsNullOrEmpty(w) && File.Exists(w)) return w; } } catch { }
        return null;
    }
    void UpdateWall()
    {
        if (wallHint != null) { wallHint.Text = WallText(); wallHint.Visibility = Visibility.Visible; }
        string w = WallSrc(); var b = w == null ? null : ReadBmp(w, 900);
        prev.Background = b != null ? (Brush)new ImageBrush(b) { Stretch = Stretch.UniformToFill } : Br("#3A3A3C");
    }
    void UpdatePreview()
    {
        if (pTime == null) return;
        var now = DateTime.Now; pDate.Text = now.ToString("dddd, d MMMM"); pTime.Text = now.ToString("HH:mm");
        var f = Fonts.FirstOrDefault(x => x[0] == S("font")); pTime.FontFamily = new FontFamily(f != null ? f[1] : Fonts[0][1]);
        try { pTime.FontWeight = (FontWeight)new FontWeightConverter().ConvertFromString(S("weight")); } catch { }
        var col = Colors.FirstOrDefault(x => x[0] == S("color"));
        pTime.Foreground = col != null && col[1].Length > 0 ? Br(col[1]) : GlassBrush(); pDate.Foreground = pTime.Foreground;
        pName.Text = Name();
        switch (S("box"))
        {
            case "Clear": pBox.Background = Brushes.Transparent; pBox.BorderBrush = Br("#AAFFFFFF"); pBox.BorderThickness = new Thickness(1); break;
            case "Dark": pBox.Background = Br("#A0000000"); pBox.BorderThickness = new Thickness(0); break;
            default: pBox.Background = Br("#50FFFFFF"); pBox.BorderThickness = new Thickness(0); break;
        }
    }

    void BuildFace()
    {
        var p = Page("face", 0xEB68, "Face ID", "Face ID", "Unlock by looking at your webcam.");
        var c = Card(p, null);
        faceHint = AddRow(c, "Face ID", "Checking...", null, Icon(0xEB68, "#30D158")).Hint;
        AddRow(c, "Scan my face when the lock appears", "Off: click the notch to scan.", Switch(On("faceId"), s => { style["faceId"] = s.IsChecked == true; Save(); }), null);
        AddRow(c, "Unlock as soon as my face matches", "Off: after the scan, press any key or click to open (like the iPhone).", Switch(On("faceAuto"), s => { style["faceAuto"] = s.IsChecked == true; Save(); }), null);
        c = Card(p, "Camera");
        camWrap = new WrapPanel(); camWrap.Children.Add(Tx("Looking for cameras...", 12, "#8E8E93")); AddBlock(c, "Webcam", camWrap);
        c = Card(p, "Manage");
        facePw = new PasswordBox();
        facePwRow = AddRow(c, "Your password", "Needed to change Face ID.", facePw, Icon(0xE72E, "#8E8E93")).Grid;
        Action<string, string> send = (r, msg) => {
            if (Sys.Ffmpeg() == null) { Say("Install ffmpeg first"); return; }
            if (!Sys.CheckPassword(facePw.Password)) { Say("Wrong password"); return; }
            Sys.Request(r); Say(msg);
        };
        AddRow(c, "Face ID actions", "Set up opens the lock screen and scans your face from 4 directions.", HStack(
            Btn("Set up", () => send("faceSetup", "Opening Face ID setup..."), "Accent"),
            Btn("Test", () => send("faceTest", "Locking to test Face ID...")),
            Btn("Reset", () => send("faceReset", "Face ID reset"), "Danger")), null);
        var n = Tx("Face ID here is 2D and has no liveness check: a photo of you can open it. It is for looks, not security.", 11.5, "#8E8E93");
        n.Margin = new Thickness(6, 12, 0, 0); p.Children.Add(n);
    }
    void ShowCameras(List<string> cams, bool ff)
    {
        camWrap.Children.Clear();
        if (cams.Count == 0) { camWrap.Children.Add(Tx(ff ? "No camera found." : "Install ffmpeg first (Get started).", 12, "#8E8E93")); return; }
        if (!cams.Contains(S("camera"))) { style["camera"] = cams[0]; Save(); }
        foreach (string cam in cams)
        {
            var r = new RadioButton(); r.Style = (Style)Res("Pill"); r.GroupName = "cam"; r.Content = cam; r.IsChecked = S("camera") == cam;
            string name = cam; r.Checked += delegate { style["camera"] = name; Save(); Say("Camera: " + name); }; camWrap.Children.Add(r);
        }
    }

    void BuildIsland()
    {
        var p = Page("island", 0xE8A1, "Dynamic Island", "Dynamic Island", "Pick what the notch shows while you use your PC.");
        var c = Card(p, null);
        AddRow(c, "Dynamic Island", "Off hides the whole notch on the desktop. The lock screen keeps its own.", Switch(On("notch"), s => {
            style["notch"] = s.IsChecked == true; Save(); Say("Dynamic Island: " + (s.IsChecked == true ? "on" : "off")); }), Icon(0xE8A1, "#FFFFFF"));
        // shape is read once at start, so FakeLock restarts to switch (in the background: nothing locks)
        AddRow(c, "Island shape", "On: a floating pill just below the top edge, like the iPhone. Off: the notch hangs from the top edge. Both end at the same height, so neither covers more of your screen.",
            Switch(style.ContainsKey("shape") && (style["shape"] as string) == "island", s => {
                style["shape"] = s.IsChecked == true ? "island" : "notch"; Save();
                if (!Sys.Off && Sys.LockPids().Count > 0) { Sys.StopLock(); Sys.StartLock(); }
                Say("Shape: " + (s.IsChecked == true ? "island" : "notch")); }), Icon(0xE91F, "#FFFFFF"));
        c = Card(p, "Live activities");
        object[][] feats = {
            new object[] { "volume", "Volume and brightness", "Level pills, Silent / Ring", 0xE767, "#0A84FF" },
            new object[] { "media", "Now playing", "Song, cover art and controls", 0xE8D6, "#FF2D55" },
            new object[] { "devices", "Earbuds and Bluetooth", "Connect, disconnect and battery", 0xE702, "#5E5CE6" },
            new object[] { "battery", "Battery and power mode", "Charging, low battery, Fn + Q modes", 0xE83F, "#34C759" },
            new object[] { "network", "Wi-Fi and VPN", "Connected and disconnected", 0xE701, "#0A84FF" },
            new object[] { "keyboard", "Caps Lock and input language", "Keyboard changes", 0xE765, "#8E8E93" },
            new object[] { "clipboard", "Copied", "When you copy text or a picture", 0xE8C8, "#FF9F0A" },
            new object[] { "progress", "Downloads and file copies", "Progress ring and done tick", 0xE896, "#30D158" },
            new object[] { "agents", "AI agents", "Claude Code / Gemini CLI working, needs approval, done", 0xE99A, "#BF5AF2" },
            new object[] { "notifications", "Notifications", "App icon bubble on new notifications", 0xEA8F, "#FF453A" } };
        foreach (var ft in feats)
        {
            string key = (string)ft[0], label = (string)ft[1];
            AddRow(c, label, (string)ft[2], Switch(On(key), s => { style[key] = s.IsChecked == true; Save(); Say(label + ": " + (s.IsChecked == true ? "on" : "off")); }), Icon((int)ft[3], (string)ft[4]));
        }
        c = Card(p, "Shortcuts");
        AddRow(c, "Screen recording", "Press Ctrl + Alt + R to start and stop. Saved to your Videos folder.", null, Icon(0xE7C8, "#FF3B30"));
    }

    void BuildPassword()
    {
        var p = Page("password", 0xE8D7, "Password", "Password", "The password that opens FakeLock.");
        var c = Card(p, null);
        oldPw = new PasswordBox(); newPw = new PasswordBox(); newPw2 = new PasswordBox();
        oldRow = AddRow(c, "Current password", null, oldPw, null).Grid;
        AddRow(c, "New password", null, newPw, null);
        AddRow(c, "Confirm new password", null, newPw2, null);
        Action clear = () => { oldPw.Password = ""; newPw.Password = ""; newPw2.Password = ""; RefreshStatus(); };
        var save = Btn("Save password", () => {
            if (!Sys.CheckPassword(oldPw.Password)) { Say("Current password is wrong"); return; }
            if (newPw.Password.Length == 0) { Say("Type a new password"); return; }
            if (newPw.Password != newPw2.Password) { Say("The new passwords do not match"); return; }
            File.WriteAllText(Sys.P("password.txt"), Sys.Hash(newPw.Password), Encoding.ASCII); clear(); Say("Password saved");
        }, "Accent");
        removePwBtn = Btn("Remove password", () => {
            if (!Sys.CheckPassword(oldPw.Password)) { Say("Current password is wrong"); return; }
            Del("password.txt"); clear(); Say("Password removed");
        }, "Danger");
        save.Margin = new Thickness(0);
        var btns = HStack(save, removePwBtn); btns.Margin = new Thickness(0, 14, 0, 0); p.Children.Add(btns);
        var n = Tx("FakeLock is a cosmetic lock, not real security: Ctrl + Alt + Del still works and the password is stored as a plain SHA-256 hash. Don't reuse an important password.", 11.5, "#8E8E93");
        n.Margin = new Thickness(6, 14, 0, 0); p.Children.Add(n);
    }

    // ---------------- updates: GitHub Releases ----------------
    TextBlock updText, updNotes; Button updBtn; string updUrl, updSha;
    void BuildUpdates()
    {
        var p = Page("updates", 0xE895, "Updates", "Updates", "Get the newest FakeLock from GitHub.");
        var c = Card(p, null);
        var row = AddRow(c, "FakeLock " + version.Split('+')[0], "Checking for updates...", null, Icon(0xE895, "#0A84FF"));
        updText = row.Hint; updText.Visibility = Visibility.Visible;
        updBtn = Btn("Check again", () => CheckUpdate(), "Btn");
        updBtn.Margin = new Thickness(16, 0, 0, 0); updBtn.VerticalAlignment = VerticalAlignment.Center; Grid.SetColumn(updBtn, 2); row.Grid.Children.Add(updBtn);
        updNotes = Tx("", 12, "#C7C7CC"); updNotes.Margin = new Thickness(6, 16, 0, 0); p.Children.Add(updNotes);
        var n = Tx("Updating keeps your password, Face ID, pictures and settings.", 11.5, "#8E8E93"); n.Margin = new Thickness(6, 12, 0, 0); p.Children.Add(n);
        navs["updates"].Checked += delegate { if (updUrl == null) CheckUpdate(); };
    }
    static Version NumVer(string v) { Version r; return Version.TryParse(Regex.Replace(v ?? "", "^[vV]|[+-].*$", ""), out r) ? r : null; }
    void CheckUpdate()
    {
        if (version == "dev") { updText.Text = "Running from the source folder: update it with git pull, then run installer\\build.ps1."; updBtn.Visibility = Visibility.Collapsed; return; }
        updText.Text = "Checking for updates..."; updBtn.IsEnabled = false;
        Task.Run(() => {
            string tag = null, notes = "", url = null, sha = null, err = null;
            try
            {
                System.Net.ServicePointManager.SecurityProtocol |= System.Net.SecurityProtocolType.Tls12;
                using (var wc = new System.Net.WebClient())
                {
                    wc.Headers.Add("User-Agent", "FakeLock-Updater"); wc.Encoding = Encoding.UTF8;
                    var rel = json.Deserialize<Dictionary<string, object>>(wc.DownloadString("https://api.github.com/repos/lamjs06/FakeLock/releases/latest"));
                    tag = rel["tag_name"] as string; notes = rel.ContainsKey("body") ? rel["body"] as string ?? "" : "";
                    foreach (Dictionary<string, object> a in (System.Collections.ArrayList)rel["assets"])
                        if (string.Equals(a["name"] as string, "FakeLock.exe", StringComparison.OrdinalIgnoreCase)) { url = a["browser_download_url"] as string; sha = a.ContainsKey("digest") ? a["digest"] as string : null; }
                }
            }
            catch (Exception e) { err = e.Message; }
            win.Dispatcher.BeginInvoke(new Action(() => {
                updBtn.IsEnabled = true;
                Version cur = NumVer(version), latest = NumVer(tag);
                if (err != null) { updText.Text = "Could not check: " + err; return; }
                if (url == null || latest == null || cur == null || latest <= cur)
                { updText.Text = "You have the latest version" + (tag != null ? " (" + tag + ")." : "."); updNotes.Text = ""; SetUpdBtn("Check again", () => CheckUpdate(), "Btn"); return; }
                updUrl = url; updSha = sha; updText.Text = "FakeLock " + tag + " is available.";
                updNotes.Text = Regex.Replace(notes, @"(?m)^#+\s*|\*\*|`|^>\s*|🤖.*$", "").Trim();
                SetUpdBtn("Update now", () => InstallUpdate(), "Accent");
            }));
        });
    }
    void SetUpdBtn(string text, Action click, string kind)
    {
        var g = (Grid)updBtn.Parent; g.Children.Remove(updBtn);
        updBtn = Btn(text, click, kind); updBtn.Margin = new Thickness(16, 0, 0, 0); updBtn.VerticalAlignment = VerticalAlignment.Center; Grid.SetColumn(updBtn, 2); g.Children.Add(updBtn);
    }
    void InstallUpdate()
    {
        updBtn.IsEnabled = false; updText.Text = "Downloading...";
        string tmp = IOPath.Combine(IOPath.GetTempPath(), "FakeLock-update.exe"); string url = updUrl, want = updSha;
        Task.Run(() => {
            string err = null;
            try
            {
                using (var wc = new System.Net.WebClient()) { wc.Headers.Add("User-Agent", "FakeLock-Updater"); wc.DownloadFile(url, tmp); }
                // verify the download against GitHub's published SHA-256 before running it (blocks a tampered release)
                if (!string.IsNullOrEmpty(want))
                {
                    string got;
                    using (var fs = File.OpenRead(tmp))
                    using (var sha = System.Security.Cryptography.SHA256.Create())
                        got = "sha256:" + BitConverter.ToString(sha.ComputeHash(fs)).Replace("-", "").ToLowerInvariant();
                    if (!string.Equals(got, want.Trim(), StringComparison.OrdinalIgnoreCase))
                    { try { File.Delete(tmp); } catch { } err = "Update rejected: checksum mismatch. Download does not match the published release."; }
                }
            }
            catch (Exception e) { err = e.Message; }
            win.Dispatcher.BeginInvoke(new Action(() => {
                if (err != null) { updText.Text = "Download failed: " + err; updBtn.IsEnabled = true; return; }
                // the new exe installs over this one (it waits for us to exit), restarts the lock and reopens Settings
                Process.Start(tmp); Application.Current.Shutdown();
            }));
        });
    }

    void BuildAbout()
    {
        const string repo = "https://github.com/lamjs06/FakeLock";
        var p = Page("about", 0xE946, "About", "About", "FakeLock " + version);
        var c = Card(p, null);
        AddRow(c, "FakeLock folder", Sys.Root, Btn("Open", () => Process.Start("explorer.exe", Sys.Root)), Icon(0xE8B7, "#0A84FF"));
        AddRow(c, "Log", "What FakeLock did, for troubleshooting.", Btn("Open log", () => { if (File.Exists(Sys.P("log.txt"))) Process.Start("notepad.exe", Sys.P("log.txt")); else Say("No log yet"); }), Icon(0xE9D9, "#8E8E93"));
        AddRow(c, "Source code and updates", repo, Btn("GitHub", () => Process.Start(repo)), Icon(0xE943, "#3A3A3C"));
        AddRow(c, "Built on WacOS", "The macOS-style desktop for Windows by renzyxx.", Btn("WacOS", () => Process.Start("https://github.com/renzyxx/WacOS")), Icon(0xE7F4, "#5E5CE6"));
        c = Card(p, "Remove");
        AddRow(c, "Uninstall FakeLock", "Stops it and removes it from this PC.", Btn("Uninstall", () => { if (Sys.Uninstall()) win.Close(); }, "Danger"), Icon(0xE74D, "#FF453A"));
    }

    // ---------------- live status (checks run off the UI thread) ----------------
    bool refreshing;
    void RefreshStatus()
    {
        if (refreshing) return; refreshing = true;
        bool needCams = !camsLoaded;
        Task.Run(() => {
            bool run = Sys.LockPids().Count > 0; bool ff = Sys.Ffmpeg() != null;
            bool pw = Sys.HasPassword(); bool face = File.Exists(Sys.P("face.dat"));
            List<string> cams = needCams ? Sys.Cameras() : null;
            win.Dispatcher.BeginInvoke(new Action(() => {
                refreshing = false;
                F<Ellipse>("RunDot").Fill = Br(run ? "#34C759" : "#8E8E93"); F<TextBlock>("RunText").Text = run ? "FakeLock is running" : Sys.Off ? "FakeLock is off" : "FakeLock is stopped";
                SetDot(dots["run"], run); stepBtns["run"].Content = run ? "Restart" : "Start";
                SetDot(dots["pw"], pw); stepBtns["pw"].Content = pw ? "Change" : "Set password";
                SetDot(dots["ff"], ff); stepBtns["ff"].Visibility = ff ? Visibility.Collapsed : Visibility.Visible;
                SetDot(dots["face"], face); stepBtns["face"].Content = face ? "Manage" : "Set up";
                faceHint.Text = !ff ? "Needs ffmpeg (see Get started)." : face ? "Set up. You can unlock with your face." : "Not set up yet.";
                var pv = pw ? Visibility.Visible : Visibility.Collapsed; oldRow.Visibility = pv; removePwBtn.Visibility = pv; facePwRow.Visibility = pv;
                if (cams != null && (ff || !camsLoaded)) { ShowCameras(cams, ff); camsLoaded = ff; }
            }));
        });
    }
}
