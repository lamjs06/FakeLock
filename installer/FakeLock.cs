// FakeLock.exe: one-file installer + launcher. Built by installer\build.ps1 with the .NET Framework csc
// (C# 5, no newer syntax). The app files ride along as an embedded zip ("app.zip").
//   First run / newer version: copies the app to %LOCALAPPDATA%\FakeLock, adds a Start menu shortcut
//   and an Apps & features entry, then opens the Settings window (Settings.cs).
//   Later runs: just opens Settings.   /uninstall: Settings' uninstall flow.   /quiet: install or update only.
using System;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Management;
using System.Reflection;
using System.Windows.Forms;
using Microsoft.Win32;

[assembly: AssemblyTitle("PlayIsland")]
[assembly: AssemblyProduct("PlayIsland")]
[assembly: AssemblyDescription("Mac-style lock screen and Dynamic Island for Windows")]
[assembly: AssemblyVersion("1.0.0.0")]

static class Program
{
    static string Dir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "FakeLock");

    [STAThread]
    static int Main(string[] args)
    {
        try
        {
            string arg = args.Length > 0 ? args[0].TrimStart('/', '-').ToLowerInvariant() : "";
            if (arg == "home") { Sys.Root = Dir; Lang.Load(); SettingsUi.RunHome(); return 0; }   // the Home editor, opened by the island
            if (arg == "logon") { Logon(); return 0; }   // Start with Windows: skips the install checks, starts as fast as possible
            bool uninstall = arg == "uninstall", quiet = arg == "quiet";   // quiet: install/update only, no prompt, no window
            Sys.Root = Dir; Lang.Load();
            string self = Assembly.GetExecutingAssembly().Location;
            string ver = ReadResText("version.txt");
            string verFile = Path.Combine(Dir, "version.txt");
            string installed = File.Exists(verFile) ? File.ReadAllText(verFile).Trim() : null;
            bool inDir = string.Equals(Path.GetDirectoryName(self).TrimEnd('\\'), Dir.TrimEnd('\\'), StringComparison.OrdinalIgnoreCase);

            string exeDir = Path.GetDirectoryName(self);
            // dev / portable: an exe sitting next to lock.ps1 (outside the install dir) uses that folder, no install
            if (!inDir && !quiet && File.Exists(Path.Combine(exeDir, "lock.ps1")))
            {
                Sys.Root = exeDir;
                if (uninstall) Sys.Uninstall(); else SettingsUi.Run("dev");
                return 0;
            }
            if (!uninstall && installed != ver)
            {
                if (installed == null && !quiet && MessageBox.Show(
                        string.Format(Lang.T("Install PlayIsland for this user?\n\nIt goes to {0} and needs no admin rights.\n\nPlayIsland is a cosmetic lock screen, not real security."), Dir),
                        "PlayIsland", MessageBoxButtons.OKCancel, MessageBoxIcon.Information) != DialogResult.OK)
                    return 1;
                bool wasRunning = StopLock();
                Directory.CreateDirectory(Dir);
                if (installed != null) File.WriteAllText(Path.Combine(Dir, "updated.txt"), installed);   // Settings then shows what is new, not the whole tour
                Extract();
                string exe = Path.Combine(Dir, "FakeLock.exe");
                if (!inDir) CopyRetry(self, exe);
                File.WriteAllText(verFile, ver);
                Sys.Shortcut(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "PlayIsland.lnk"), exe, "", Dir, "PlayIsland settings");
                File.Delete(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "FakeLock.lnk"));   // its name before 2.0
                Register(exe, ver);
                if (wasRunning) StartLock();   // update: bring the lock back on the new files
            }
            if (quiet) return 0;
            // ran from Downloads / temp: open the installed copy, so the taskbar, pins and later updates use it
            if (!inDir && !uninstall) { Process.Start(Path.Combine(Dir, "FakeLock.exe")); return 0; }
            if (uninstall) { Sys.Root = Dir; Sys.Uninstall(); return 0; }
            Sys.Root = Dir;
            try { Sys.MoveStartupToTask(); } catch (Exception e) { Sys.Log("moving Start with Windows to a logon task", e); }
            SettingsUi.Run(ver);
            return 0;
        }
        catch (Exception e)
        {
            MessageBox.Show(Lang.T("PlayIsland could not start") + ":\n\n" + e.Message, "PlayIsland", MessageBoxButtons.OK, MessageBoxIcon.Error);
            return 2;
        }
    }

    // an update started from Settings: the old FakeLock.exe is still closing, so retry for a few seconds
    static void CopyRetry(string from, string to)
    {
        for (int i = 0; ; i++)
        {
            try { File.Copy(from, to, true); return; }
            catch (IOException) { if (i >= 40) throw; System.Threading.Thread.Sleep(250); }
        }
    }

    static string ReadResText(string name)
    {
        using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream(name))
        using (var r = new StreamReader(s)) return r.ReadToEnd().Trim();
    }

    // app files only; user data (password.txt, face.dat, style.json, pictures) is never in the zip, so it survives updates
    static void Extract()
    {
        using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream("app.zip"))
        using (var z = new ZipArchive(s, ZipArchiveMode.Read))
        {
            string root = Path.GetFullPath(Dir) + "\\";
            foreach (var e in z.Entries)
            {
                if (string.IsNullOrEmpty(e.Name)) continue;
                string dest = Path.GetFullPath(Path.Combine(Dir, e.FullName.Replace('/', '\\')));
                if (!dest.StartsWith(root, StringComparison.OrdinalIgnoreCase)) continue;   // no ..\ escapes
                Directory.CreateDirectory(Path.GetDirectoryName(dest));
                using (var i = e.Open()) using (var o = File.Create(dest)) i.CopyTo(o);
            }
        }
    }

    static bool StopLock()
    {
        bool any = false;
        using (var q = new ManagementObjectSearcher("SELECT ProcessId, CommandLine FROM Win32_Process WHERE Name='powershell.exe'"))
            foreach (ManagementObject p in q.Get())
            {
                string cl = (p["CommandLine"] ?? "").ToString();
                if (cl.IndexOf(Dir, StringComparison.OrdinalIgnoreCase) < 0 || cl.IndexOf("lock.ps1", StringComparison.OrdinalIgnoreCase) < 0) continue;
                try { Process.GetProcessById(Convert.ToInt32(p["ProcessId"])).Kill(); any = true; } catch (Exception e) { Sys.Log("stopping lock.ps1 before the update", e); }
            }
        // a running program cannot be replaced
        foreach (string n in new[] { "FakeLockR", "FaceHelper" }) foreach (var p in Process.GetProcessesByName(n)) using (p) try { p.Kill(); p.WaitForExit(3000); if (n == "FakeLockR") any = true; } catch (Exception e) { Sys.Log("stopping " + n + " before the update", e); }
        if (any) System.Threading.Thread.Sleep(500);
        return any;
    }

    static void StartLock()
    {
        Process.Start(Path.Combine(Dir, "FakeLockR.exe"));
    }

    // Start with Windows. Starting the lock (wscript > PowerShell > WPF) takes seconds, so with
    // "Show PlayIsland at logon" on, the wallpaper covers the desktop at once until lock.ps1 signals it is drawn.
    static void Logon()
    {
        string root = Path.GetDirectoryName(Assembly.GetExecutingAssembly().Location);
        Func<string, string> p = n => Path.Combine(root, n);
        if (File.Exists(p("FakeLockR.exe"))) { Process.Start(p("FakeLockR.exe"), "--logon"); return; }   // the Rust app draws the lock itself, at once
        Process.Start(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.System), "wscript.exe"), "\"" + p("launcher.vbs") + "\"");
        try { Sys.MoveStartupToTask(); } catch (Exception e) { Sys.Log("moving Start with Windows to a logon task", e); }   // once: then the task starts us
        string st = File.Exists(p("style.json")) ? File.ReadAllText(p("style.json")) : "";
        if (!System.Text.RegularExpressions.Regex.IsMatch(st, "\"logonLock\"\\s*:\\s*true") ||
            System.Text.RegularExpressions.Regex.IsMatch(st, "\"lockScreen\"\\s*:\\s*false")) return;   // same rule as lock.ps1
        using (var ready = new System.Threading.EventWaitHandle(false, System.Threading.EventResetMode.ManualReset, @"Local\FakeLockCover"))
        {
            // same pick as Resolve-WallpaperStill in lock.ps1: the video's frame only while the video is there
            // (a frame left from an old video flashed up before the lock showed the desktop wallpaper)
            string img = new[] { p("wallpaper.jpg"), File.Exists(p("wallpaper.mp4")) ? p("wallpaper-frame.jpg") : null,
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), @"Microsoft\Windows\Themes\TranscodedWallpaper") }
                .FirstOrDefault(File.Exists);
            var f = new CoverForm();
            f.FormBorderStyle = FormBorderStyle.None; f.StartPosition = FormStartPosition.Manual; f.Bounds = Screen.PrimaryScreen.Bounds;
            f.TopMost = true; f.ShowInTaskbar = false; f.BackColor = System.Drawing.Color.Black;
            try { if (img != null) using (var fs = File.OpenRead(img)) f.Img = System.Drawing.Image.FromStream(new MemoryStream(ReadAll(fs))); } catch (Exception e) { Sys.Log("logon cover wallpaper (plain black instead)", e); }
            var t = new Timer { Interval = 50 }; var started = DateTime.Now;
            // fail-safe: never leave a cover with no lock behind it for more than 30 s
            t.Tick += (s, e) => { if (ready.WaitOne(0) || (DateTime.Now - started).TotalSeconds > 30) { t.Stop(); f.Close(); } };
            t.Start();
            Application.Run(f);
        }
    }
    static byte[] ReadAll(Stream s) { var m = new MemoryStream(); s.CopyTo(m); return m.ToArray(); }
    class CoverForm : Form
    {
        public System.Drawing.Image Img;
        protected override bool ShowWithoutActivation { get { return true; } }   // the lock takes the keyboard, not the cover
        protected override void OnPaintBackground(PaintEventArgs e)
        {
            e.Graphics.Clear(System.Drawing.Color.Black);
            if (Img == null) return;
            float k = Math.Max((float)Width / Img.Width, (float)Height / Img.Height);   // fill and crop, like the lock's UniformToFill
            float w = Img.Width * k, h = Img.Height * k;
            e.Graphics.DrawImage(Img, (Width - w) / 2, (Height - h) / 2, w, h);
        }
    }

    static void Register(string exe, string ver)
    {
        using (var k = Registry.CurrentUser.CreateSubKey(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\FakeLock"))
        {
            k.SetValue("DisplayName", "PlayIsland");
            k.SetValue("DisplayVersion", ver);
            k.SetValue("Publisher", "PlayIsland");
            k.SetValue("DisplayIcon", exe);
            k.SetValue("InstallLocation", Dir);
            k.SetValue("UninstallString", "\"" + exe + "\" /uninstall");
            k.SetValue("NoModify", 1, RegistryValueKind.DWord);
            k.SetValue("NoRepair", 1, RegistryValueKind.DWord);
        }
    }
}
