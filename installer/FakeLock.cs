// FakeLock.exe: one-file installer + launcher. Built by installer\build.ps1 with the .NET Framework csc
// (C# 5, no newer syntax). The app files ride along as an embedded zip ("app.zip").
//   First run / newer version: copies the app to %LOCALAPPDATA%\FakeLock, adds a Start menu shortcut
//   and an Apps & features entry, then opens the Settings window (Settings.cs).
//   Later runs: just opens Settings.   /uninstall: Settings' uninstall flow.   /quiet: install or update only.
using System;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Management;
using System.Reflection;
using System.Windows.Forms;
using Microsoft.Win32;

[assembly: AssemblyTitle("FakeLock")]
[assembly: AssemblyProduct("FakeLock")]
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
            bool uninstall = arg == "uninstall", quiet = arg == "quiet";   // quiet: install/update only, no prompt, no window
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
                        "Install FakeLock for this user?\n\nIt goes to " + Dir + " and needs no admin rights.\n\n" +
                        "FakeLock is a cosmetic lock screen, not real security.",
                        "FakeLock", MessageBoxButtons.OKCancel, MessageBoxIcon.Information) != DialogResult.OK)
                    return 1;
                bool wasRunning = StopLock();
                Directory.CreateDirectory(Dir);
                Extract();
                string exe = Path.Combine(Dir, "FakeLock.exe");
                if (!inDir) CopyRetry(self, exe);
                File.WriteAllText(verFile, ver);
                Shortcut(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "FakeLock.lnk"), exe, "");
                Register(exe, ver);
                if (wasRunning) StartLock();   // update: bring the lock back on the new files
            }
            if (quiet) return 0;
            // ran from Downloads / temp: open the installed copy, so the taskbar, pins and later updates use it
            if (!inDir && !uninstall) { Process.Start(Path.Combine(Dir, "FakeLock.exe")); return 0; }
            if (uninstall) { Sys.Root = Dir; Sys.Uninstall(); return 0; }
            Sys.Root = Dir;
            SettingsUi.Run(ver);
            return 0;
        }
        catch (Exception e)
        {
            MessageBox.Show("FakeLock could not start:\n\n" + e.Message, "FakeLock", MessageBoxButtons.OK, MessageBoxIcon.Error);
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
                try { Process.GetProcessById(Convert.ToInt32(p["ProcessId"])).Kill(); any = true; } catch { }
            }
        if (any) System.Threading.Thread.Sleep(500);
        return any;
    }

    static void StartLock()
    {
        Process.Start(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.System), "wscript.exe"),
            "\"" + Path.Combine(Dir, "launcher.vbs") + "\"");
    }

    static void Shortcut(string lnk, string target, string arguments)
    {
        Type t = Type.GetTypeFromProgID("WScript.Shell");
        object sh = Activator.CreateInstance(t);
        object sc = t.InvokeMember("CreateShortcut", BindingFlags.InvokeMethod, null, sh, new object[] { lnk });
        Type st = sc.GetType();
        st.InvokeMember("TargetPath", BindingFlags.SetProperty, null, sc, new object[] { target });
        st.InvokeMember("Arguments", BindingFlags.SetProperty, null, sc, new object[] { arguments });
        st.InvokeMember("WorkingDirectory", BindingFlags.SetProperty, null, sc, new object[] { Dir });
        st.InvokeMember("Description", BindingFlags.SetProperty, null, sc, new object[] { "FakeLock settings" });
        st.InvokeMember("Save", BindingFlags.InvokeMethod, null, sc, null);
    }

    static void Register(string exe, string ver)
    {
        using (var k = Registry.CurrentUser.CreateSubKey(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\FakeLock"))
        {
            k.SetValue("DisplayName", "FakeLock");
            k.SetValue("DisplayVersion", ver);
            k.SetValue("Publisher", "FakeLock");
            k.SetValue("DisplayIcon", exe);
            k.SetValue("InstallLocation", Dir);
            k.SetValue("UninstallString", "\"" + exe + "\" /uninstall");
            k.SetValue("NoModify", 1, RegistryValueKind.DWord);
            k.SetValue("NoRepair", 1, RegistryValueKind.DWord);
        }
    }
}
