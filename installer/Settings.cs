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

    // auth.rs, winl.cs and lock.ps1 read the same formats. The older ones, "pbkdf2-sha1$..." and a bare SHA-256, are renewed after the next right password
    const string PasswordKind = "pbkdf2-sha256";
    const int PasswordIterations = 600000;
    // the one in .NET needs over a second for this and would hold up the window
    [System.Runtime.InteropServices.DllImport("bcrypt.dll")] static extern int BCryptDeriveKeyPBKDF2(IntPtr prf, byte[] password, int passwordLength, byte[] salt, int saltLength, ulong iterations, byte[] key, int keyLength, int flags);
    static byte[] Derive(string kind, string s, byte[] salt, int iterations)
    {
        byte[] pw = Encoding.UTF8.GetBytes(s), key = new byte[32];
        // the fixed handles of Windows for HMAC-SHA1 and HMAC-SHA256
        int r = BCryptDeriveKeyPBKDF2(new IntPtr(kind == "pbkdf2-sha1" ? 0xA1 : 0xB1), pw, pw.Length, salt, salt.Length, (ulong)iterations, key, key.Length, 0);
        if (r != 0) throw new CryptographicException(r);
        return key;
    }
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
        return PasswordKind + "$" + iterations.ToString(System.Globalization.CultureInfo.InvariantCulture) + "$" +
            Convert.ToBase64String(salt) + "$" + Convert.ToBase64String(Derive(PasswordKind, s, salt, iterations));
    }
    static string LegacyHash(string s)
    {
        using (var h = SHA256.Create()) return BitConverter.ToString(h.ComputeHash(Encoding.UTF8.GetBytes(s))).Replace("-", "");
    }
    // the kind, rounds, salt and result of a PBKDF2 hash, or null
    static object[] HashParts(string stored)
    {
        string[] parts = (stored ?? "").Split('$');
        int iterations;
        if (parts.Length != 4 || (parts[0] != PasswordKind && parts[0] != "pbkdf2-sha1") ||
            !int.TryParse(parts[1], System.Globalization.NumberStyles.None, System.Globalization.CultureInfo.InvariantCulture, out iterations) ||
            iterations < 100000 || iterations > 1000000) return null;
        byte[] salt, expected;
        try { salt = Convert.FromBase64String(parts[2]); expected = Convert.FromBase64String(parts[3]); }
        catch (FormatException) { return null; }
        return salt.Length != 16 || expected.Length != 32 ? null : new object[] { parts[0], iterations, salt, expected };
    }
    // nothing to renew: the kind of today, with at least as many rounds
    static bool IsCurrentHash(string stored) { var p = HashParts(stored); return p != null && (string)p[0] == PasswordKind && (int)p[1] >= PasswordIterations; }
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
        if (IsLegacyHash(stored)) return FixedTimeEquals(LegacyHash(password), stored.ToUpperInvariant());
        var p = HashParts(stored);
        return p != null && FixedTimeEquals(Derive((string)p[0], password, (byte[])p[2], (int)p[1]), (byte[])p[3]);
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
    // as in auth.rs: only a missing file means "no password"
    public static bool HasPassword() { return File.Exists(P("password.txt")); }
    // null: it is there, but Windows does not hand it out now
    public static string StoredPassword()
    {
        try { return File.ReadAllText(P("password.txt")).Trim(); }
        catch (Exception e) { Log("reading password.txt", e); return null; }
    }
    // it is there and holds no hash, so no password can be right
    static bool PasswordDamaged(string stored) { return !IsLegacyHash(stored) && HashParts(stored) == null; }
    [System.Runtime.InteropServices.DllImport("kernel32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode, SetLastError = true)] static extern bool MoveFileExW(string from, string to, int flags);
    // The new file is on the disk before it takes the place of the old one, so a power cut never leaves an empty one. The lock changes the file too
    // (renew in auth.rs), so both take turns. hash null: no password. only: the file must still hold this
    public static bool SavePassword(string hash, string only)
    {
        string f = P("password.txt"), t = P("password.tmp");
        using (var turn = new System.Threading.Mutex(false, "Local\\FakeLockPassword"))
        {
            try { if (!turn.WaitOne(5000)) { AppendLogLine(DateTime.Now.ToString("MM-dd HH:mm:ss") + " settings: password.txt is in use"); return false; } }
            catch (System.Threading.AbandonedMutexException) { }
            try
            {
                if (only != null && (!File.Exists(f) || File.ReadAllText(f).Trim() != only)) return false;
                if (hash == null) { File.Delete(f); return true; }
                byte[] b = Encoding.ASCII.GetBytes(hash);
                using (var s = new FileStream(t, FileMode.Create, FileAccess.Write)) { s.Write(b, 0, b.Length); s.Flush(true); }
                if (!MoveFileExW(t, f, 1 | 8)) throw new System.ComponentModel.Win32Exception();   // replace, and write through
                return true;
            }
            catch (Exception e) { Log("saving password.txt", e); return false; }
            finally { turn.ReleaseMutex(); }
        }
    }
    // The password is optional; without one, any key opens the cosmetic lock as the UI explains.
    public static bool CheckPassword(string pw)
    {
        if (!HasPassword()) return true;
        string stored = StoredPassword();
        if (stored == null) return false;
        // nobody could ever type the right one: a new password must be possible
        if (PasswordDamaged(stored)) { AuditPasswordChange("password.txt is damaged, no password is asked for"); return true; }
        bool valid = VerifyHash(pw, stored);
        if (valid && !IsCurrentHash(stored) && SavePassword(Hash(pw), stored)) AuditPasswordChange("old password hash upgraded");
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
    // false: password.txt is empty or cannot be read, so nothing can be signed and the lock would not listen
    public static bool Request(string r)
    {
        if (Off) return true;
        string key = HasPassword() ? StoredPassword() : null;
        if (HasPassword() && string.IsNullOrEmpty(key)) return false;
        if (LockPids().Count == 0) StartLock();   // lock.ps1 reads request.txt once it is up
        File.WriteAllText(P("request.txt"), SignRequest(r, key), Encoding.ASCII);
        return true;
    }

    static string SignRequest(string action, string key)
    {
        if (key == null) return action;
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
        if (MessageBox.Show(Lang.T("Remove PlayIsland from this PC?\n\nThis stops it, turns Windows' own Win + L lock back on and deletes your PlayIsland password, Face ID data and pictures."),
                Lang.T("Uninstall PlayIsland"), MessageBoxButton.YesNo, MessageBoxImage.Warning, MessageBoxResult.No) != MessageBoxResult.Yes) return false;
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
        MessageBox.Show(Lang.T("PlayIsland was removed."), "PlayIsland");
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
    // our own signs (rust/icons/signs.py); what we have not drawn comes from Windows
    static string SignFont() { return new Uri(FontDir() + "\\").AbsoluteUri + "#PlayIsland Signs, Segoe Fluent Icons, Segoe MDL2 Assets"; }
    // the windows name the symbol font of Windows: they get ours before it
    static object Xaml(string name) { using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream(name)) using (var r = new StreamReader(s)) return XamlReader.Parse(r.ReadToEnd().Replace("Segoe Fluent Icons, Segoe MDL2 Assets", System.Security.SecurityElement.Escape(SignFont()))); }
    FontFamily glyphFont = new FontFamily(SignFont());
    Dictionary<string, ScrollViewer> pages = new Dictionary<string, ScrollViewer>();
    Dictionary<string, RadioButton> navs = new Dictionary<string, RadioButton>();
    StackPanel nav; Grid pageHost;
    string version;

    static readonly string[][] Colors = {
        new[] { "Liquid Glass", "" }, new[] { "White", "#FFFFFF" }, new[] { "Pink", "#FF7AB8" }, new[] { "Orange", "#FFA24D" },
        new[] { "Yellow", "#FFD95A" }, new[] { "Green", "#63E68C" }, new[] { "Blue", "#64BCFF" }, new[] { "Purple", "#BC94FF" } };

    public static void Run(string version)
    {
        var app = new Application();
        var ui = new SettingsUi(); ui.version = version; ui.Build(); ui.Welcome();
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
        // the Home editor writes to the same file, and this window may be older
        try { object h; if (json.Deserialize<Dictionary<string, object>>(File.ReadAllText(Sys.P("style.json"))).TryGetValue("home", out h)) style["home"] = h; } catch (Exception e) { if (File.Exists(Sys.P("style.json"))) Sys.Log("style.json before saving", e); }
        File.WriteAllText(Sys.P("style.json"), json.Serialize(style), new UTF8Encoding(true));
        UpdatePreview();
    }
    T F<T>(string n) { return (T)win.FindName(n); }

    static TextBlock Tx(string text, double size, string color, FontWeight weight)
    {
        var t = new TextBlock(); t.Text = Lang.T(text); t.FontSize = size; t.FontWeight = weight; t.TextWrapping = TextWrapping.Wrap;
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
        new[] { "Sel", "#0071E3", "#0071E3" }, new[] { "SegTrack", "#99161618", "#14000000" }, new[] { "SegKnob", "#CC000000", "#FFFFFF" }, new[] { "SegInk", "#409CFF", "#0064CC" }, new[] { "Stage", "#2C2C2E", "#E6E6EA" },
        new[] { "Thumb", "#40FFFFFF", "#40000000" }, new[] { "ToastFill", "#F22C2C2E", "#F5FFFFFF" },
        new[] { "SideGlass", "#33161618", "#40F2F2F5" },   // light tint over the Acrylic backdrop; Theme() makes it opaque when glass is off
        new[] { "DangerText", "#FF6961", "#D70015" }, new[] { "DangerFill", "#3A2224", "#FCE8E8" } };   // red label 5.2:1 / 4.6:1 on its fill
    // the same names on glass: see-through, so the backdrop shows. Label2 is stronger here, the ground under it varies
    static readonly string[][] OnGlass = {
        new[] { "Window", "#B01C1C1F", "#B4F2F2F5" }, new[] { "Card", "#17FFFFFF", "#A8FFFFFF" }, new[] { "Separator", "#1CFFFFFF", "#18000000" }, new[] { "Label2", "#B4B4BA", "#55555A" },
        new[] { "Status", "#1CFFFFFF", "#80FFFFFF" }, new[] { "Control", "#26FFFFFF", "#1A000000" }, new[] { "NavHover", "#1CFFFFFF", "#14000000" }, new[] { "Field", "#40000000", "#B0FFFFFF" },
        new[] { "Track", "#3DFFFFFF", "#30000000" }, new[] { "Stage", "#1FFFFFFF", "#0D000000" }, new[] { "DangerFill", "#38FF453A", "#26FF3B30" } };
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
        win.Resources["Rim"] = win.Resources["CardBorder"];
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
        var b = new Button(); b.Content = Lang.T(text); b.Style = (Style)Res(kind); b.Click += delegate { click(); }; return b;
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
    StackPanel Page(string key, int glyph, string colour, string label, string title, string sub)
    {
        var rb = new RadioButton(); rb.Style = (Style)Res("Nav"); rb.GroupName = "nav"; AutomationProperties.SetName(rb, Lang.T(label));
        // a white sign on a plain coloured tile, as in the Mac's System Settings
        var sign = Tx(G(glyph), 12, "#FFFFFF"); sign.FontFamily = glyphFont; sign.HorizontalAlignment = HorizontalAlignment.Center; sign.VerticalAlignment = VerticalAlignment.Center;
        var g = new Border { Width = 22, Height = 22, CornerRadius = new CornerRadius(6), Background = Br(colour), Margin = new Thickness(0, 0, 10, 0), Child = sign }; var l = Tx(label, 13, null, FontWeights.Medium); l.VerticalAlignment = VerticalAlignment.Center;
        rb.Content = HStack(g, l);
        rb.Checked += delegate { ShowPage(key); }; rb.Click += delegate { ShowPage(key); }; nav.Children.Add(rb); navs[key] = rb;   // a click on the chosen one leads back from a page below it
        var sv = new ScrollViewer(); sv.VerticalScrollBarVisibility = ScrollBarVisibility.Auto; sv.Visibility = Visibility.Collapsed; sv.Focusable = false;
        var sp = new StackPanel(); sp.Margin = new Thickness(32, 30, 32, 36); sv.Content = sp;
        sp.RenderTransform = new TranslateTransform();
        if (title != null) sp.Children.Add(Tx(title, 28, "Label", FontWeights.SemiBold));
        if (sub != null) { var s = Tx(sub, 13, "Label2"); s.LineHeight = 18; s.Margin = new Thickness(0, 4, 0, 4); sp.Children.Add(s); }
        pageHost.Children.Add(sv); pages[key] = sv; if (key != "look") SoftTop(sv); return sp;
    }
    // a page below another one, with the way back above its title
    readonly Dictionary<string, string> under = new Dictionary<string, string>();
    string Root(string key) { string r; return key != null && under.TryGetValue(key, out r) ? r : key; }
    StackPanel Sub(string key, string parent, string parentTitle, string title, string sub)
    {
        under[key] = parent; var sv = new ScrollViewer { VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Visibility = Visibility.Collapsed, Focusable = false }; var sp = new StackPanel { Margin = new Thickness(32, 22, 32, 36), RenderTransform = new TranslateTransform() }; sv.Content = sp;
        var arrow = Tx(G(0xE76B), 10); arrow.FontFamily = glyphFont; arrow.VerticalAlignment = VerticalAlignment.Center; arrow.Margin = new Thickness(0, 1, 7, 0);
        var back = new Button { Style = (Style)Res("Btn"), Content = HStack(arrow, Tx(parentTitle, 13)), HorizontalAlignment = HorizontalAlignment.Left, Margin = new Thickness(0, 0, 0, 12) }; AutomationProperties.SetName(back, Lang.T("Back")); back.Click += delegate { ShowPage(parent); }; sp.Children.Add(back);
        sp.Children.Add(Tx(title, 24, "Label", FontWeights.SemiBold)); if (sub != null) { var s = Tx(sub, 13, "Label2"); s.Margin = new Thickness(0, 4, 0, 0); sp.Children.Add(s); }
        pageHost.Children.Add(sv); pages[key] = sv; SoftTop(sv); return sp;
    }
    // a row that opens another page: a sign on a coloured tile if it has one, the title, what is set now, an arrow
    void Link(StackPanel card, string key, string title, int glyph, string colour)
    {
        Sep(card); var now = Tx("", 13, "Label2"); now.VerticalAlignment = VerticalAlignment.Center; links[key] = now; var go = Tx(G(0xE76C), 10, "Label2"); go.FontFamily = glyphFont; go.VerticalAlignment = VerticalAlignment.Center; go.Margin = new Thickness(10, 1, 0, 0);
        var row = new DockPanel(); var right = HStack(now, go); DockPanel.SetDock(right, Dock.Right); row.Children.Add(right);
        if (glyph > 0) { var sign = Tx(G(glyph), 12, "#FFFFFF"); sign.FontFamily = glyphFont; sign.HorizontalAlignment = HorizontalAlignment.Center; sign.VerticalAlignment = VerticalAlignment.Center; row.Children.Add(new Border { Width = 24, Height = 24, CornerRadius = new CornerRadius(6.5), Background = Br(colour), Margin = new Thickness(0, 0, 11, 0), Child = sign }); }
        var t = Tx(title, 13); t.VerticalAlignment = VerticalAlignment.Center; row.Children.Add(t);
        var b = new Button { Style = (Style)Res("Line"), Content = row }; b.Click += delegate { ShowPage(key); }; AutomationProperties.SetName(b, Lang.T(title)); card.Children.Add(b);
    }
    string shown;
    void ShowPage(string key)
    {
        string root = Root(key); if (navs[root].IsChecked != true) navs[root].IsChecked = true;
        foreach (var kv in pages) kv.Value.Visibility = kv.Key == key ? Visibility.Visible : Visibility.Collapsed;
        if (shown == key) return;
        bool back = shown != null && Root(shown) == shown || shown == null ? false : Root(shown) == key, deeper = key != root; if (root != Root(shown) || root == "look") Stage(root);
        // new page settles in: short fade and 6 px rise (skipped when animations are off)
        var sv = pages[key]; var sp = (FrameworkElement)sv.Content; sv.ScrollToTop();
        if (shown != null && Motion)
        {
            var tt = (TranslateTransform)sp.RenderTransform;
            sv.BeginAnimation(UIElement.OpacityProperty, null); tt.BeginAnimation(TranslateTransform.YProperty, null);   // drop the held end value of the last visit
            bool side = back || deeper; tt.BeginAnimation(TranslateTransform.XProperty, null); tt.X = side ? (back ? -18 : 18) : 0; if (side) Ease(tt, TranslateTransform.XProperty, 0, 280, null);
            sv.Opacity = 0; tt.Y = side ? 0 : 6;
            Ease(sv, UIElement.OpacityProperty, 1, 180, null);
            Ease((TranslateTransform)sp.RenderTransform, TranslateTransform.YProperty, 0, 240, null);
        }
        shown = key;
    }
    static StackPanel Card(StackPanel page, string title)
    {
        // macOS grouped-form header: 13 pt semibold in title case, not iOS small caps
        if (!string.IsNullOrEmpty(title)) { var h = Tx(title, 13, "Label", FontWeights.SemiBold); h.Margin = new Thickness(4, 24, 0, 8); page.Children.Add(h); }
        var b = new Border(); b.CornerRadius = new CornerRadius(14);
        b.SetResourceReference(Border.BackgroundProperty, "Card");
        if (string.IsNullOrEmpty(title)) b.Margin = new Thickness(0, 18, 0, 0);
        var sp = new StackPanel(); b.Child = sp; page.Children.Add(b); return sp;
    }
    static void Sep(StackPanel card)
    {
        if (card.Children.Count == 0) return;
        var s = new Border(); s.Height = 1; s.SetResourceReference(Border.BackgroundProperty, "Separator"); s.Margin = new Thickness(14, 0, 0, 0); card.Children.Add(s);
    }
    class Row { public Grid Grid; public TextBlock Hint; }
    // one short line. What needs an explanation has an info button, and the text opens below. `open`: the text is a state that has to be seen
    static Row AddRow(StackPanel card, string title, string hint, FrameworkElement control, bool open = false)
    {
        Sep(card);
        var g = new Grid(); g.Margin = new Thickness(14, 11, 14, 11); g.MinHeight = 28;
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        var tx = new StackPanel(); tx.VerticalAlignment = VerticalAlignment.Center; 
        bool more = !open && !string.IsNullOrEmpty(hint); TextBlock h = more ? Sentence(hint) : Note(hint ?? "");
        if (!more) tx.Children.Add(Tx(title, 13));
        else
        {
            var info = new Button { Content = "\uE946", Style = (Style)card.FindResource("Info") }; AutomationProperties.SetName(info, Lang.T("More about this")); info.Click += delegate { h.Visibility = h.Visibility == Visibility.Visible ? Visibility.Collapsed : Visibility.Visible; }; tx.Children.Add(HStack(Tx(title, 13), info));
        } h.Margin = new Thickness(0, 3, 0, 0); if (more || string.IsNullOrEmpty(hint)) h.Visibility = Visibility.Collapsed;
        tx.Children.Add(h); g.Children.Add(tx);
        if (control != null)
        {
            control.VerticalAlignment = VerticalAlignment.Center; control.Margin = new Thickness(16, 0, 0, 0); Grid.SetColumn(control, 1); g.Children.Add(control);
            if (string.IsNullOrEmpty(AutomationProperties.GetName(control))) AutomationProperties.SetName(control, Lang.T(title));   // screen readers hear the row title
        }
        card.Children.Add(g);
        return new Row { Grid = g, Hint = h };
    }
    // a wide control stands below the text, and all of the text is there
    static void AddBelow(StackPanel card, string title, string hint, FrameworkElement control)
    {
        var r = AddRow(card, title, hint, null); control.Margin = new Thickness(0, 9, 0, 0); ((StackPanel)r.Hint.Parent).Children.Add(control);
    }
    static void AddBlock(StackPanel card, string title, FrameworkElement control)
    {
        Sep(card);
        var sp = new StackPanel(); sp.Margin = new Thickness(14, 11, 14, 12);
        sp.Children.Add(Tx(title, 13)); control.Margin = new Thickness(0, 9, 0, 0); sp.Children.Add(control); card.Children.Add(sp);
    }
    FrameworkElement Pills(string key, IEnumerable<string> options)
    {
        var w = new WrapPanel();
        foreach (string o in options)
        {
            var r = new RadioButton(); r.Style = (Style)Res("Pill"); r.GroupName = key; r.Content = Lang.T(o); r.IsChecked = S(key) == o;
            string opt = o; r.Checked += delegate { style[key] = opt; Save(); };
            w.Children.Add(r);
        }
        return Segment(w);
    }
    // one capsule for a set of choices, with a drop of glass over the chosen word: the bar of the Home editor
    static Border Segment(Panel words)
    {
        words.Margin = new Thickness(3); var b = new Border { CornerRadius = new CornerRadius(18), BorderThickness = new Thickness(1), HorizontalAlignment = HorizontalAlignment.Left, Child = Liquid.Choice(words, "SegKnob", 0) };
        b.SetResourceReference(Border.BackgroundProperty, "SegTrack"); b.SetResourceReference(Border.BorderBrushProperty, "Hairline"); return b;
    }
    // destructive actions: warning with Cancel as the default button
    bool Confirm(string title, string body)
    {
        return MessageBox.Show(win, Lang.T(body), Lang.T(title), MessageBoxButton.OKCancel, MessageBoxImage.Warning, MessageBoxResult.Cancel) == MessageBoxResult.OK;
    }
    // each language in its own words. The running island reads the choice from style.json
    FrameworkElement LangPick()
    {
        var w = new StackPanel { Orientation = Orientation.Horizontal };
        foreach (string l in new[] { "en", "zh" })
        {
            string pick = l; var r = new RadioButton { Style = (Style)Res("Pill"), Content = l == "zh" ? "简体中文" : "English", IsChecked = Lang.Zh == (l == "zh"), FontSize = 14 };
            r.Checked += delegate { SetLang(pick); }; langs.Add(r); r.Tag = l; w.Children.Add(r);
        }
        return Segment(w);
    }
    readonly List<RadioButton> langs = new List<RadioButton>();   // Settings and the tour show the same choice
    void SetLang(string pick)
    {
        if (Lang.Zh == (pick == "zh")) return;
        style["lang"] = pick; Lang.Use(pick); Save(); Lang.Retext(win); UpdatePreview(); UpdateHome(); foreach (var r in langs) if ((string)r.Tag == pick) r.IsChecked = true; if (hiLang != null) hiLang(); else if (shown == "general") Hello(0.72, false);
    }
    bool Asked(string r) { bool ok = Sys.Request(r); if (!ok) Say(Unreadable() ?? "The password file is damaged. Set a new password first"); return ok; }
    static string Unreadable() { return Sys.HasPassword() && Sys.StoredPassword() == null ? "The password file cannot be read now. Try again" : null; }
    void Say(string t)
    {
        F<TextBlock>("ToastText").Text = Lang.T(t);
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
    Border prev; TextBlock pDate, pName; Border pBox;
    TextBlock faceHint, wallHint; WrapPanel camWrap; Grid oldRow, facePwRow; Button removePwBtn;
    PasswordBox oldPw, newPw, newPw2, facePw;
    bool camsLoaded;

    void LoadStyle()
    {
        style = new Dictionary<string, object> { { "font", "Rounded" }, { "weight", "SemiBold" }, { "color", "Glass" }, { "box", "Frosted" } };
        if (File.Exists(Sys.P("style.json")))
            try
            {
                var loaded = json.Deserialize<Dictionary<string, object>>(File.ReadAllText(Sys.P("style.json")));
                foreach (var kv in loaded) style[kv.Key] = kv.Value;
            }
            catch (Exception e) { Sys.Log("style.json unreadable, using defaults", e); }
        object lang; style.TryGetValue("lang", out lang); Lang.Use(lang);
        Liquid.On = On("glass");
    }
    void Build()
    {
        LoadStyle();
        win = (Window)Xaml("Settings.xaml");
        win.SourceInitialized += delegate {   // Windows 11 rounded corners + shadow (ignored on Windows 10)
            var hwnd = new System.Windows.Interop.WindowInteropHelper(win).Handle;
            int round = 2; DwmSetWindowAttribute(hwnd, 33, ref round, 4);
            Glass(hwnd); Theme(); };
        Liquid.Buttons(); nav = F<StackPanel>("Nav"); { var side = (DockPanel)nav.Parent; side.Children.Remove(nav); side.Children.Add(Liquid.Choice(nav, "Sel", 10)); } pageHost = F<Grid>("Pages"); BuildStage();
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
        try
        {
            var ico = new BitmapImage(); ico.BeginInit(); ico.StreamSource = Assembly.GetExecutingAssembly().GetManifestResourceStream("icon.png"); ico.CacheOption = BitmapCacheOption.OnLoad; ico.EndInit();
            F<Image>("Logo").Source = ico; win.Icon = ico;
        }
        catch (Exception e) { Sys.Log("app icon", e); }

        Sys.Off = !On("enabled");
        BuildStart(); BuildIsland(); BuildActs(); BuildLook(); BuildFace(); BuildPassword(); BuildGeneral(); bootSw.IsEnabled = winlSw.IsEnabled = !Sys.Off;
        UpdateWall(); UpdateAvatars(); UpdatePreview();
        var tm = new DispatcherTimer(); tm.Interval = TimeSpan.FromSeconds(3);
        tm.Tick += delegate { RefreshStatus(); Clocks(); }; tm.Start();
        Lang.Retext(win); UpdateHome(); ShowPage("start");
        RefreshStatus();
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
        var p = Page("look", 0xE771, "#5E5CE6", "Lock Screen", "Lock Screen", null);
        var pg = new Grid();
        pg.Children.Add(new Border { Width = 92, Height = 22, CornerRadius = new CornerRadius(11), Background = Brushes.Black, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, 8, 0, 0) });
        var top = new StackPanel { VerticalAlignment = VerticalAlignment.Top, HorizontalAlignment = HorizontalAlignment.Center, Margin = new Thickness(0, 36, 0, 0) };
        pDate = Tx("", 13, null, FontWeights.SemiBold); pDate.HorizontalAlignment = HorizontalAlignment.Center; pDate.Effect = new System.Windows.Media.Effects.DropShadowEffect { BlurRadius = 3, ShadowDepth = 0.6, Direction = 270, Opacity = 0.35 };
        pClock = new Image { HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Top, Stretch = Stretch.Fill };
        pg.Children.Add(pClock); top.Children.Add(pDate); pg.Children.Add(top);
        var bot = new StackPanel { VerticalAlignment = VerticalAlignment.Bottom, HorizontalAlignment = HorizontalAlignment.Center, Margin = new Thickness(0, 0, 0, 18) };
        bot.Children.Add(Avatar(44));
        pName = Tx("", 12, "#FFFFFF", FontWeights.SemiBold); pName.HorizontalAlignment = HorizontalAlignment.Center; pName.Margin = new Thickness(0, 6, 0, 8); bot.Children.Add(pName);
        pBox = new Border { Width = 150, Height = 26, CornerRadius = new CornerRadius(13) };
        var ph = Tx("Enter Password", 11, "#CCFFFFFF"); ph.VerticalAlignment = VerticalAlignment.Center; pBox.Child = HStack(new Border { Width = 1.4, Height = 14, Background = Brushes.White, Margin = new Thickness(11, 0, 2, 0) }, ph);
        bot.Children.Add(pBox); pg.Children.Add(bot); LookStage(p, pg);

        LockRows(Card(p, null)); var go = Card(p, null); Link(go, "me", "Profile", 0xE77B, "#0A84FF"); Link(go, "clock", "Clock", 0xE823, "#FF9500"); Link(go, "wall", "Wallpaper", 0xE8B9, "#34C759"); Link(go, "next", "Up next", 0xE8D6, "#FF2D55");
        var c = Card(Sub("me", "look", "Lock Screen", "Profile", null), null);
        var nameBox = new TextBox(); nameBox.Text = Name();
        Action saveName = () => { string t = nameBox.Text.Trim(); if (t.Length > 0 && t != Name()) { File.WriteAllText(Sys.P("name.txt"), t, new UTF8Encoding(true)); UpdatePreview(); UpdateAvatars(); Say("Name saved"); } };
        nameBox.LostFocus += delegate { saveName(); };
        nameBox.KeyDown += (o, e) => { if (e.Key == System.Windows.Input.Key.Return) saveName(); };
        AddRow(c, "Name", null, nameBox);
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
                        wc.Encoding = Encoding.UTF8; var r = json.Deserialize<Dictionary<string, object>>(wc.DownloadString("https://geocoding-api.open-meteo.com/v1/search?count=1&language=" + (Lang.Zh ? "zh" : "en") + "&name=" + Uri.EscapeDataString(q.Split(',')[0].Trim())));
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
        var facts = Card(factsPage, null); AddRow(facts, "City", "For the weather, air quality and sunset; the name goes to open-meteo.com. Empty: off.", cityBox);
        // the secret iCal address: read only, kept in a file of this PC, never shown again
        var calBox = new PasswordBox(); calBox.Width = 150; AutomationProperties.SetName(calBox, "Google Calendar secret address"); string calFile = Sys.P("calendar.txt");
        AddBelow(facts, "Google Calendar", "Shows your events in the island. In Google Calendar on the web: Settings, your calendar, Integrate calendar, copy \"Secret address in iCal format\". Anyone with this address can read your calendar, so keep it private.", HStack(calBox,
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
            Btn("Disconnect", () => { if (!File.Exists(calFile)) { Say("No calendar is connected"); return; } File.Delete(calFile); style["calendarAt"] = ""; Save(); Say("Google Calendar is disconnected"); })));
        AddRow(c, "Picture", null, HStack(
            Btn("Choose photo...", () => { string f = PickFile("Pictures|*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.webp"); if (f != null) { File.Copy(f, Sys.P("avatar.jpg"), true); UpdateAvatars(); Say("Picture saved"); } }),
            Btn("Use initials", () => { try { File.Delete(Sys.P("avatar.jpg")); } catch (Exception ex) { Say("Could not remove the photo: " + ex.Message); return; } UpdateAvatars(); Say("Using initials"); })));

        c = Card(Sub("next", "look", "Lock Screen", "Up next", null), null);
        AddRow(c, "Playing Next from BitChord", "Press Connect, then in BitChord open Settings, Connect to Phone, and choose PlayIsland. Both show the same number: click the island to allow it. If Windows asks about the firewall you can press Cancel. Later BitChord mostly shows PlayIsland as not connected: it only looks in once for each song, so your lyrics there stay fast.", Btn("Connect", () => { if (Sys.LockPids().Count == 0) { Say("Start PlayIsland first"); return; } if (Asked("bitchord")) Say("Now choose PlayIsland in BitChord"); }));
        ClockCard(Sub("clock", "look", "Lock Screen", "Clock", null));
        WallCard(Sub("wall", "look", "Lock Screen", "Wallpaper", null));
    }
    // date and clock of the preview, as the lock draws them
    void Clocks()
    {
        var now = DateTime.Now; string d = Lang.Zh ? now.ToString("M月d日 dddd", new System.Globalization.CultureInfo("zh-CN")) : now.ToString("ddd d MMM", new System.Globalization.CultureInfo("en-US")); if (!On("clock")) d += "  " + now.ToString("HH:mm");
        if (pDate.Text != d) pDate.Text = d; pDate.FontFamily = S("font") == "Serif" ? FaceFont("Serif") : win.FontFamily; DrawClock(screenW, 284, 62, 88);
    }
    void UpdatePreview()
    {
        if (pClock == null) return;
        Clocks(); pName.Text = Name();
        switch (S("box"))
        {
            case "Liquid Glass": pBox.Background = Br("#46FFFFFF"); pBox.BorderThickness = new Thickness(0); break;
            case "Clear": pBox.Background = Brushes.Transparent; pBox.BorderBrush = Br("#AAFFFFFF"); pBox.BorderThickness = new Thickness(1); break;
            case "Dark": pBox.Background = Br("#A0000000"); pBox.BorderThickness = new Thickness(0); break;
            default: pBox.Background = Br("#50FFFFFF"); pBox.BorderThickness = new Thickness(0); break;
        }
    }

    void LockRows(StackPanel c)
    {
        AddRow(c, "PlayIsland lock screen", "Off keeps only the Dynamic Island: Win + L and waking from sleep show the Windows lock screen (or WacOS's Mac one) instead.", Switch(On("lockScreen"), sw => {
            bool on = sw.IsChecked == true; style["lockScreen"] = on; Save();
            if (!on && Sys.WinL()) { Sys.SetWinL(false); winlSw.IsChecked = false; }   // give Win + L back to the real lock screen
            Say("Lock screen: " + (on ? "PlayIsland" : "Windows / WacOS")); }));
        AddRow(c, "Use Win + L for PlayIsland", "Turns off Windows' own lock so Win + L shows PlayIsland instead. Restart PlayIsland after changing.", winlSw = Switch(Sys.WinL(), sw => {
            Sys.SetWinL(sw.IsChecked == true); sw.IsChecked = Sys.WinL(); Say("Win + L: " + (sw.IsChecked == true ? "PlayIsland" : "Windows lock")); }));
        AddRow(c, "Show PlayIsland at logon", "Locks right after Windows signs you in. With Windows auto sign-in this makes PlayIsland the only screen at restart, but it is cosmetic: Ctrl + Alt + Del still gets past it. Needs Start with Windows.", Switch(style.ContainsKey("logonLock") && style["logonLock"] is bool && (bool)style["logonLock"], sw => {
            bool on = sw.IsChecked == true; style["logonLock"] = on; Save();
            if (on) { Sys.SetStartup(true); bootSw.IsChecked = Sys.StartsWithWindows(); }   // also moves an older shortcut to FakeLock.exe --logon
            Say("Show PlayIsland at logon: " + (on ? "on" : "off")); }));
    }
    void BuildFace()
    {
        var p = Page("face", 0xEB68, "#34C759", "Face ID", "Face ID", null);
        var c = Card(p, null);
        faceHint = AddRow(c, "Face ID", "Checking...", null, true).Hint;
        AddRow(c, "Scan my face when the lock appears", "Off: click the notch to scan.", Switch(On("faceId"), s => { style["faceId"] = s.IsChecked == true; Save(); }));
        AddRow(c, "Unlock as soon as my face matches", "Off: after the scan, press any key or click to open (like the iPhone).", Switch(On("faceAuto"), s => { style["faceAuto"] = s.IsChecked == true; Save(); }));
        c = Card(p, "Camera");
        camWrap = new WrapPanel(); camWrap.Children.Add(CamNote("Looking for cameras...")); AddBlock(c, "Webcam", Segment(camWrap));
        c = Card(p, "Manage");
        facePw = new PasswordBox();
        facePwRow = AddRow(c, "Your password", "Needed to change Face ID.", facePw).Grid;
        // lock.ps1 accepts: lock, faceSetup, faceTest, faceReset, timerSet, and timer <seconds>.
        Action<string, string> send = (r, msg) => {
            if (Sys.Ffmpeg() == null) { Say("Install ffmpeg first"); return; }
            if (!Sys.CheckPassword(facePw.Password)) { Say(Unreadable() ?? "Wrong password"); return; }
            if (Asked(r)) Say(msg);
        };
        AddRow(c, "Face ID actions", "Set up opens the lock screen and scans your face from 4 directions.", HStack(
            Btn("Set up", () => send("faceSetup", "Opening Face ID setup..."), "Accent"),
            Btn("Test", () => send("faceTest", "Locking to test Face ID...")),
            Btn("Reset", () => {
                if (Sys.Ffmpeg() == null) { Say("Install ffmpeg first"); return; }
                if (!Sys.CheckPassword(facePw.Password)) { Say(Unreadable() ?? "Wrong password"); return; }
                if (Confirm("Reset Face ID?", "Your saved face is deleted. You can set up Face ID again at any time.")) send("faceReset", "Face ID reset"); }, "Danger")));
        var n = Note("Face ID here is 2D and has no liveness check: a photo of you can open it. It is for looks, not security.");
        n.Margin = new Thickness(6, 12, 0, 0); p.Children.Add(n);
    }
    static TextBlock CamNote(string t) { var n = Note(t); n.Margin = new Thickness(14, 5, 14, 5); return n; }
    void ShowCameras(List<string> cams, bool ff)
    {
        camWrap.Children.Clear();
        if (cams.Count == 0) { camWrap.Children.Add(CamNote(ff ? "No camera found." : "Install ffmpeg first (Home).")); return; }
        if (!cams.Contains(S("camera"))) { style["camera"] = cams[0]; Save(); }
        foreach (string cam in cams)
        {
            var r = new RadioButton(); r.Style = (Style)Res("Pill"); r.GroupName = "cam"; r.Content = cam.Replace(" (Windows Virtual Camera)", ""); r.ToolTip = cam; r.IsChecked = S("camera") == cam;
            string name = cam; r.Checked += delegate { style["camera"] = name; Save(); Say("Camera: " + name); }; camWrap.Children.Add(r);
        }
    }

    void BuildIsland()
    {
        var p = Page("island", 0xE8A1, "#1D1D1F", "Dynamic Island", "Dynamic Island", null);
        var c = Card(p, null);
        AddRow(c, "Dynamic Island", "Off hides the whole notch on the desktop. The lock screen keeps its own.", Switch(On("notch"), s => {
            style["notch"] = s.IsChecked == true; Save(); ShowIsland(prevH, prevY); Say("Dynamic Island: " + (s.IsChecked == true ? "on" : "off")); }));
        // shape is read once at start, so PlayIsland restarts to switch (in the background: nothing locks)
        var shapes = new StackPanel { Orientation = Orientation.Horizontal };
        foreach (string k in new[] { "island", "notch" })
        {
            string v = k; var r = new RadioButton { Style = (Style)Res("Pill"), GroupName = "shape", Content = Lang.T(k == "island" ? "Floating pill" : "Notch"), IsChecked = (S("shape") == "island") == (k == "island") };
            r.Checked += delegate { style["shape"] = v; Save(); ShowIsland(prevH, prevY); if (!Sys.Off && Sys.LockPids().Count > 0) { Sys.StopLock(); Sys.StartLock(); } }; shapes.Children.Add(r);
        }
        AddRow(c, "Home page", null, Btn("Edit", () => { if (Sys.LockPids().Count == 0) { Say("Start PlayIsland first"); return; } Asked("editHome"); }));
        AddRow(c, "Island shape", null, Segment(shapes));
        // island height and up/down nudge, for menu bars that differ per PC; read at start, so PlayIsland restarts on release
        Func<string, double, double, double, string, FrameworkElement> slide = (key, min, max, def, unit) => {
            bool live = key == "pageSize"; Action again = () => { if (!live && !Sys.Off && Sys.LockPids().Count > 0) { Sys.StopLock(); Sys.StartLock(); } };   // the size of the pages is read at once
            var sl = new Slider(); sl.Minimum = min; sl.Maximum = max; sl.Width = 180; sl.IsSnapToTickEnabled = true; sl.TickFrequency = 1; Liquid.Slide(sl);
            sl.Value = style.ContainsKey(key) ? Convert.ToDouble(style[key]) : def;
            var t = new TextBlock(); t.Width = 48; t.Margin = new Thickness(10, 0, 0, 0); t.VerticalAlignment = VerticalAlignment.Center; t.Text = sl.Value + unit;
            sl.ValueChanged += delegate { t.Text = sl.Value + unit; if (key == "islandHeight") ShowIsland(sl.Value, prevY); else if (!live) ShowIsland(prevH, sl.Value); };
            sl.PreviewMouseLeftButtonUp += delegate { style[key] = sl.Value; Save(); again(); };
            sl.LostKeyboardFocus += delegate { if (!style.ContainsKey(key) || Convert.ToDouble(style[key]) != sl.Value) { style[key] = sl.Value; Save(); again(); } };
            return HStack(sl, t); };
        c = Card(p, "Size");
        AddRow(c, "Page size", null, slide("pageSize", 100, 170, 105, "%"));
        AddRow(c, "Island height", "Size of the island compared to the menu bar. PlayIsland restarts in the background to apply.", slide("islandHeight", 60, 140, 100, "%"));
        AddRow(c, "Island position", "Moves the island up (minus) or down (plus) to center it in your menu bar.", slide("islandOffset", -15, 15, 0, " px"));
        c = Card(p, "Look");
        AddRow(c, "Liquid glass", "Clear glass on the island, the lock screen and in Settings. Off: a soft blur instead. It uses less power.", Switch(On("glass"), s => { style["glass"] = s.IsChecked == true; Liquid.On = s.IsChecked == true; Save(); Say("Liquid glass: " + (s.IsChecked == true ? "on" : "off")); }));
        AddRow(c, "Bend the desktop", "The bottom of an open page is glass that bends the windows behind it. While a page is open, other screen recorders do not see the island. Off: a soft blur.", Switch(On("bend"), s => { style["bend"] = s.IsChecked == true; Save(); Say("Bend the desktop: " + (s.IsChecked == true ? "on" : "off")); }));
        AddRow(c, "Slide away over windows", "The island leaves the screen while a window is under it, so it never covers a tab or a title. It comes back for a new song, a message or a call, and when the mouse rests at the top edge. For Windows without a menu bar at the top.", tuckSw = Switch(Slides(), s => {
            style["tuck"] = s.IsChecked == true; Save(); Say("Slide away: " + (s.IsChecked == true ? "on" : "off")); }));
    }

    void BuildPassword()
    {
        var p = Page("password", 0xE8D7, "#8E8E93", "Password", "Password", null);
        var c = Card(p, null);
        oldPw = new PasswordBox(); newPw = new PasswordBox(); newPw2 = new PasswordBox();
        oldRow = AddRow(c, "Current password", null, oldPw).Grid;
        AddRow(c, "New password", null, newPw);
        AddRow(c, "Confirm new password", null, newPw2);
        Action clear = () => { oldPw.Password = ""; newPw.Password = ""; newPw2.Password = ""; RefreshStatus(); };
        var save = Btn("Save password", () => {
            if (!Sys.CheckPassword(oldPw.Password)) { Say(Unreadable() ?? "Current password is wrong"); return; }
            if (newPw.Password.Length == 0) { Say("Type a new password"); return; }
            if (newPw.Password != newPw2.Password) { Say("The new passwords do not match"); return; }
            bool changing = Sys.HasPassword();
            if (!Sys.SavePassword(Sys.Hash(newPw.Password), null)) { Say("Password could not be saved; see log.txt"); return; }
            Sys.AuditPasswordChange(changing ? "password changed" : "password set"); clear(); Say("Password saved");
        }, "Accent");
        removePwBtn = Btn("Remove password", () => {
            if (!Sys.CheckPassword(oldPw.Password)) { Say(Unreadable() ?? "Current password is wrong"); return; }
            if (!Confirm("Remove your password?", "Until you set a new one, any key opens the lock screen.")) return;
            if (!Sys.SavePassword(null, null) || Sys.HasPassword()) { Say("Password could not be removed; see log.txt"); return; }
            Sys.AuditPasswordChange("password removed"); clear(); Say("Password removed");
        }, "Danger");
        save.Margin = new Thickness(0);
        var btns = HStack(save, removePwBtn); btns.Margin = new Thickness(0, 14, 0, 0); p.Children.Add(btns);
        var n = Note("PlayIsland is a cosmetic lock, not real security: Ctrl + Alt + Del still works. The password is stored as a salted PBKDF2 hash. Don't reuse an important password.");
        n.Margin = new Thickness(6, 14, 0, 0); p.Children.Add(n);
    }

    // ---------------- updates: GitHub Releases ----------------
    TextBlock updText, updNotes; Button updBtn; string updUrl, updSha;
    static Version NumVer(string v) { Version r; return Version.TryParse(Regex.Replace(v ?? "", "^[vV]|[+-].*$", ""), out r) ? r : null; }
    void CheckUpdate()
    {
        if (version == "dev") { updText.Text = Lang.T("Running from the source folder: update it with git pull, then run installer\\build.ps1."); updBtn.Visibility = Visibility.Collapsed; return; }
        updUrl = null; updSha = null;
        updText.Text = Lang.T("Checking for updates..."); updBtn.IsEnabled = false;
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
                if (err != null) { updText.Text = Lang.T("Could not check: " + err); return; }
                if (url == null || latest == null || cur == null || latest <= cur)
                { updText.Text = Lang.T("You have the latest version" + (tag != null ? " (" + tag + ")." : ".")); updNotes.Text = ""; SetUpdBtn("Check again", () => CheckUpdate(), "Btn"); return; }
                if (!Sys.IsValidSha256Digest(sha))
                {
                    updText.Text = Lang.T("Update blocked: release is missing a valid SHA-256 digest.");
                    updNotes.Text = ""; SetUpdBtn("Check again", () => CheckUpdate(), "Btn"); return;
                }
                updUrl = url; updSha = sha; updText.Text = string.Format(Lang.T("{0} is available."), "PlayIsland " + tag);
                updNotes.Text = Regex.Replace(notes, @"(?m)^#+\s*|\*\*|`|^>\s*|🤖.*$", "").Trim();
                SetUpdBtn("Update now", () => InstallUpdate(), "Accent");
            }));
        });
    }
    void SetUpdBtn(string text, Action click, string kind)
    {
        var g = (Grid)updBtn.Parent; g.Children.Remove(updBtn);
        updBtn = Btn(text, click, kind); updBtn.Margin = new Thickness(16, 0, 0, 0); updBtn.VerticalAlignment = VerticalAlignment.Center; Grid.SetColumn(updBtn, 1); g.Children.Add(updBtn);
    }
    void InstallUpdate()
    {
        updBtn.IsEnabled = false; updText.Text = Lang.T("Downloading...");
        // a new name each time, so no other program can put its own file there first
        string tmp = IOPath.Combine(IOPath.GetTempPath(), "PlayIsland-update-" + Guid.NewGuid().ToString("N") + ".exe"); string url = updUrl, want = updSha;
        Task.Run(() => {
            string err = null;
            foreach (string kind in new[] { "FakeLock-update.exe", "PlayIsland-update-*.exe" })
                foreach (string old in Directory.GetFiles(IOPath.GetTempPath(), kind))
                    try { File.Delete(old); } catch (Exception e) { Sys.Log("deleting an old update", e); }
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
                if (err != null) { updText.Text = Lang.T("Download failed: " + err); updBtn.IsEnabled = true; return; }
                // the new exe installs over this one (it waits for us to exit), restarts the lock and reopens Settings
                Process.Start(tmp); Application.Current.Shutdown();
            }));
        });
    }

    void BuildGeneral()
    {
        const string repo = "https://github.com/lamjs06/PlayIsland";
        var p = Page("general", 0xE713, "#8E8E93", "General", "General", null);
        var c = Card(p, null);
        AddRow(c, "Language", null, LangPick());
        AddRow(c, "Welcome tour", null, Btn("Show", () => { if (File.Exists(Sys.P("owner.txt"))) ShowChoice(); else ShowTour(); }));
        AddRow(c, "What's new", null, Btn("Show", ShowNews));
        c = Card(p, "Startup");
        AddRow(c, "Start with Windows", null, bootSw = Switch(Sys.StartsWithWindows(), sw => {
            Sys.SetStartup(sw.IsChecked == true); sw.IsChecked = Sys.StartsWithWindows(); Say("Start with Windows: " + (sw.IsChecked == true ? "on" : "off")); }));
        c = Card(p, "Updates");
        var row = AddRow(c, "PlayIsland " + version.Split('+')[0], "Checking for updates...", null, true);
        updText = row.Hint; updText.Visibility = Visibility.Visible;
        updBtn = Btn("Check again", () => CheckUpdate(), "Btn");
        updBtn.Margin = new Thickness(16, 0, 0, 0); updBtn.VerticalAlignment = VerticalAlignment.Center; Grid.SetColumn(updBtn, 1); row.Grid.Children.Add(updBtn);
        updNotes = Tx("", 12, "Label"); updNotes.LineHeight = 17; updNotes.Margin = new Thickness(6, 16, 0, 0); p.Children.Add(updNotes);
        var n = Note("Updating keeps your password, Face ID, pictures and settings."); n.Margin = new Thickness(6, 12, 0, 0); p.Children.Add(n);
        navs["general"].Checked += delegate { if (updUrl == null) CheckUpdate(); };
        c = Card(p, "About");
        AddRow(c, "PlayIsland folder", Sys.Root, Btn("Open", () => Process.Start("explorer.exe", Sys.Root)));
        AddRow(c, "Log", "What PlayIsland did, for troubleshooting.", Btn("Open log", () => { string log = new[] { "log-rust.txt", "log.txt" }.Select(f => Sys.P(f)).FirstOrDefault(File.Exists); if (log != null) Process.Start("notepad.exe", "\"" + log + "\""); else Say("No log yet"); }));
        AddRow(c, "Source code and updates", repo, Btn("GitHub", () => Process.Start(repo)));
        AddRow(c, "Built on WacOS", "The macOS-style desktop for Windows by renzyxreal.", Btn("WacOS", () => Process.Start("https://github.com/renzyxreal/WacOS")));
        c = Card(p, "Remove");
        AddRow(c, "Uninstall PlayIsland", "Stops it and removes it from this PC.", Btn("Uninstall", () => { if (Sys.Uninstall()) win.Close(); }, "Danger"));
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
                isRunning = run; hasFace = face; UpdateHome();
                var todo = new Dictionary<string, bool> { { "pw", !pw }, { "ff", !ff }, { "face", !face } }; setup.Visibility = todo.ContainsValue(true) ? Visibility.Visible : Visibility.Collapsed; about.Visibility = todo.ContainsValue(true) ? Visibility.Collapsed : Visibility.Visible;
                // a line stands above every row but the first that shows
                bool first = true; var rows = (StackPanel)steps["pw"].Parent; foreach (var k in todo) { var v = k.Value ? Visibility.Visible : Visibility.Collapsed; steps[k.Key].Visibility = v; int at = rows.Children.IndexOf(steps[k.Key]); if (at > 0) rows.Children[at - 1].Visibility = first ? Visibility.Collapsed : v; if (k.Value) first = false; }
                faceHint.Text = Lang.T(!ff ? "Needs ffmpeg (see Home)." : face ? "Set up. You can unlock with your face." : "Not set up yet.");
                var pv = pw ? Visibility.Visible : Visibility.Collapsed; oldRow.Visibility = pv; removePwBtn.Visibility = pv; facePwRow.Visibility = pv;
                if (cams != null && (ff || !camsLoaded)) { ShowCameras(cams, ff); camsLoaded = ff; }
            }));
        });
    }
}
