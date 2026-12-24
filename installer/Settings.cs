// PlayIsland Settings window (WPF, inside FakeLock.exe). Edits style.json, name.txt, avatar.jpg,
// wallpaper.*, password.txt next to lock.ps1; the running lock.ps1 picks changes up within a second
// (Sync-Settings). Face ID / lock actions go to it as one-shot requests in request.txt.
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
using System.Windows.Automation;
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
    static void AppendLogLine(string line)
    {
        string dir = Root ?? IOPath.GetDirectoryName(Assembly.GetExecutingAssembly().Location);
        try { File.AppendAllText(IOPath.Combine(dir, "log.txt"), line + Environment.NewLine); }
        catch (Exception le) { Trace.WriteLine("FakeLock " + line + " (log.txt: " + le.Message + ")"); }
    }
    // Failures the window doesn't show go to log.txt beside lock.ps1 (the log lock.ps1 writes too).
    public static void Log(string what, Exception e)
    {
        AppendLogLine(DateTime.Now.ToString("MM-dd HH:mm:ss") + " settings: " + what + ": " + e.Message);
    }
    public static void AuditPasswordChange(string action)
    {
        AppendLogLine(DateTime.Now.ToString("MM-dd HH:mm:ss") + " password: " + action);
    }
    public static string InstallDir = IOPath.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "FakeLock");
    static string System32 = Environment.GetFolderPath(Environment.SpecialFolder.System);

    const int PasswordIterations = 150000;
    public static string Hash(string s)
    {
        byte[] salt = new byte[16];
        using (var random = RandomNumberGenerator.Create()) random.GetBytes(salt);
        return HashWithSalt(s, salt, PasswordIterations);
    }
    public static string HashWithSalt(string s, byte[] salt, int iterations)
    {
        if (salt == null || salt.Length != 16) throw new ArgumentException("Password salt must be 16 bytes", "salt");
        if (iterations < 100000 || iterations > 1000000) throw new ArgumentOutOfRangeException("iterations");
        using (var derive = new Rfc2898DeriveBytes(s, salt, iterations))
            return "pbkdf2-sha1$" + iterations.ToString(System.Globalization.CultureInfo.InvariantCulture) + "$" +
                Convert.ToBase64String(salt) + "$" + Convert.ToBase64String(derive.GetBytes(32));
    }
    static string LegacyHash(string s)
    {
        using (var h = SHA256.Create()) return BitConverter.ToString(h.ComputeHash(Encoding.UTF8.GetBytes(s))).Replace("-", "");
    }
    static bool IsLegacyHash(string s) { return s != null && Regex.IsMatch(s, "^[A-Fa-f0-9]{64}$"); }
    static bool FixedTimeEquals(string left, string right)
    {
        if (left == null || right == null || left.Length != right.Length) return false;
        int diff = 0;
        for (int i = 0; i < left.Length; i++) diff |= left[i] ^ right[i];
        return diff == 0;
    }
    static bool FixedTimeEquals(byte[] left, byte[] right)
    {
        if (left == null || right == null || left.Length != right.Length) return false;
        int diff = 0;
        for (int i = 0; i < left.Length; i++) diff |= left[i] ^ right[i];
        return diff == 0;
    }
    public static bool VerifyHash(string password, string stored)
    {
        if (password == null || stored == null) return false;
        if (IsLegacyHash(stored)) return FixedTimeEquals(LegacyHash(password), stored);
        string[] parts = stored.Split('$');
        int iterations;
        if (parts.Length != 4 || parts[0] != "pbkdf2-sha1" ||
            !int.TryParse(parts[1], System.Globalization.NumberStyles.None, System.Globalization.CultureInfo.InvariantCulture, out iterations) ||
            iterations < 100000 || iterations > 1000000) return false;
        byte[] salt, expected;
        try { salt = Convert.FromBase64String(parts[2]); expected = Convert.FromBase64String(parts[3]); }
        catch (FormatException) { return false; }
        if (salt.Length != 16 || expected.Length != 32) return false;
        using (var derive = new Rfc2898DeriveBytes(password, salt, iterations))
            return FixedTimeEquals(derive.GetBytes(expected.Length), expected);
    }
    public static bool IsValidSha256Digest(string digest)
    {
        return Regex.IsMatch(digest ?? "", @"\Asha256:[a-f0-9]{64}\z", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);
    }
    public static bool VerifyUpdateDigest(string path, string digest)
    {
        if (!IsValidSha256Digest(digest)) return false;
        string got;
        using (var fs = File.OpenRead(path))
        using (var sha = SHA256.Create())
            got = "sha256:" + BitConverter.ToString(sha.ComputeHash(fs)).Replace("-", "").ToLowerInvariant();
        return string.Equals(got, digest, StringComparison.OrdinalIgnoreCase);
    }
    public static bool HasPassword() { return File.Exists(P("password.txt")); }
    // The password is optional; without one, any key opens the cosmetic lock as the UI explains.
    public static bool CheckPassword(string pw)
    {
        if (!HasPassword()) return true;
        string stored = File.ReadAllText(P("password.txt")).Trim();
        bool legacy = IsLegacyHash(stored), valid = VerifyHash(pw, stored);
        if (legacy && valid)
        {
            try { File.WriteAllText(P("password.txt"), Hash(pw), Encoding.ASCII); AuditPasswordChange("legacy password hash upgraded"); }
            catch (Exception e) { Log("upgrading legacy password hash", e); }
        }
        return valid;
    }

    public static List<int> LockPids()
    {
        var r = new List<int>();
        try
        {
            using (var q = new ManagementObjectSearcher("SELECT ProcessId, CommandLine FROM Win32_Process WHERE Name='powershell.exe'"))
                foreach (ManagementObject p in q.Get())
                    if ((p["CommandLine"] ?? "").ToString().IndexOf("lock.ps1", StringComparison.OrdinalIgnoreCase) >= 0) r.Add(Convert.ToInt32(p["ProcessId"]));
        }
        catch (Exception e) { Log("listing lock.ps1 processes", e); }
        foreach (var p in Process.GetProcessesByName("FakeLockR")) using (p) r.Add(p.Id);
        return r;
    }
    public static bool Off;   // "Use PlayIsland" switched off: nothing may start the lock
    [System.Runtime.InteropServices.DllImport("user32.dll")] static extern IntPtr FindWindow(string cls, string title);
    [System.Runtime.InteropServices.DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int cmd);
    // lock.ps1 hides the WacOS notch ("Ilha Dinamica") and draws its own; give it back when PlayIsland stops
    public static void WacNotch(bool show) { var h = FindWindow("ShellIlha", null); if (h != IntPtr.Zero) ShowWindow(h, show ? 8 : 0); }
    // FakeLockR.exe is the Rust app; without it the PowerShell one starts
    public static void StartLock() { if (File.Exists(P("FakeLockR.exe"))) { Process.Start(P("FakeLockR.exe")); return; } Process.Start(IOPath.Combine(System32, "wscript.exe"), "\"" + P("launcher.vbs") + "\""); }
    public static void StopLock()
    {
        foreach (int id in LockPids()) try { Process.GetProcessById(id).Kill(); } catch (Exception e) { Log("stopping lock.ps1 (pid " + id + ")", e); }
        System.Threading.Thread.Sleep(400);
    }
    public static void Request(string r)
    {
        if (Off) return;
        if (LockPids().Count == 0) StartLock();   // lock.ps1 reads request.txt once it is up
        File.WriteAllText(P("request.txt"), SignRequest(r), Encoding.ASCII);
    }

    static string SignRequest(string action)
    {
        if (!HasPassword()) return action;
        string key = File.ReadAllText(P("password.txt")).Trim();
        if (key.Length == 0) throw new InvalidDataException("password.txt is empty");
        string ticks = DateTime.UtcNow.Ticks.ToString(System.Globalization.CultureInfo.InvariantCulture);
        string nonce = Guid.NewGuid().ToString("N");
        string payload = "v1\n" + action + "\n" + ticks + "\n" + nonce;
        using (var hmac = new HMACSHA256(Encoding.ASCII.GetBytes(key)))
        {
            string mac = BitConverter.ToString(hmac.ComputeHash(Encoding.UTF8.GetBytes(payload))).Replace("-", "");
            return "v1|" + action + "|" + ticks + "|" + nonce + "|" + mac;
        }
    }

    public static string Ffmpeg()
    {
        string path = Environment.GetEnvironmentVariable("Path", EnvironmentVariableTarget.Machine) + ";" + Environment.GetEnvironmentVariable("Path", EnvironmentVariableTarget.User);
        foreach (string d in path.Split(';'))
        {
            string dir = Environment.ExpandEnvironmentVariables(d.Trim().Trim('"'));
            if (dir.Length == 0 || dir.IndexOfAny(IOPath.GetInvalidPathChars()) >= 0) continue;
            string f = IOPath.Combine(dir, "ffmpeg.exe"); if (File.Exists(f)) return f;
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
        catch (Exception e) { Log("listing cameras with ffmpeg", e); }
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
    static bool HasTask() { return Run("schtasks.exe", "/query /tn FakeLock", false); }
    // Start with Windows is a logon task for this user (no admin needed). The Startup folder is run by Explorer only
    // while it is the shell: with another shell (WacOS) some sign-ins skipped every startup app, PlayIsland too.
    static bool AddTask(string exe)
    {
        string me = System.Security.Principal.WindowsIdentity.GetCurrent().User.Value;   // SID: nothing to escape
        Func<string, string> x = System.Security.SecurityElement.Escape;
        string xml = "<?xml version=\"1.0\" encoding=\"UTF-16\"?><Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">" +
            "<Triggers><LogonTrigger><Enabled>true</Enabled><UserId>" + me + "</UserId></LogonTrigger></Triggers>" +
            "<Principals><Principal id=\"Author\"><UserId>" + me + "</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>" +
            // the defaults skip the task on battery and run it (and the lock it starts) at low CPU and disk priority
            "<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>" +
            "<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>4</Priority></Settings>" +
            "<Actions Context=\"Author\"><Exec><Command>" + x(exe) + "</Command><Arguments>--logon</Arguments><WorkingDirectory>" + x(IOPath.GetDirectoryName(exe)) + "</WorkingDirectory></Exec></Actions></Task>";
        string f = IOPath.Combine(IOPath.GetTempPath(), "FakeLock-task.xml");
        try { File.WriteAllText(f, xml, Encoding.Unicode); return Run("schtasks.exe", "/create /tn FakeLock /xml \"" + f + "\" /f", false); }
        catch (Exception e) { Log("adding the logon task", e); return false; }
        finally { try { File.Delete(f); } catch { } }
    }
    public static bool StartsWithWindows() { return File.Exists(StartLnk) || HasTask(); }
    public static void SetStartup(bool on)
    {
        // FakeLock.exe --logon starts the lock and, with Show PlayIsland at logon, covers the desktop until it is up
        string exe = System.Windows.Forms.Application.ExecutablePath;
        if (on && AddTask(exe)) { try { File.Delete(StartLnk); } catch (Exception e) { Log("removing the Startup shortcut", e); } return; }
        if (on)
        {
            // no task (Task Scheduler refused): the Startup folder still works while Explorer is the shell
            Shortcut(StartLnk, exe, "--logon", IOPath.GetDirectoryName(exe));
            // Windows holds Startup-folder apps back a few seconds after sign-in: no wait for this user
            try { using (var k = Registry.CurrentUser.CreateSubKey(@"Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize")) k.SetValue("StartupDelayInMSec", 0, RegistryValueKind.DWord); } catch (Exception e) { Log("turning off the startup delay", e); }
            return;
        }
        try { File.Delete(StartLnk); } catch (Exception e) { Log("removing the Startup shortcut", e); }
        // admin only for a task the old fix.ps1 made elevated
        if (HasTask() && !Run("schtasks.exe", "/delete /tn FakeLock /f", false)) Run("schtasks.exe", "/delete /tn FakeLock /f", true);
    }
    // older versions start from a Startup-folder shortcut: move it to the logon task
    public static void MoveStartupToTask()
    {
        if (File.Exists(StartLnk)) SetStartup(true);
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

    public static void Shortcut(string lnk, string target, string arguments, string workDir, string description = null)
    {
        Type t = Type.GetTypeFromProgID("WScript.Shell");
        object sh = Activator.CreateInstance(t);
        object sc = t.InvokeMember("CreateShortcut", BindingFlags.InvokeMethod, null, sh, new object[] { lnk });
        Type st = sc.GetType();
        st.InvokeMember("TargetPath", BindingFlags.SetProperty, null, sc, new object[] { target });
        st.InvokeMember("Arguments", BindingFlags.SetProperty, null, sc, new object[] { arguments });
        st.InvokeMember("WorkingDirectory", BindingFlags.SetProperty, null, sc, new object[] { workDir });
        if (description != null) st.InvokeMember("Description", BindingFlags.SetProperty, null, sc, new object[] { description });
        st.InvokeMember("Save", BindingFlags.InvokeMethod, null, sc, null);
    }

    public static bool Uninstall()
    {
        if (MessageBox.Show("Remove PlayIsland from this PC?\n\nThis stops it, turns Windows' own Win + L lock back on and deletes your PlayIsland password, Face ID data and pictures.",
                "Uninstall PlayIsland", MessageBoxButton.YesNo, MessageBoxImage.Warning, MessageBoxResult.No) != MessageBoxResult.Yes) return false;
        // the entry in Claude's settings would point at a missing program
        if (File.Exists(P("FakeLockR.exe"))) Run(P("FakeLockR.exe"), "--approve off", false);
        StopLock(); SetStartup(false); if (WinL()) SetWinL(false);
        foreach (string l in new[] { IOPath.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "FakeLock.lnk"), IOPath.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "PlayIsland.lnk"),
                                     IOPath.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "FakeLock.lnk") })
            try { File.Delete(l); } catch (Exception e) { Log("removing " + l, e); }
        try { Registry.CurrentUser.DeleteSubKeyTree(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\FakeLock", false); } catch (Exception e) { Log("removing the Apps & features entry", e); }
        // only ever delete the installed copy, never a dev / git folder
        if (string.Equals(Root.TrimEnd('\\'), InstallDir.TrimEnd('\\'), StringComparison.OrdinalIgnoreCase))
        {
            var psi = new ProcessStartInfo("cmd.exe", "/c timeout /t 2 /nobreak >nul & rmdir /s /q \"" + InstallDir + "\"");
            psi.CreateNoWindow = true; psi.UseShellExecute = false; Process.Start(psi);
        }
        MessageBox.Show("PlayIsland was removed.", "PlayIsland");
        return true;
    }
}

// critically damped spring curve (damping ratio 1, Apple's default): fast start, soft landing, no wobble.
// Same curve as SpringSettle in winl.cs; replaces fixed ease-out and BackEase's fake bounce.
class Settle : EasingFunctionBase
{
    public Settle() { EasingMode = EasingMode.EaseIn; }   // EaseIn = the curve as written
    protected override double EaseInCore(double t) { double w = 8; return (1 - (1 + w * t) * Math.Exp(-w * t)) / (1 - 9 * Math.Exp(-8)); }
    protected override Freezable CreateInstanceCore() { return new Settle(); }
}
partial class SettingsUi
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
        new[] { "Glass", "" }, new[] { "Liquid Glass", "" }, new[] { "White", "#FFFFFF" }, new[] { "Pink", "#FF7AB8" }, new[] { "Orange", "#FFA24D" },
        new[] { "Yellow", "#FFD95A" }, new[] { "Green", "#63E68C" }, new[] { "Blue", "#64BCFF" }, new[] { "Purple", "#BC94FF" } };

    public static void Run(string version)
    {
        var app = new Application();
        var ui = new SettingsUi(); ui.version = version; ui.Build(); if (!ui.style.ContainsKey("tour")) ui.ShowTour();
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
        if (string.IsNullOrEmpty(color)) { }
        else if (color[0] == '#') t.Foreground = Br(color);
        else t.SetResourceReference(TextBlock.ForegroundProperty, color);   // theme token, e.g. "Label2"
        return t;
    }
    // secondary text: 12 pt on the macOS scale, roomy leading for wrapped hints
    static TextBlock Note(string text)
    {
        var t = Tx(text, 12, "Label2"); t.LineHeight = 16; return t;
    }

    // ---------------- theme: follows the Windows app theme (Settings > Personalization > Colors), no in-app switch ----------------
    // name, dark, light. Secondary text #98989D on the dark card #2A2A2C is 4.9:1; #636366 on light #F0F0F2 is 5.0:1.
    static readonly string[][] Tokens = {
        new[] { "Window", "#1E1E20", "#F0F0F2" }, new[] { "Sidebar", "#161618", "#E4E4E7" }, new[] { "Card", "#2A2A2C", "#FFFFFF" },
        new[] { "CardBorder", "#333336", "#DCDCE0" }, new[] { "Separator", "#38383B", "#E5E5EA" }, new[] { "Hairline", "#3A3A3D", "#D1D1D6" },
        new[] { "Label", "#FFFFFF", "#1D1D1F" }, new[] { "Label2", "#98989D", "#636366" }, new[] { "Status", "#232325", "#ECECEF" },
        new[] { "Control", "#3A3A3C", "#E3E3E8" }, new[] { "Overlay", "#FFFFFF", "#000000" }, new[] { "NavHover", "#2A2A2D", "#D6D6DB" },
        new[] { "Track", "#48484A", "#D1D1D6" }, new[] { "Field", "#1C1C1E", "#FFFFFF" }, new[] { "FieldBorder", "#48484A", "#C7C7CC" },
        new[] { "Thumb", "#40FFFFFF", "#40000000" }, new[] { "ToastFill", "#F22C2C2E", "#F5FFFFFF" },
        new[] { "SideGlass", "#33161618", "#40F2F2F5" },   // light tint over the Acrylic backdrop; Theme() makes it opaque when glass is off
        new[] { "DangerText", "#FF6961", "#D70015" }, new[] { "DangerFill", "#3A2224", "#FCE8E8" } };   // red label 5.2:1 / 4.6:1 on its fill
    // the same names on glass: see-through, so the backdrop shows. Label2 is stronger here, the ground under it varies
    static readonly string[][] OnGlass = {
        new[] { "Window", "#B01C1C1F", "#B4F2F2F5" }, new[] { "Card", "#17FFFFFF", "#A8FFFFFF" }, new[] { "Separator", "#1CFFFFFF", "#18000000" }, new[] { "Label2", "#B4B4BA", "#55555A" },
        new[] { "Status", "#1CFFFFFF", "#80FFFFFF" }, new[] { "Control", "#26FFFFFF", "#1A000000" }, new[] { "NavHover", "#1CFFFFFF", "#14000000" }, new[] { "Field", "#40000000", "#B0FFFFFF" },
        new[] { "Track", "#3DFFFFFF", "#30000000" }, new[] { "DangerFill", "#38FF453A", "#26FF3B30" } };
    // the light on the edge of glass: bright on top, thin below
    static Brush RimBrush(bool light)
    {
        var b = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(0, 1) }; byte t = (byte)(light ? 255 : 96), m = (byte)(light ? 90 : 26), e = (byte)(light ? 160 : 52);
        b.GradientStops.Add(new GradientStop(Color.FromArgb(t, 255, 255, 255), 0)); b.GradientStops.Add(new GradientStop(Color.FromArgb(m, 255, 255, 255), 0.4)); b.GradientStops.Add(new GradientStop(Color.FromArgb(e, 255, 255, 255), 1)); b.Freeze(); return b;
    }
    // FAKELOCK_LOOK (light or dark) is for the test pictures
    bool LightTheme()   // the choice of the welcome tour first, then Windows
    {
        object mine; if (style != null && style.TryGetValue("look", out mine) && (mine as string == "light" || mine as string == "dark")) return mine as string == "light";
        string look = Environment.GetEnvironmentVariable("FAKELOCK_LOOK"); if (look != null) return look == "light";
        try { using (var k = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")) { object v = k == null ? null : k.GetValue("AppsUseLightTheme"); return v is int && (int)v == 1; } }
        catch { return false; }
    }
    void Theme()
    {
        bool light = LightTheme();
        foreach (var t in Tokens) win.Resources[t[0]] = Br(light ? t[2] : t[1]);
        win.Resources["Rim"] = win.Resources["CardBorder"]; win.Resources["Accent2"] = Br("#0071E3");
        if (glass) { foreach (var t in OnGlass) win.Resources[t[0]] = Br(light ? t[2] : t[1]); win.Resources["Rim"] = RimBrush(light); }
        if (!glass) win.Resources["SideGlass"] = win.Resources["Sidebar"];   // Windows 10, or Transparency effects off: solid sidebar
        try { int dark = light ? 0 : 1; DwmSetWindowAttribute(new System.Windows.Interop.WindowInteropHelper(win).Handle, 20, ref dark, 4); } catch (Exception e) { Sys.Log("dark window border", e); }
        if (tour != null) TourLook(false);
    }

    // window glass: Windows 11 Acrylic system backdrop (blurs and tints what is behind the window, like macOS's
    // behind-window sidebar material). Honours Settings > Personalization > Colors > Transparency effects.
    bool glass;
    void Glass(IntPtr hwnd)
    {
        glass = false;
        try
        {
            if (!SystemParameters.IsGlassEnabled) return;
            using (var k = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"))
            { object v = k == null ? null : k.GetValue("EnableTransparency"); if (v is int && (int)v == 0) return; }
            var src = System.Windows.Interop.HwndSource.FromHwnd(hwnd);
            int acrylic = 3;   // DWMWA_SYSTEMBACKDROP_TYPE = 38, DWMSBT_TRANSIENTWINDOW (Acrylic); fails before Windows 11 22H2
            if (DwmSetWindowAttribute(hwnd, 38, ref acrylic, 4) != 0) return;
            src.CompositionTarget.BackgroundColor = System.Windows.Media.Colors.Transparent;
            glass = true;
        }
        catch (Exception e) { Sys.Log("acrylic backdrop", e); }
    }

    // ---------------- motion: brief, eased, and off when Windows "Animation effects" is off ----------------
    static bool Motion { get { return SystemParameters.ClientAreaAnimation; } }
    static void Ease(IAnimatable o, DependencyProperty p, double to, int ms, IEasingFunction e)
    {
        if (!Motion || ms <= 0) { o.BeginAnimation(p, null); ((DependencyObject)o).SetValue(p, to); return; }
        var a = new DoubleAnimation(to, TimeSpan.FromMilliseconds(ms)); a.EasingFunction = e ?? new Settle();
        o.BeginAnimation(p, a);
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
        var c = new CheckBox(); c.Style = (Style)Res("Switch"); c.IsChecked = on; c.Click += delegate { click(c); };
        c.Loaded += delegate { Liquid.Switch(c, false); };   // first show: no slide
        RoutedEventHandler h = delegate { Liquid.Switch(c, c.IsVisible); }; c.Checked += h; c.Unchecked += h;
        return c;
    }
    static StackPanel HStack(params UIElement[] els)
    {
        var s = new StackPanel(); s.Orientation = Orientation.Horizontal; foreach (var e in els) s.Children.Add(e); return s;
    }
    Border Icon(int glyph, string bg)
    {
        var b = new Border(); b.Width = 28; b.Height = 28; b.CornerRadius = new CornerRadius(7); b.Background = Br(bg);
        var t = Tx(G(glyph), 14, bg == "#FFFFFF" ? "#1D1D1F" : "#FFFFFF");   // dark glyph on a white tile (was white on white)
        if (bg == "#FFFFFF") { b.BorderThickness = new Thickness(1); b.SetResourceReference(Border.BorderBrushProperty, "Hairline"); }   // white tile keeps its edge on a white card
        t.FontFamily = glyphFont; t.HorizontalAlignment = HorizontalAlignment.Center; t.VerticalAlignment = VerticalAlignment.Center;
        b.Child = t; return b;
    }
    StackPanel Page(string key, int glyph, string label, string title, string sub)
    {
        var rb = new RadioButton(); rb.Style = (Style)Res("Nav"); rb.GroupName = "nav"; AutomationProperties.SetName(rb, label);
        var g = Tx(G(glyph), 14); g.FontFamily = glyphFont; g.Margin = new Thickness(0, 1, 10, 0); g.Width = 18;
        rb.Content = HStack(g, Tx(label, 13, null, FontWeights.Medium));
        rb.Checked += delegate { ShowPage(key); }; nav.Children.Add(rb); navs[key] = rb;
        var sv = new ScrollViewer(); sv.VerticalScrollBarVisibility = ScrollBarVisibility.Auto; sv.Visibility = Visibility.Collapsed; sv.Focusable = false;
        var sp = new StackPanel(); sp.Margin = new Thickness(32, 30, 32, 36); sv.Content = sp;
        sp.RenderTransform = new TranslateTransform();
        sp.Children.Add(Tx(title, 26, "Label", FontWeights.Bold));
        var s = Tx(sub, 13, "Label2"); s.LineHeight = 18; s.Margin = new Thickness(0, 4, 0, 4); sp.Children.Add(s);
        pageHost.Children.Add(sv); pages[key] = sv; return sp;
    }
    string shown;
    void ShowPage(string key)
    {
        foreach (var kv in pages) kv.Value.Visibility = kv.Key == key ? Visibility.Visible : Visibility.Collapsed;
        if (navs[key].IsChecked != true) navs[key].IsChecked = true;
        if (shown == key) return;
        // new page settles in: short fade and 6 px rise (skipped when animations are off)
        var sv = pages[key]; var sp = (FrameworkElement)sv.Content; sv.ScrollToTop();
        if (shown != null && Motion)
        {
            var tt = (TranslateTransform)sp.RenderTransform;
            sv.BeginAnimation(UIElement.OpacityProperty, null); tt.BeginAnimation(TranslateTransform.YProperty, null);   // drop the held end value of the last visit
            sv.Opacity = 0; tt.Y = 6;
            Ease(sv, UIElement.OpacityProperty, 1, 180, null);
            Ease((TranslateTransform)sp.RenderTransform, TranslateTransform.YProperty, 0, 240, null);
        }
        shown = key;
    }
    static StackPanel Card(StackPanel page, string title)
    {
        // macOS grouped-form header: 13 pt semibold in title case, not iOS small caps
        if (!string.IsNullOrEmpty(title)) { var h = Tx(title, 13, "Label", FontWeights.SemiBold); h.Margin = new Thickness(4, 24, 0, 8); page.Children.Add(h); }
        var b = new Border(); b.CornerRadius = new CornerRadius(16); b.BorderThickness = new Thickness(1);
        b.SetResourceReference(Border.BackgroundProperty, "Card"); b.SetResourceReference(Border.BorderBrushProperty, "Rim");
        if (string.IsNullOrEmpty(title)) b.Margin = new Thickness(0, 18, 0, 0);
        var sp = new StackPanel(); b.Child = sp; page.Children.Add(b); return sp;
    }
    static void Sep(StackPanel card)
    {
        if (card.Children.Count == 0) return;
        var s = new Border(); s.Height = 1; s.SetResourceReference(Border.BackgroundProperty, "Separator"); s.Margin = new Thickness(14, 0, 0, 0); card.Children.Add(s);
    }
    class Row { public Grid Grid; public TextBlock Hint; }
    static Row AddRow(StackPanel card, string title, string hint, FrameworkElement control, FrameworkElement icon)
    {
        Sep(card);
        var g = new Grid(); g.Margin = new Thickness(14, 11, 14, 11); g.MinHeight = 28;
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        if (icon != null)
        {   // centre narrower marks (24 px step dots) in the 28 px icon column so every title starts at the same x
            double pad = double.IsNaN(icon.Width) ? 0 : Math.Max(0, (28 - icon.Width) / 2);
            icon.Margin = new Thickness(pad, 0, 12 + pad, 0); icon.VerticalAlignment = VerticalAlignment.Center; g.Children.Add(icon);
        }
        var tx = new StackPanel(); tx.VerticalAlignment = VerticalAlignment.Center; Grid.SetColumn(tx, 1);
        tx.Children.Add(Tx(title, 13));
        var h = Note(hint ?? ""); h.Margin = new Thickness(0, 2, 0, 0); if (string.IsNullOrEmpty(hint)) h.Visibility = Visibility.Collapsed;
        tx.Children.Add(h); g.Children.Add(tx);
        if (control != null)
        {
            control.VerticalAlignment = VerticalAlignment.Center; control.Margin = new Thickness(16, 0, 0, 0); Grid.SetColumn(control, 2); g.Children.Add(control);
            if (string.IsNullOrEmpty(AutomationProperties.GetName(control))) AutomationProperties.SetName(control, title);   // screen readers hear the row title
        }
        card.Children.Add(g);
        return new Row { Grid = g, Hint = h };
    }
    static void AddBlock(StackPanel card, string title, FrameworkElement control)
    {
        Sep(card);
        var sp = new StackPanel(); sp.Margin = new Thickness(14, 11, 14, 8);
        sp.Children.Add(Tx(title, 13)); control.Margin = new Thickness(0, 9, 0, 0); sp.Children.Add(control); card.Children.Add(sp);
    }
    FrameworkElement Pills(string key, IEnumerable<string> options)
    {
        var w = new WrapPanel();
        foreach (string o in options)
        {
            var r = new RadioButton(); r.Style = (Style)Res("Pill"); r.GroupName = key; r.Content = o; r.IsChecked = S(key) == o;
            string opt = o; r.Checked += delegate { style[key] = opt; Save(); };
            w.Children.Add(r);
        }
        return Liquid.Choice(w, "Accent2", 0);
    }
    // destructive actions: warning with Cancel as the default button
    bool Confirm(string title, string body)
    {
        return MessageBox.Show(win, body, title, MessageBoxButton.OKCancel, MessageBoxImage.Warning, MessageBoxResult.Cancel) == MessageBoxResult.OK;
    }
    void Say(string t)
    {
        F<TextBlock>("ToastText").Text = t;
        var toast = F<Border>("Toast"); var tt = (TranslateTransform)toast.RenderTransform;
        if (!Motion) { toast.BeginAnimation(UIElement.OpacityProperty, null); toast.Opacity = 1; tt.Y = 0; sayTimer.Stop(); sayTimer.Start(); return; }
        // rises 8 px while fading in (eased), holds, then fades out
        var ease = new Settle();
        var a = new DoubleAnimationUsingKeyFrames();
        foreach (var k in new[] { new[] { 0.0, 0 }, new[] { 200.0, 1 }, new[] { 2400.0, 1 }, new[] { 2800.0, 0 } })
            a.KeyFrames.Add(new EasingDoubleKeyFrame(k[1], KeyTime.FromTimeSpan(TimeSpan.FromMilliseconds(k[0])), ease));
        toast.BeginAnimation(UIElement.OpacityProperty, a);
        var y = new DoubleAnimation(8, 0, TimeSpan.FromMilliseconds(260)); y.EasingFunction = ease; tt.BeginAnimation(TranslateTransform.YProperty, y);
    }
    DispatcherTimer sayTimer;   // reduced motion: toast shows, then hides without a fade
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
    // swatch / preview stand-in for the Liquid Glass clock (the real one shows the blurred wallpaper through the digits)
    // face.dat from the current Face ID (header -3.0); an older file needs setting up again
    static bool FaceSaved()
    {
        try { using (var r = new BinaryReader(File.OpenRead(Sys.P("face.dat")))) return r.ReadDouble() == -3.0; } catch { return false; }
    }
    static Brush LiquidBrush()
    {
        var g = new LinearGradientBrush(); g.StartPoint = new Point(0, 0); g.EndPoint = new Point(0, 1);
        g.GradientStops.Add(new GradientStop(Color.FromArgb(200, 255, 255, 255), 0));
        g.GradientStops.Add(new GradientStop(Color.FromArgb(70, 200, 220, 255), 0.5));
        g.GradientStops.Add(new GradientStop(Color.FromArgb(140, 255, 255, 255), 1)); return g;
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
            else { e.Fill = Br(g.Width < 40 ? "#6E6E73" : "#66FFFFFF"); t.Text = Initials(Name()); }   // solid grey on cards (white initials 5.1:1), glassy only on the wallpaper preview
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
        if (File.Exists(Sys.P("style.json")))
            try
            {
                var loaded = json.Deserialize<Dictionary<string, object>>(File.ReadAllText(Sys.P("style.json")));
                foreach (var kv in loaded) style[kv.Key] = kv.Value;
            }
            catch (Exception e) { Sys.Log("style.json unreadable, using defaults", e); }

        using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream("Settings.xaml")) win = (Window)XamlReader.Load(s);
        win.SourceInitialized += delegate {   // Windows 11 rounded corners + shadow (ignored on Windows 10)
            var hwnd = new System.Windows.Interop.WindowInteropHelper(win).Handle;
            int round = 2; DwmSetWindowAttribute(hwnd, 33, ref round, 4);
            Glass(hwnd); Theme(); };
        Liquid.Buttons(); nav = F<StackPanel>("Nav"); { var side = (DockPanel)nav.Parent; side.Children.Remove(nav); side.Children.Add(Liquid.Choice(nav, "Accent2", 10)); } pageHost = F<Grid>("Pages");
        Theme(); win.SourceInitialized += delegate { Theme(); };
        SystemEvents.UserPreferenceChanged += (o, e) => { if (e.Category == UserPreferenceCategory.General) win.Dispatcher.BeginInvoke(new Action(() => { Glass(new System.Windows.Interop.WindowInteropHelper(win).Handle); Theme(); })); };   // live light / dark and transparency switch
        sayTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(2600) };
        sayTimer.Tick += delegate { sayTimer.Stop(); F<Border>("Toast").Opacity = 0; };
        F<Button>("CloseBtn").Click += delegate { win.Close(); };
        F<Button>("MinBtn").Click += delegate { win.WindowState = WindowState.Minimized; };
        win.KeyDown += (o, e) => {   // standard window shortcuts
            if (System.Windows.Input.Keyboard.Modifiers != System.Windows.Input.ModifierKeys.Control) return;
            if (e.Key == System.Windows.Input.Key.W) { win.Close(); e.Handled = true; }
            else if (e.Key == System.Windows.Input.Key.M) { win.WindowState = WindowState.Minimized; e.Handled = true; }
        };
        F<Border>("Side").MouseLeftButtonDown += (o, e) => { if (!(e.OriginalSource is Ellipse) && e.LeftButton == System.Windows.Input.MouseButtonState.Pressed) win.DragMove(); };
        F<TextBlock>("Ver").Text = "Version " + version.Split('+')[0];
        try
        {
            var ico = new BitmapImage(); ico.BeginInit(); ico.StreamSource = Assembly.GetExecutingAssembly().GetManifestResourceStream("icon.png"); ico.CacheOption = BitmapCacheOption.OnLoad; ico.EndInit();
            F<Image>("Logo").Source = ico; win.Icon = ico;
        }
        catch (Exception e) { Sys.Log("app icon", e); }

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
        d.Background = ok ? Br("#34C759") : Brushes.Transparent; d.BorderBrush = ok ? Br("#34C759") : Br("#8E8E93");   // 3:1 or more on both card colours
        d.Child.Visibility = ok ? Visibility.Visible : Visibility.Hidden;
    }

    void BuildStart()
    {
        var p = Page("start", 0xE768, "Get started", "Welcome to PlayIsland", "A Mac-style lock screen and Dynamic Island for Windows. Finish these steps and you are set.");
        var c = Card(p, null);
        enabledSw = Switch(On("enabled"), sw => SetEnabled(sw.IsChecked == true));
        AddRow(c, "Use PlayIsland", "Off stops PlayIsland, gives Win + L back to the Windows lock screen, stops it starting with Windows and brings back the WacOS notch. On puts it all back.", enabledSw, Icon(0xE7E8, "#FF9F0A"));
        AddRow(c, "Welcome tour", "A short look at what PlayIsland can do.", Btn("Show", ShowTour), Icon(0xE7BE, "#5E5CE6"));
        c = Card(p, "Setup");
        Action<string, string, string, Button> step = (key, title, hint, btn) => { var d = Dot(); AddRow(c, title, hint, btn, d); dots[key] = d; stepBtns[key] = btn; };
        step("run", "PlayIsland is running", "It waits quietly in the background and appears when you lock.", Btn("Start", () => {
            if (Sys.Off) { Say("Turn on Use PlayIsland first"); return; }
            if (Sys.LockPids().Count > 0) { Sys.StopLock(); Say("Restarting PlayIsland..."); } else Say("Starting PlayIsland...");
            Sys.StartLock(); RefreshStatus(); }));
        step("pw", "Set a lock password", "Without a password, any key opens the lock.", Btn("Set password", () => { ShowPage("password"); newPw.Focus(); }));
        step("ff", "Install ffmpeg", "Needed for Face ID, screen recording and video wallpapers. About 100 MB.", Btn("Install", () => {
            try
            {
                Process.Start("cmd.exe", "/c title Installing ffmpeg & winget install --id Gyan.FFmpeg -e --accept-source-agreements --accept-package-agreements & echo. & echo Done. Close this window and press Restart in PlayIsland. & pause");
                Say("Installing ffmpeg in a new window...");
            }
            catch { Process.Start("https://ffmpeg.org/download.html"); Say("Download ffmpeg and add it to PATH."); }
        }, "Accent"));
        step("face", "Set up Face ID", "Unlock by looking at your webcam.", Btn("Set up", () => ShowPage("face")));

        c = Card(p, "Startup");
        AddRow(c, "Start with Windows", "Run PlayIsland in the background when you sign in.", bootSw = Switch(Sys.StartsWithWindows(), sw => {
            Sys.SetStartup(sw.IsChecked == true); sw.IsChecked = Sys.StartsWithWindows(); Say("Start with Windows: " + (sw.IsChecked == true ? "on" : "off")); }), Icon(0xE7E8, "#30D158"));
        AddRow(c, "Use Win + L for PlayIsland", "Turns off Windows' own lock so Win + L shows PlayIsland instead. Restart PlayIsland after changing.", winlSw = Switch(Sys.WinL(), sw => {
            Sys.SetWinL(sw.IsChecked == true); sw.IsChecked = Sys.WinL(); Say("Win + L: " + (sw.IsChecked == true ? "PlayIsland" : "Windows lock")); }), Icon(0xE765, "#0A84FF"));
        AddRow(c, "PlayIsland lock screen", "Off keeps only the Dynamic Island: Win + L and waking from sleep show the Windows lock screen (or WacOS's Mac one) instead.", Switch(On("lockScreen"), sw => {
            bool on = sw.IsChecked == true; style["lockScreen"] = on; Save();
            if (!on && Sys.WinL()) { Sys.SetWinL(false); winlSw.IsChecked = false; }   // give Win + L back to the real lock screen
            Say("Lock screen: " + (on ? "PlayIsland" : "Windows / WacOS")); }), Icon(0xE72E, "#FF9F0A"));
        AddRow(c, "Show PlayIsland at logon", "Locks right after Windows signs you in. With Windows auto sign-in this makes PlayIsland the only screen at restart, but it is cosmetic: Ctrl + Alt + Del still gets past it. Needs Start with Windows.", Switch(style.ContainsKey("logonLock") && style["logonLock"] is bool && (bool)style["logonLock"], sw => {
            bool on = sw.IsChecked == true; style["logonLock"] = on; Save();
            if (on) { Sys.SetStartup(true); bootSw.IsChecked = Sys.StartsWithWindows(); }   // also moves an older shortcut to FakeLock.exe --logon
            Say("Show PlayIsland at logon: " + (on ? "on" : "off")); }), Icon(0xE7E8, "#5E5CE6"));
        var lockBtn = Btn("Lock now", () => { if (Sys.Off) { Say("Turn on Use PlayIsland first"); return; } Sys.Request("lock"); Say("Locking..."); }, "Accent");
        lockBtn.Margin = new Thickness(0, 22, 0, 0); lockBtn.Padding = new Thickness(22, 9, 22, 9); lockBtn.HorizontalAlignment = HorizontalAlignment.Left;
        p.Children.Add(lockBtn);
    }

    CheckBox enabledSw, bootSw, winlSw;
    // off: remember what was on, then undo everything PlayIsland changed; on: put it back (missing = on)
    void SetEnabled(bool on)
    {
        if (!on)
        {
            style["wasStartup"] = Sys.StartsWithWindows(); style["wasWinL"] = Sys.WinL(); style["enabled"] = false; Save();
            Sys.Off = true; Sys.StopLock(); Sys.SetStartup(false); if (Sys.WinL()) Sys.SetWinL(false); Sys.WacNotch(true);
            Say("PlayIsland is off. Win + L uses the Windows lock screen.");
        }
        else
        {
            style["enabled"] = true; Save(); Sys.Off = false;
            if (On("wasStartup")) Sys.SetStartup(true);
            if (On("wasWinL")) Sys.SetWinL(true);
            if (Sys.LockPids().Count == 0) Sys.StartLock();
            Say("PlayIsland is on.");
        }
        enabledSw.IsChecked = on; bootSw.IsChecked = Sys.StartsWithWindows(); winlSw.IsChecked = Sys.WinL();
        bootSw.IsEnabled = winlSw.IsEnabled = on;
        RefreshStatus();
    }

    void BuildLook()
    {
        var p = Page("look", 0xE72E, "Lock Screen", "Lock Screen", "Your name, picture, clock and wallpaper.");
        prev = new Border(); prev.Height = 270; prev.CornerRadius = new CornerRadius(10); prev.Margin = new Thickness(0, 18, 0, 0); prev.ClipToBounds = true;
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
        var cityBox = new TextBox(); cityBox.Text = S("city"); AutomationProperties.SetName(cityBox, "City");
        Action findCity = () => {
            string q = cityBox.Text.Trim(); if (q == S("city")) return;
            if (q.Length == 0) { style.Remove("city"); style.Remove("lat"); style.Remove("lon"); Save(); Say("Weather is off"); return; }
            Say("Looking for " + q + "...");
            Task.Run(() => {
                Dictionary<string, object> hit = null; string err = null;
                try
                {
                    System.Net.ServicePointManager.SecurityProtocol |= System.Net.SecurityProtocolType.Tls12;
                    using (var wc = new System.Net.WebClient())
                    {
                        wc.Encoding = Encoding.UTF8; var r = json.Deserialize<Dictionary<string, object>>(wc.DownloadString("https://geocoding-api.open-meteo.com/v1/search?count=1&name=" + Uri.EscapeDataString(q.Split(',')[0].Trim())));
                        var l = r.ContainsKey("results") ? r["results"] as System.Collections.ArrayList : null; if (l != null && l.Count > 0) hit = (Dictionary<string, object>)l[0];
                    }
                }
                catch (Exception e) { err = e.Message; }
                win.Dispatcher.BeginInvoke(new Action(() => {
                    if (hit == null) { Say(err != null ? "Could not look it up: " + err : "City not found"); return; }
                    string full = hit["name"] + (hit.ContainsKey("country") ? ", " + hit["country"] : "");
                    style["city"] = full; style["lat"] = hit["latitude"]; style["lon"] = hit["longitude"]; Save(); cityBox.Text = full; Say("Weather for " + full);
                }));
            });
        };
        cityBox.LostFocus += delegate { findCity(); };
        cityBox.KeyDown += (o, e) => { if (e.Key == System.Windows.Input.Key.Return) findCity(); };
        AddRow(c, "City", "For the weather, air quality and sunset. The name goes to open-meteo.com. Empty: off.", cityBox, Icon(0xE753, "#0A84FF"));
        // the secret iCal address: read only, kept in a file of this PC, never shown again
        var calBox = new PasswordBox(); calBox.Width = 150; AutomationProperties.SetName(calBox, "Google Calendar secret address"); string calFile = Sys.P("calendar.txt");
        AddRow(c, "Google Calendar", "Shows your events in the island. In Google Calendar on the web: Settings, your calendar, Integrate calendar, copy \"Secret address in iCal format\". Anyone with this address can read your calendar, so keep it private.", HStack(calBox,
            Btn("Connect", () => {
                string u = calBox.Password.Trim(); Uri uri; if (!Uri.TryCreate(u, UriKind.Absolute, out uri) || uri.Scheme != "https") { Say("Paste the secret address, it starts with https://"); return; }
                Say("Checking the calendar...");
                Task.Run(() => {
                    string err = null;
                    try
                    {
                        System.Net.ServicePointManager.SecurityProtocol |= System.Net.SecurityProtocolType.Tls12;
                        using (var wc = new System.Net.WebClient()) { wc.Encoding = Encoding.UTF8; if (!wc.DownloadString(uri).TrimStart().StartsWith("BEGIN:VCALENDAR")) err = "This address is not a calendar. Copy the one in iCal format"; }
                    }
                    catch (Exception) { err = "Could not read that calendar. Check the address and your internet"; }   // the message could hold the address
                    win.Dispatcher.BeginInvoke(new Action(() => { if (err != null) { Say(err); return; } File.WriteAllText(calFile, u, new UTF8Encoding(false)); calBox.Password = ""; style["calendarAt"] = DateTime.UtcNow.Ticks.ToString(); Save(); Say("Google Calendar is connected"); }));
                });
            }),
            Btn("Disconnect", () => { if (!File.Exists(calFile)) { Say("No calendar is connected"); return; } File.Delete(calFile); style["calendarAt"] = ""; Save(); Say("Google Calendar is disconnected"); })), Icon(0xE787, "#FF453A"));
        AddRow(c, "Picture", "A photo, or your initials.", HStack(
            Btn("Choose photo...", () => { string f = PickFile("Pictures|*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.webp"); if (f != null) { File.Copy(f, Sys.P("avatar.jpg"), true); UpdateAvatars(); Say("Picture saved"); } }),
            Btn("Use initials", () => { try { File.Delete(Sys.P("avatar.jpg")); } catch (Exception ex) { Say("Could not remove the photo: " + ex.Message); return; } UpdateAvatars(); Say("Using initials"); })), Avatar(28));

        c = Card(p, "Clock");
        AddBlock(c, "Font", Pills("font", Fonts.Select(f => f[0])));
        AddBlock(c, "Thickness", Pills("weight", new[] { "Light", "Regular", "SemiBold", "Bold" }));
        var sw = new WrapPanel();
        foreach (var col in Colors)
        {
            var r = new RadioButton(); r.Style = (Style)Res("Swatch"); r.GroupName = "color"; r.ToolTip = col[0]; AutomationProperties.SetName(r, col[0]);
            r.Background = col[1].Length > 0 ? Br(col[1]) : col[0] == "Liquid Glass" ? LiquidBrush() : GlassBrush(); r.IsChecked = S("color") == col[0];
            string name = col[0]; r.Checked += delegate { style["color"] = name; Save(); }; sw.Children.Add(r);
        }
        AddBlock(c, "Colour", Liquid.Choice(sw, null, 0));
        AddBlock(c, "Password box", Pills("box", new[] { "Frosted", "Liquid Glass", "Clear", "Dark" }));

        c = Card(p, "Wallpaper");
        var wr = AddRow(c, "Wallpaper", WallText(), HStack(
            Btn("Picture...", () => { string f = PickFile("Pictures|*.jpg;*.jpeg;*.png;*.bmp"); if (f != null) { File.Copy(f, Sys.P("wallpaper.jpg"), true); Del("wallpaper.mp4"); UpdateWall(); Say("Wallpaper saved"); } }),
            Btn("Video...", () => { string f = PickFile("Videos|*.mp4"); if (f != null) { File.Copy(f, Sys.P("wallpaper.mp4"), true); Del("wallpaper.jpg"); UpdateWall(); Say("Video wallpaper saved"); } }),
            Btn("Desktop", () => { Del("wallpaper.jpg"); Del("wallpaper.mp4"); Del("wallpaper-frame.jpg"); UpdateWall(); Say("Using your desktop wallpaper"); })), Icon(0xE91B, "#FF9F0A"));
        wallHint = wr.Hint;
        AddRow(c, "Play video wallpaper", "Turn off to save battery; the first frame is shown instead.", Switch(On("liveWallpaper"), s => { style["liveWallpaper"] = s.IsChecked == true; Save(); }), Icon(0xE714, "#FF375F"));
    }
    static void Del(string n) { try { File.Delete(Sys.P(n)); } catch (Exception e) { Sys.Log("deleting " + n, e); } }
    static string WallText() { return File.Exists(Sys.P("wallpaper.mp4")) ? "Video: wallpaper.mp4" : File.Exists(Sys.P("wallpaper.jpg")) ? "Your picture" : "Same as your desktop"; }
    static string WallSrc()
    {
        if (File.Exists(Sys.P("wallpaper.jpg"))) return Sys.P("wallpaper.jpg");
        try { using (var k = Registry.CurrentUser.OpenSubKey(@"Control Panel\Desktop")) { string w = k == null ? null : k.GetValue("WallPaper") as string; if (!string.IsNullOrEmpty(w) && File.Exists(w)) return w; } } catch (Exception e) { Sys.Log("reading the desktop wallpaper path", e); }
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
        try { pTime.FontWeight = (FontWeight)new FontWeightConverter().ConvertFromString(S("weight")); } catch { pTime.FontWeight = FontWeights.SemiBold; }   // unknown weight name: the default
        var col = Colors.FirstOrDefault(x => x[0] == S("color"));
        pTime.Foreground = col != null && col[1].Length > 0 ? Br(col[1]) : col != null && col[0] == "Liquid Glass" ? LiquidBrush() : GlassBrush(); pDate.Foreground = pTime.Foreground;
        pName.Text = Name();
        switch (S("box"))
        {
            case "Liquid Glass": pBox.Background = Br("#22FFFFFF"); pBox.BorderBrush = LiquidBrush(); pBox.BorderThickness = new Thickness(1); break;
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
        camWrap = new WrapPanel(); camWrap.Children.Add(Note("Looking for cameras...")); AddBlock(c, "Webcam", Liquid.Choice(camWrap, "Accent2", 0));
        c = Card(p, "Manage");
        facePw = new PasswordBox();
        facePwRow = AddRow(c, "Your password", "Needed to change Face ID.", facePw, Icon(0xE72E, "#8E8E93")).Grid;
        // lock.ps1 accepts: lock, faceSetup, faceTest, faceReset, timerSet, and timer <seconds>.
        Action<string, string> send = (r, msg) => {
            if (Sys.Ffmpeg() == null) { Say("Install ffmpeg first"); return; }
            if (!Sys.CheckPassword(facePw.Password)) { Say("Wrong password"); return; }
            Sys.Request(r); Say(msg);
        };
        AddRow(c, "Face ID actions", "Set up opens the lock screen and scans your face from 4 directions.", HStack(
            Btn("Set up", () => send("faceSetup", "Opening Face ID setup..."), "Accent"),
            Btn("Test", () => send("faceTest", "Locking to test Face ID...")),
            Btn("Reset", () => {
                if (Sys.Ffmpeg() == null) { Say("Install ffmpeg first"); return; }
                if (!Sys.CheckPassword(facePw.Password)) { Say("Wrong password"); return; }
                if (Confirm("Reset Face ID?", "Your saved face is deleted. You can set up Face ID again at any time.")) send("faceReset", "Face ID reset"); }, "Danger")), null);
        var n = Note("Face ID here is 2D and has no liveness check: a photo of you can open it. It is for looks, not security.");
        n.Margin = new Thickness(6, 12, 0, 0); p.Children.Add(n);
    }
    void ShowCameras(List<string> cams, bool ff)
    {
        camWrap.Children.Clear();
        if (cams.Count == 0) { camWrap.Children.Add(Note(ff ? "No camera found." : "Install ffmpeg first (Get started).")); return; }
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
        // shape is read once at start, so PlayIsland restarts to switch (in the background: nothing locks)
        AddRow(c, "Island shape", "On: a floating pill just below the top edge, like the iPhone. Off: the notch hangs from the top edge. Both end at the same height, so neither covers more of your screen.",
            Switch(style.ContainsKey("shape") && (style["shape"] as string) == "island", s => {
                style["shape"] = s.IsChecked == true ? "island" : "notch"; Save();
                if (!Sys.Off && Sys.LockPids().Count > 0) { Sys.StopLock(); Sys.StartLock(); }
                Say("Shape: " + (s.IsChecked == true ? "island" : "notch")); }), Icon(0xE91F, "#FFFFFF"));
        // island height and up/down nudge, for menu bars that differ per PC; read at start, so PlayIsland restarts on release
        Func<string, double, double, double, string, FrameworkElement> slide = (key, min, max, def, unit) => {
            var sl = new Slider(); sl.Minimum = min; sl.Maximum = max; sl.Width = 180; sl.IsSnapToTickEnabled = true; sl.TickFrequency = 1; Liquid.Slide(sl);
            sl.Value = style.ContainsKey(key) ? Convert.ToDouble(style[key]) : def;
            var t = new TextBlock(); t.Width = 48; t.Margin = new Thickness(10, 0, 0, 0); t.VerticalAlignment = VerticalAlignment.Center; t.Text = sl.Value + unit;
            sl.ValueChanged += delegate { t.Text = sl.Value + unit; };
            sl.PreviewMouseLeftButtonUp += delegate { style[key] = sl.Value; Save(); if (!Sys.Off && Sys.LockPids().Count > 0) { Sys.StopLock(); Sys.StartLock(); } };
            sl.LostKeyboardFocus += delegate { if (!style.ContainsKey(key) || Convert.ToDouble(style[key]) != sl.Value) { style[key] = sl.Value; Save(); if (!Sys.Off && Sys.LockPids().Count > 0) { Sys.StopLock(); Sys.StartLock(); } } };
            return HStack(sl, t); };
        AddRow(c, "Island height", "Size of the island compared to the menu bar. PlayIsland restarts in the background to apply.", slide("islandHeight", 60, 140, 100, "%"), Icon(0xE740, "#FFFFFF"));
        AddRow(c, "Island position", "Moves the island up (minus) or down (plus) to center it in your menu bar.", slide("islandOffset", -15, 15, 0, " px"), Icon(0xE8CB, "#FFFFFF"));
        AddRow(c, "Slide away over windows", "The island leaves the screen while a window is under it, so it never covers a tab or a title. It comes back for a new song, a message or a call, and when the mouse rests at the top edge. For Windows without a menu bar at the top.", tuckSw = Switch(Slides(), s => {
            style["tuck"] = s.IsChecked == true; Save(); Say("Slide away: " + (s.IsChecked == true ? "on" : "off")); }), Icon(0xE74A, "#30D158"));
        c = Card(p, "Live activities");
        object[][] feats = {
            new object[] { "glance", "Small facts when nothing runs", "One icon and one value: date, weather or rain, sunset, next event, a low battery", 0xE946, "#64D2FF" },
            new object[] { "volume", "Volume and brightness", "Level pills, Silent / Ring", 0xE767, "#0A84FF" },
            new object[] { "media", "Now playing", "Song, cover art and controls", 0xE8D6, "#FF2D55" },
            new object[] { "devices", "Earbuds and Bluetooth", "Connect, disconnect, battery and sound mode", 0xE702, "#5E5CE6" },
            new object[] { "battery", "Battery and power mode", "Charging, low battery, Fn + Q modes", 0xE83F, "#34C759" },
            new object[] { "network", "Wi-Fi, VPN and internet", "Connected and disconnected, and when only the internet is gone", 0xE701, "#0A84FF" },
            new object[] { "keyboard", "Caps Lock and input language", "Keyboard changes", 0xE765, "#8E8E93" },
            new object[] { "clipboard", "Copied", "The message, and the clipboard page with your last six copies. They stay in memory; only texts you pin are saved, encrypted. Password managers are left out", 0xE8C8, "#FF9F0A" },
            new object[] { "progress", "Downloads and file copies", "Progress ring and done tick", 0xE896, "#30D158" },
            new object[] { "agents", "AI agents", "Claude Code and Copilot progress, Antigravity usage and alerts", 0xE99A, "#BF5AF2" },
            new object[] { "notifications", "Notifications", "App icon bubble on new notifications", 0xEA8F, "#FF453A" },
            new object[] { "codes", "Login codes", "One click copies the code from a notification. The island never shows the digits", 0xE8D7, "#0A84FF" },
            new object[] { "meetings", "Join meetings", "Two minutes before a calendar event with a Google Meet, Zoom or Teams link", 0xE714, "#34C759" },
            new object[] { "reminders", "Reminders", "Press Ctrl + Alt + M and write, for example: call mom 6pm", 0xEA8F, "#FF9F0A" },
            new object[] { "frozen", "Apps that do not respond", "Wait for the app or close it", 0xE7BA, "#FF9F0A" } };
        foreach (var ft in feats)
        {
            string key = (string)ft[0], label = (string)ft[1];
            AddRow(c, label, (string)ft[2], Switch(On(key), s => { style[key] = s.IsChecked == true; Save(); Say(label + ": " + (s.IsChecked == true ? "on" : "off")); }), Icon((int)ft[3], (string)ft[4]));
        }
        object brk; bool breaks = style.TryGetValue("breaks", out brk) && brk is bool && (bool)brk;   // the only one that is off until you want it
        AddRow(c, "Break reminder", "A short message after 50 minutes at the PC without a break", Switch(breaks, s => { style["breaks"] = s.IsChecked == true; Save(); Say("Break reminder: " + (s.IsChecked == true ? "on" : "off")); }), Icon(0xEC32, "#34C759"));
        c = Card(p, "Shortcuts");
        AddRow(c, "Screen recording", "Press Ctrl + Alt + R to start and stop. Saved to your Videos folder.", null, Icon(0xE7C8, "#FF3B30"));
        AddRow(c, "Record screen sound", "Recordings include what your speakers play, not your microphone. A change counts from the next recording.", Switch(On("recSound"), s => {
            style["recSound"] = s.IsChecked == true; Save(); Say("Record screen sound: " + (s.IsChecked == true ? "on" : "off")); }), Icon(0xE767, "#FF3B30"));
    }

    void BuildPassword()
    {
        var p = Page("password", 0xE8D7, "Password", "Password", "The password that opens PlayIsland.");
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
            bool changing = Sys.HasPassword();
            File.WriteAllText(Sys.P("password.txt"), Sys.Hash(newPw.Password), Encoding.ASCII);
            Sys.AuditPasswordChange(changing ? "password changed" : "password set"); clear(); Say("Password saved");
        }, "Accent");
        removePwBtn = Btn("Remove password", () => {
            if (!Sys.CheckPassword(oldPw.Password)) { Say("Current password is wrong"); return; }
            if (!Confirm("Remove your password?", "Until you set a new one, any key opens the lock screen.")) return;
            Del("password.txt");
            if (Sys.HasPassword()) { Say("Password could not be removed; see log.txt"); return; }
            Sys.AuditPasswordChange("password removed"); clear(); Say("Password removed");
        }, "Danger");
        save.Margin = new Thickness(0);
        var btns = HStack(save, removePwBtn); btns.Margin = new Thickness(0, 14, 0, 0); p.Children.Add(btns);
        var n = Note("PlayIsland is a cosmetic lock, not real security: Ctrl + Alt + Del still works and the password is stored as a plain SHA-256 hash. Don't reuse an important password.");
        n.Margin = new Thickness(6, 14, 0, 0); p.Children.Add(n);
    }

    // ---------------- updates: GitHub Releases ----------------
    TextBlock updText, updNotes; Button updBtn; string updUrl, updSha;
    void BuildUpdates()
    {
        var p = Page("updates", 0xE895, "Updates", "Updates", "Get the newest PlayIsland from GitHub.");
        var c = Card(p, null);
        var row = AddRow(c, "PlayIsland " + version.Split('+')[0], "Checking for updates...", null, Icon(0xE895, "#0A84FF"));
        updText = row.Hint; updText.Visibility = Visibility.Visible;
        updBtn = Btn("Check again", () => CheckUpdate(), "Btn");
        updBtn.Margin = new Thickness(16, 0, 0, 0); updBtn.VerticalAlignment = VerticalAlignment.Center; Grid.SetColumn(updBtn, 2); row.Grid.Children.Add(updBtn);
        updNotes = Tx("", 12, "Label"); updNotes.LineHeight = 17; updNotes.Margin = new Thickness(6, 16, 0, 0); p.Children.Add(updNotes);
        var n = Note("Updating keeps your password, Face ID, pictures and settings."); n.Margin = new Thickness(6, 12, 0, 0); p.Children.Add(n);
        navs["updates"].Checked += delegate { if (updUrl == null) CheckUpdate(); };
    }
    static Version NumVer(string v) { Version r; return Version.TryParse(Regex.Replace(v ?? "", "^[vV]|[+-].*$", ""), out r) ? r : null; }
    void CheckUpdate()
    {
        if (version == "dev") { updText.Text = "Running from the source folder: update it with git pull, then run installer\\build.ps1."; updBtn.Visibility = Visibility.Collapsed; return; }
        updUrl = null; updSha = null;
        updText.Text = "Checking for updates..."; updBtn.IsEnabled = false;
        Task.Run(() => {
            string tag = null, notes = "", url = null, sha = null, err = null;
            try
            {
                System.Net.ServicePointManager.SecurityProtocol |= System.Net.SecurityProtocolType.Tls12;
                using (var wc = new System.Net.WebClient())
                {
                    wc.Headers.Add("User-Agent", "FakeLock-Updater"); wc.Encoding = Encoding.UTF8;
                    var rel = json.Deserialize<Dictionary<string, object>>(wc.DownloadString("https://api.github.com/repos/lamjs06/PlayIsland/releases/latest"));
                    tag = rel["tag_name"] as string; notes = rel.ContainsKey("body") ? rel["body"] as string ?? "" : "";
                    foreach (Dictionary<string, object> a in (System.Collections.ArrayList)rel["assets"])
                        if (string.Equals(a["name"] as string, "PlayIsland.exe", StringComparison.OrdinalIgnoreCase)) { url = a["browser_download_url"] as string; sha = a.ContainsKey("digest") ? a["digest"] as string : null; }
                }
            }
            catch (Exception e) { err = e.Message; }
            win.Dispatcher.BeginInvoke(new Action(() => {
                updBtn.IsEnabled = true;
                Version cur = NumVer(version), latest = NumVer(tag);
                if (err != null) { updText.Text = "Could not check: " + err; return; }
                if (url == null || latest == null || cur == null || latest <= cur)
                { updText.Text = "You have the latest version" + (tag != null ? " (" + tag + ")." : "."); updNotes.Text = ""; SetUpdBtn("Check again", () => CheckUpdate(), "Btn"); return; }
                if (!Sys.IsValidSha256Digest(sha))
                {
                    updText.Text = "Update blocked: release is missing a valid SHA-256 digest.";
                    updNotes.Text = ""; SetUpdBtn("Check again", () => CheckUpdate(), "Btn"); return;
                }
                updUrl = url; updSha = sha; updText.Text = "PlayIsland " + tag + " is available.";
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
                if (!Sys.VerifyUpdateDigest(tmp, want))
                {
                    try { File.Delete(tmp); } catch (Exception e) { Sys.Log("deleting the rejected update", e); }
                    err = Sys.IsValidSha256Digest(want)
                        ? "Update rejected: checksum mismatch. Download does not match the published release."
                        : "Update rejected: release is missing a valid SHA-256 digest.";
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
        const string repo = "https://github.com/lamjs06/PlayIsland";
        var p = Page("about", 0xE946, "About", "About", "PlayIsland " + version);
        var c = Card(p, null);
        AddRow(c, "PlayIsland folder", Sys.Root, Btn("Open", () => Process.Start("explorer.exe", Sys.Root)), Icon(0xE8B7, "#0A84FF"));
        AddRow(c, "Log", "What PlayIsland did, for troubleshooting.", Btn("Open log", () => { string log = new[] { "log-rust.txt", "log.txt" }.Select(f => Sys.P(f)).FirstOrDefault(File.Exists); if (log != null) Process.Start("notepad.exe", "\"" + log + "\""); else Say("No log yet"); }), Icon(0xE9D9, "#8E8E93"));
        AddRow(c, "Source code and updates", repo, Btn("GitHub", () => Process.Start(repo)), Icon(0xE943, "#3A3A3C"));
        AddRow(c, "Built on WacOS", "The macOS-style desktop for Windows by renzyxreal.", Btn("WacOS", () => Process.Start("https://github.com/renzyxreal/WacOS")), Icon(0xE7F4, "#5E5CE6"));
        c = Card(p, "Remove");
        AddRow(c, "Uninstall PlayIsland", "Stops it and removes it from this PC.", Btn("Uninstall", () => { if (Sys.Uninstall()) win.Close(); }, "Danger"), Icon(0xE74D, "#FF453A"));
    }

    // ---------------- live status (checks run off the UI thread) ----------------
    bool refreshing;
    void RefreshStatus()
    {
        if (refreshing) return; refreshing = true;
        bool needCams = !camsLoaded;
        Task.Run(() => {
            bool run = Sys.LockPids().Count > 0; bool ff = Sys.Ffmpeg() != null;
            bool pw = Sys.HasPassword(); bool face = FaceSaved();
            List<string> cams = needCams ? Sys.Cameras() : null;
            win.Dispatcher.BeginInvoke(new Action(() => {
                refreshing = false;
                F<Ellipse>("RunDot").Fill = Br(run ? "#34C759" : "#8E8E93"); F<TextBlock>("RunText").Text = run ? "PlayIsland is running" : Sys.Off ? "PlayIsland is off" : "PlayIsland is stopped";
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
