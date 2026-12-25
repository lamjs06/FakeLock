// The wallpaper card of Settings > Lock Screen: your folders as rows of pictures, one click puts one on the lock.
// Files stay where they are: style.json keeps the path ("wallpaper") and your folders ("wallFolders"). Only a 240 fps video gets a 60 fps copy in cache.
// C# 5 only (built with the .NET Framework csc).
using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;
using System.Threading;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Microsoft.Win32;
using IOPath = System.IO.Path;

partial class SettingsUi
{
    const int Few = 8;   // tiles of a folder before Show All: two rows
    static readonly string[] Films = { ".mp4", ".mov", ".m4v" }, Pics = { ".jpg", ".jpeg", ".png", ".bmp" };   // Films: the same list as playable() in video.rs
    StackPanel walls; readonly List<RadioButton> tiles = new List<RadioButton>();

    static bool IsFilm(string f) { return Films.Contains(IOPath.GetExtension(f).ToLowerInvariant()); }
    // what the lock shows, in the same order as picked() in app.rs. null = the desktop wallpaper
    string Picked()
    {
        return new[] { S("wallpaper"), Sys.P("wallpaper.mp4"), Sys.P("wallpaper.jpg") }.FirstOrDefault(File.Exists);
    }
    string WallSrc()
    {
        string f = Picked(); if (f != null) return f;
        try { using (var k = Registry.CurrentUser.OpenSubKey(@"Control Panel\Desktop")) { string w = k == null ? null : k.GetValue("WallPaper") as string; if (!string.IsNullOrEmpty(w) && File.Exists(w)) return w; } } catch (Exception e) { Sys.Log("reading the desktop wallpaper path", e); }
        return null;
    }
    static BitmapSource WallBmp(string f, int w) { return f == null ? null : IsFilm(f) ? Thumb(f, w) : ReadBmp(f, w); }

    void WallCard(StackPanel page)
    {
        var c = Card(page, "Wallpaper");
        var r = AddRow(c, "Wallpaper", "Same as your desktop", HStack(
            Btn("Add Folder...", AddFolder),
            Btn("Choose File...", () => { string f = PickFile("Wallpapers|" + string.Join(";", Pics.Concat(Films).Select(x => "*" + x))); if (f != null) PickWall(f); }),
            Btn("Desktop", () => { style["wallpaper"] = ""; style["wallpaperFilm"] = ""; Save(); foreach (string n in new[] { "wallpaper.jpg", "wallpaper.mp4", "wallpaper-frame.jpg" }) Del(n); OldFilms(null); UpdateWall(); Say("Using your desktop wallpaper"); })));
        wallHint = r.Hint; wallHint.TextWrapping = TextWrapping.NoWrap; wallHint.TextTrimming = TextTrimming.CharacterEllipsis;
        walls = new StackPanel(); c.Children.Add(walls); ShowFolders();
        AddRow(c, "Play video wallpaper", "Turn off to save battery; the first frame is shown instead.", Switch(On("liveWallpaper"), s => { style["liveWallpaper"] = s.IsChecked == true; Save(); }));
        win.Closing += (o, e) => { if (busy > 0) { e.Cancel = leaving = true; win.Hide(); } };
        string now = S("wallpaper"); if (now.Length > 0 && IsFilm(now) && !File.Exists(S("wallpaperFilm"))) MakeFilm(now);   // Settings was closed before it was ready
    }
    static void Del(string n) { try { File.Delete(Sys.P(n)); } catch (Exception e) { Sys.Log("deleting " + n, e); } }
    void UpdateWall()
    {
        string f = Picked(); wallHint.Text = f == null ? Lang.T("Same as your desktop") : IOPath.GetFileName(f); wallHint.Visibility = Visibility.Visible;
        foreach (var t in tiles) t.IsChecked = (string)t.Tag == f;
        string src = WallSrc();
        Work(() => { var b = WallBmp(src, 900); var soft = b == null ? null : Soft(b); Ui(() => { if (WallSrc() == src) ShowWall(b, soft); }); });
    }
    void PickWall(string f)
    {
        if (S("wallpaper") == f) return;
        style["wallpaper"] = f; style["wallpaperFilm"] = ""; Save(); UpdateWall(); Say("Wallpaper saved");
        if (IsFilm(f)) MakeFilm(f); else OldFilms(null);
    }

    // ---- folders ----
    List<string> Folders()
    {
        object v; style.TryGetValue("wallFolders", out v); var l = v as IEnumerable; return l == null || v is string ? new List<string>() : l.OfType<string>().ToList();
    }
    void AddFolder()
    {
        string dir = PickFolder(); if (dir == null) return;
        var l = Folders(); if (l.Contains(dir, StringComparer.OrdinalIgnoreCase)) { Say("This folder is already here"); return; }
        l.Add(dir); style["wallFolders"] = l; Save(); ShowFolders();
    }
    // the file dialog of Windows, asked for a folder
    string PickFolder()
    {
        var d = (IFileDialog)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("DC1C5A9C-E88A-4dde-A5A1-60F82A20AEF7")));
        try
        {
            d.SetOptions(0x20 | 0x40 | 0x800); d.SetTitle(Lang.T("Choose a folder with pictures or videos"));   // folders only, real ones, that exist
            if (d.Show(new System.Windows.Interop.WindowInteropHelper(win).Handle) != 0) return null;   // cancelled
            IShellItem i; d.GetResult(out i); string s; i.GetDisplayName(0x80058000, out s); return s;
        }
        catch (Exception e) { Sys.Log("folder dialog", e); return null; }
        finally { Marshal.ReleaseComObject(d); }
    }
    [ComImport, Guid("42f85136-db7e-439c-85f1-e4075d135fc8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IFileDialog
    {
        [PreserveSig] int Show(IntPtr owner); void SetFileTypes(); void SetFileTypeIndex(); void GetFileTypeIndex(); void Advise(); void Unadvise(); void SetOptions(uint o); void GetOptions(); void SetDefaultFolder(); void SetFolder(); void GetFolder();
        void GetCurrentSelection(); void SetFileName(); void GetFileName(); void SetTitle([MarshalAs(UnmanagedType.LPWStr)] string s); void SetOkButtonLabel(); void SetFileNameLabel(); void GetResult(out IShellItem i);
    }
    [ComImport, Guid("43826d1e-e718-42ee-bc55-a1e261c37bfe"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IShellItem { void BindToHandler(); void GetParent(); void GetDisplayName(uint kind, [MarshalAs(UnmanagedType.LPWStr)] out string s); }
    void ShowFolders()
    {
        walls.Children.Clear(); tiles.Clear();
        foreach (string dir in Folders()) FolderBlock(dir);
    }
    void FolderBlock(string dir)
    {
        var sp = new StackPanel { Margin = new Thickness(14, 11, 14, 11) };
        var line = new Border { Height = 1, Margin = new Thickness(14, 0, 0, 0) }; line.SetResourceReference(Border.BackgroundProperty, "Separator"); walls.Children.Add(line); walls.Children.Add(sp);
        var head = new DockPanel { LastChildFill = true };
        var all = Btn("Show All", () => { }, "Quiet"); all.Visibility = Visibility.Collapsed; DockPanel.SetDock(all, Dock.Right); head.Children.Add(all);
        var rem = Btn("Remove", () => { style["wallFolders"] = Folders().Where(x => x != dir).ToList(); Save(); ShowFolders(); }, "Quiet"); rem.ToolTip = Lang.T("Takes the folder off this list. Your files stay."); DockPanel.SetDock(rem, Dock.Right); head.Children.Add(rem);
        var ico = Tx(G(0xE8B7), 15); ico.FontFamily = glyphFont; ico.VerticalAlignment = VerticalAlignment.Center; ico.Margin = new Thickness(0, 0, 8, 0); head.Children.Add(ico);
        string label = IOPath.GetFileName(dir.TrimEnd('\\')); var name = Tx(label.Length > 0 ? label : dir, 13, null, FontWeights.SemiBold); name.TextTrimming = TextTrimming.CharacterEllipsis; name.VerticalAlignment = VerticalAlignment.Center; name.ToolTip = dir; head.Children.Add(name);
        sp.Children.Add(head);
        var grid = new UniformGrid { Columns = 4, Margin = new Thickness(-6, 6, -6, -4) }; sp.Children.Add(grid);
        Work(() => {
            List<string> files = null;
            try { files = Directory.GetFiles(dir).Where(f => Pics.Contains(IOPath.GetExtension(f).ToLowerInvariant()) || IsFilm(f)).Where(f => (File.GetAttributes(f) & FileAttributes.Hidden) == 0 && !IOPath.GetFileName(f).StartsWith("._")).OrderBy(f => IsFilm(f) ? 0 : 1).ThenBy(f => f, StringComparer.CurrentCultureIgnoreCase).ToList(); }
            catch (Exception e) { Sys.Log("wallpaper folder", e); }
            Ui(() => {
                if (files == null || files.Count == 0) { var n = Note(files == null ? "This folder cannot be opened. Is its drive connected?" : "No pictures or videos in this folder"); n.Margin = new Thickness(0, 6, 0, 0); sp.Children.Remove(grid); sp.Children.Add(n); return; }
                AddTiles(grid, files.Take(Few)); if (files.Count <= Few) return;
                bool open = false; all.Visibility = Visibility.Visible;
                all.Click += delegate {
                    open = !open; all.Content = Lang.T(open ? "Show Less" : "Show All");
                    if (open && grid.Children.Count == Few) AddTiles(grid, files.Skip(Few));
                    else for (int i = Few; i < grid.Children.Count; i++) grid.Children[i].Visibility = open ? Visibility.Visible : Visibility.Collapsed;
                };
            });
        });
    }
    void AddTiles(UniformGrid grid, IEnumerable<string> files)
    {
        string now = Picked(); var made = new List<RadioButton>();
        foreach (string f in files)
        {
            string file = f, label = IOPath.GetFileNameWithoutExtension(f);
            var t = new RadioButton { Style = (Style)Res("Wall"), GroupName = "wall", Tag = file, ToolTip = IOPath.GetFileName(f), IsChecked = file == now };
            t.Content = new TextBlock { Text = label, TextTrimming = TextTrimming.CharacterEllipsis }; AutomationProperties.SetName(t, IOPath.GetFileName(f));
            t.Checked += delegate { PickWall(file); }; grid.Children.Add(t); tiles.Add(t); made.Add(t);
        }
        Work(() => { foreach (var t in made) { string f = null; Ui(() => f = (string)t.Tag); var b = Thumb(f, 280); if (b != null) Ui(() => t.Background = new ImageBrush(b) { Stretch = Stretch.UniformToFill }); } });
    }

    // ---- away from the window's own thread ----
    static void Work(Action a) { var t = new Thread(() => { try { a(); } catch (Exception e) { Sys.Log("wallpapers", e); } }); t.IsBackground = true; t.SetApartmentState(ApartmentState.STA); t.Start(); }
    void Ui(Action a) { win.Dispatcher.Invoke(a); }

    // ---- the picture Windows itself shows for a file, pictures and videos alike ----
    [ComImport, Guid("bcc18b79-ba16-442f-80c4-8a59c30c463b"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IShellItemImageFactory { [PreserveSig] int GetImage(System.Drawing.Size size, int flags, out IntPtr bmp); }
    [DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = false)] static extern void SHCreateItemFromParsingName(string path, IntPtr ctx, [In] ref Guid id, [MarshalAs(UnmanagedType.Interface)] out IShellItemImageFactory item);
    [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr h);
    static BitmapSource Thumb(string f, int w)
    {
        IntPtr h = IntPtr.Zero;
        try
        {
            var id = typeof(IShellItemImageFactory).GUID; IShellItemImageFactory i; SHCreateItemFromParsingName(f, IntPtr.Zero, ref id, out i);
            if (i.GetImage(new System.Drawing.Size(w, w), 1 | 8, out h) != 0) return null;   // bigger is fine; a thumbnail or nothing, never the icon
            var b = System.Windows.Interop.Imaging.CreateBitmapSourceFromHBitmap(h, IntPtr.Zero, Int32Rect.Empty, BitmapSizeOptions.FromEmptyOptions()); b.Freeze(); return b;
        }
        catch (Exception e) { Sys.Log("picture of a wallpaper", e); return null; }
        finally { if (h != IntPtr.Zero) DeleteObject(h); }
    }

    // ---- 240 pictures a second are too many for the player (9 a second came out). The Mac's own videos carry a 60 a second
    //      layer that stands alone: it is copied out as it is, in about a second and with nothing lost ----
    int busy; bool leaving;   // the window waits, hidden, for a copy that is being made: a click, a close and Win + L may follow in one second
    void MakeFilm(string f)
    {
        busy++;
        Work(() => {
            string c = null; try { c = Slower(f); }
            finally { Ui(() => { busy--; try { if (c != null && S("wallpaper") == f) { style["wallpaperFilm"] = c; Save(); OldFilms(c); } } finally { if (leaving && busy == 0) win.Close(); } }); }
        });
    }
    static void OldFilms(string keep)
    {
        if (!Directory.Exists(Sys.P("cache"))) return;
        foreach (string x in Directory.GetFiles(Sys.P("cache"), "film-*.mov")) if (x != keep) try { File.Delete(x); } catch (Exception e) { Sys.Log("deleting an old video copy", e); }
    }
    // a copy with about 60 pictures a second, or null when the video is fine as it is.
    // shortcut: a fast video without such a layer plays as it is; encode it anew when somebody has one
    static string Slower(string f)
    {
        string ff = Sys.Ffmpeg(); if (ff == null) return null;
        var m = Regex.Match(Ff(ff, "-hide_banner -i \"" + f + "\""), @"Video:.*?([\d.]+) fps"); double fps;
        if (!m.Success || !double.TryParse(m.Groups[1].Value, System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out fps)) return null;
        int every = (int)Math.Round(fps / 60); if (every < 2) return null;
        var i = new FileInfo(f); string id = ((uint)(f.ToLowerInvariant() + "|" + i.Length + "|" + i.LastWriteTimeUtc.Ticks).GetHashCode()).ToString("x8");
        Directory.CreateDirectory(Sys.P("cache")); string to = Sys.P("cache\\film-" + id + ".mov"), tmp = Sys.P("cache\\film-" + Guid.NewGuid().ToString("N") + ".mov");
        if (File.Exists(to)) return to;
        string bad = Ff(ff, "-v error -y -i \"" + f + "\" -map 0:v:0 -c copy -bsf:v \"noise=amount=0:drop='gt(mod(round((pts-startpts)/duration)," + every + "),0)'\" -movflags +faststart \"" + tmp + "\"");
        if (bad.Length == 0) bad = Ff(ff, "-v error -i \"" + tmp + "\" -frames:v 120 -f null -");   // a picture that needs a dropped one says so here
        if (bad.Length > 0 || !File.Exists(tmp)) { Sys.Log("video wallpaper keeps its " + every * 60 + " fps", new Exception(bad.Split('\n')[0])); try { File.Delete(tmp); } catch (IOException) { } return null; }
        try { File.Move(tmp, to); } catch (IOException) { File.Delete(tmp); if (!File.Exists(to)) throw; }   // picked twice: the other one was first
        return to;
    }
    static string Ff(string exe, string args)
    {
        var psi = new ProcessStartInfo(exe, "-nostdin " + args) { UseShellExecute = false, CreateNoWindow = true, RedirectStandardError = true, StandardErrorEncoding = System.Text.Encoding.UTF8 };
        using (var p = Process.Start(psi)) { string s = p.StandardError.ReadToEnd(); p.WaitForExit(); return s; }
    }
}
