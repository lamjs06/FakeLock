// The welcome tour: six clean pages over the Settings window, each with a short demo; the island page is a film of the real island (art.ps1). Shown once, and again from General.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Effects;

partial class SettingsUi
{
    static readonly string[][] TourText = {
        new[] { "PlayIsland", "Your music, always within reach." },
        new[] { "Music, on top", "Click the island for the song, the controls and the lyrics. Slide the little pill below it for more." },
        new[] { "Your island, your way", "PlayIsland was first made for WacOS, where a menu bar keeps the top free. On Windows, the island can slide away from your windows." },
        new[] { "A lock screen worth seeing", "Press Win + L. Click the cover for full-screen artwork and lyrics." },
        new[] { "Drop it on the island", "Keep a file close, or follow a Quick Share as it goes." },
        new[] { "Make it yours", "All optional. Change it any time in Settings." },
        new[] { "Ten tools, one click away", "Translate, take notes, copy text from the screen and more. Click the grid below the island." },
        new[] { "Answer without leaving", "Messages show in the island. Rest the pointer on one to write back, or click it to open the app." },
        new[] { "Your own Home", "Choose up to four widgets for the page that opens first, in any size and order." } };
    // the pages in the order they come; the numbers are the places above
    static readonly int[] TourOrder = { 0, 1, 8, 6, 7, 3, 4, 2, 5 }; readonly Dictionary<int, Stage2> tourIsl = new Dictionary<int, Stage2>();
    static readonly double[] TourLoop = { 0, 0, 6.6, 8.0, 6.4, 0, 0, 0, 0 }, TourStill = { 0, 0, 1.6, 7.4, 2.7, 0, 0, 0, 0 };   // length of a demo; the moment shown when animations are off
    Grid tour; int tourAt = -1; Storyboard tourPlay; Drop tourDot; MediaElement film; TimeSpan filmAt; bool tourLight; CheckBox tuckSw; EventHandler tourSwap;
    T U<T>(string n) where T : class { return tour.FindName(n) as T; }

    public void ShowTour()
    {
        if (tour != null) return;
        using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream("Tour.xaml")) tour = (Grid)XamlReader.Load(s);
        var host = (Grid)((Border)win.Content).Child; Grid.SetColumnSpan(tour, 9); Panel.SetZIndex(tour, 99); host.Children.Add(tour); tourAt = -1;
        KeyboardNavigation.SetTabNavigation(tour, KeyboardNavigationMode.Cycle);
        foreach (int k in new[] { 6, 7, 8 }) { var sc = new Grid { Visibility = Visibility.Hidden }; tour.RegisterName("S" + k, sc); U<Grid>("Scenes").Children.Add(sc); tourIsl[k] = IslandOn(sc, 34); }
        TourLook(true); Look();
        U<Image>("Logo0").Source = win.Icon;
        for (int i = 0; i < TourText.Length; i++) { var dot = new Border { Width = 7, Height = 7, CornerRadius = new CornerRadius(3.5), Margin = new Thickness(4.5, 0, 4.5, 0) }; dot.SetResourceReference(Border.BackgroundProperty, "TDot"); U<StackPanel>("Dots").Children.Add(dot); }
        tourDot = new Drop(U<Border>("DotsBack"), U<Canvas>("DotsFront"), U<Border>("Dot"), 6, 5, 0);
        U<Button>("Next").Click += delegate { if (tourAt == TourText.Length - 1) EndTour(null); else TourPage(tourAt + 1); };
        U<Button>("Back").Click += delegate { if (tourAt > 0) TourPage(tourAt - 1); else Hello(); };
        U<Button>("Skip").Click += delegate { EndTour(null); };
        U<Button>("TourClose").Click += delegate { win.Close(); }; U<Button>("TourMin").Click += delegate { win.WindowState = WindowState.Minimized; };
        U<Border>("Drag").MouseLeftButtonDown += (o, e) => { if (e.LeftButton == MouseButtonState.Pressed) win.DragMove(); };
        tour.PreviewKeyDown += (o, e) => { if (hi != null) { if (hiEnd != null) { hiEnd(); e.Handled = true; } return; } if (e.Key == Key.Escape) { EndTour(null); e.Handled = true; } else if (e.Key == Key.Right && tourAt < TourText.Length - 1) { TourPage(tourAt + 1); e.Handled = true; } else if (e.Key == Key.Left && tourAt > 0) { TourPage(tourAt - 1); e.Handled = true; } };
        TourRows(); Lang.Retext(tour);
        tour.Loaded += delegate {
            TourPage(0); Hello(); };
    }
    // the colours of the tour, light or dark. A change fades: the old picture lies on top and goes away
    void TourLook(bool first)
    {
        if (!first && tourLight == LightTheme()) return; tourLight = LightTheme();
        if (!first && Motion && tour.ActualWidth > 0)
        {
            var corner = U<Grid>("LookAt"); double k = PresentationSource.FromVisual(tour) == null ? 1 : PresentationSource.FromVisual(tour).CompositionTarget.TransformToDevice.M11; corner.Opacity = 0;
            var b = new System.Windows.Media.Imaging.RenderTargetBitmap((int)(tour.ActualWidth * k), (int)(tour.ActualHeight * k), 96 * k, 96 * k, PixelFormats.Pbgra32); b.Render(tour); corner.Opacity = 1;
            var old = new Image { Source = b, Stretch = Stretch.Fill, IsHitTestVisible = false }; var host = tour; host.Children.Insert(host.Children.IndexOf(corner), old);
            var a = new System.Windows.Media.Animation.DoubleAnimation(1, 0, TimeSpan.FromMilliseconds(380)); a.Completed += delegate { host.Children.Remove(old); }; old.BeginAnimation(UIElement.OpacityProperty, a);
        }
        bool light = LightTheme(); string look = light ? "light" : "dark";
        foreach (var t in new[] { new[] { "TWin", "#1C1C1E", "#FFFFFF" }, new[] { "TInk", "#F5F5F7", "#1D1D1F" }, new[] { "TSoft", "#A1A1A6", "#6E6E73" }, new[] { "TRow", "#38383B", "#EFEFF2" }, new[] { "TApp", "#2A2A2D", "#FFFFFF" }, new[] { "TBar", "#37373B", "#ECECEE" }, new[] { "TDot", "#55555A", "#C7C7CC" }, new[] { "TKnob", "#6B6B70", "#1D1D1F" }, new[] { "TLine", "#22FFFFFF", "#14000000" } }) tour.Resources[t[0]] = Br(light ? t[2] : t[1]);
        U<Image>("Wave").Source = Picture("wave-" + look + ".png"); if (first) { var cover = Picture("cover.png"); ((ImageBrush)tour.FindName("A2")).ImageSource = cover; ((ImageBrush)tour.FindName("A3")).ImageSource = cover; }
        if (film != null && film.Position > TimeSpan.Zero) filmAt = film.Position; var at = first ? filmAt = TimeSpan.Zero : filmAt; if (film != null) film.Close(); film = null; U<Grid>("S1").Children.Clear(); Film(look, at, first || tourAt != 1);
    }
    // Auto, Light, Dark in the corner: a glass drop on a small track
    void Look()
    {
        var w = new StackPanel { Orientation = Orientation.Horizontal }; w.Resources["SegInk"] = Brushes.White; object v; string now = style.TryGetValue("look", out v) ? v as string : null;
        foreach (var o in new[] { new[] { null, "Auto", "Same as Windows" }, new[] { "light", "\uE706", "Light mode" }, new[] { "dark", "\uE708", "Dark mode" } })
        {
            string pick = o[0]; var r = new RadioButton { Style = (Style)Res("Pill"), GroupName = "look", Content = Lang.T(o[1]), IsChecked = pick == now, Margin = new Thickness(0), FontSize = 12.5, ToolTip = Lang.T(o[2]) };
            if (pick != null) { r.FontFamily = new FontFamily("Segoe Fluent Icons, Segoe MDL2 Assets"); r.FontSize = 14; } System.Windows.Automation.AutomationProperties.SetName(r, Lang.T(o[2]));
            r.Checked += delegate { if (pick == null) style.Remove("look"); else style["look"] = pick; Save(); Theme(); }; w.Children.Add(r);
        }
        U<Grid>("LookAt").Children.Add(Liquid.Choice(w, "TKnob", 0));
    }
    static System.Windows.Media.Imaging.BitmapImage Picture(string n)
    {
        var b = new System.Windows.Media.Imaging.BitmapImage(); b.BeginInit(); b.StreamSource = Assembly.GetExecutingAssembly().GetManifestResourceStream(n); b.CacheOption = System.Windows.Media.Imaging.BitmapCacheOption.OnLoad; b.EndInit(); b.Freeze(); return b;
    }
    // the player only reads files. Without it (Windows N) the page shows the still picture
    void Film(string look, TimeSpan at, bool wait)
    {
        var host = U<Grid>("S1"); host.Children.Add(new Image { Source = Picture("island-" + look + ".jpg"), Stretch = Stretch.Fill });
        if (!Motion) return;
        try
        {
            string f = System.IO.Path.Combine(System.IO.Path.GetTempPath(), "PlayIsland-" + look + ".mp4");
            using (var i = Assembly.GetExecutingAssembly().GetManifestResourceStream("island-" + look + ".mp4")) if (at == TimeSpan.Zero || !File.Exists(f) || new FileInfo(f).Length != i.Length) using (var o = File.Create(f)) i.CopyTo(o);   // it may still be open in the player
            film = new MediaElement { LoadedBehavior = MediaState.Manual, UnloadedBehavior = MediaState.Close, IsMuted = true, Stretch = Stretch.Fill, ScrubbingEnabled = true, Source = new Uri(f) }; var m = film;
            m.MediaEnded += delegate { m.Position = TimeSpan.Zero; m.Play(); }; m.MediaFailed += (o, e) => { Sys.Log("tour film", e.ErrorException); m.Visibility = Visibility.Collapsed; };
            m.MediaOpened += delegate { if (at > TimeSpan.Zero) m.Position = at; };
            host.Children.Add(m); m.Play(); if (wait) m.Pause();   // loaded now, ready when the page comes
        }
        catch (Exception e) { Sys.Log("tour film", e); }
    }
    void Pick(int n)
    {
        var host = U<Grid>("Pick"); host.Visibility = n == 2 ? Visibility.Visible : Visibility.Hidden; if (host.Children.Count > 0) return;
        var w = new StackPanel { Orientation = Orientation.Horizontal }; bool away = Slides();
        foreach (bool b in new[] { false, true }) { bool v = b; var r = new RadioButton { Style = (Style)Res("Pill"), GroupName = "tuck", Content = Lang.T(b ? "Slide away" : "Always show"), IsChecked = away == b, FontSize = 14 }; r.Checked += delegate { style["tuck"] = v; Save(); tuckSw.IsChecked = v; PlayDemo(2); }; w.Children.Add(r); }
        host.Children.Add(Segment(w));
    }
    bool Slides() { object v; return style.TryGetValue("tuck", out v) && v is bool && (bool)v; }   // missing = off

    void TourPage(int at)
    {
        int old = tourAt, n = TourOrder[at]; tourAt = at; bool move = Motion && old >= 0;
        U<Button>("Skip").Visibility = at < TourText.Length - 1 ? Visibility.Visible : Visibility.Hidden;
        if (n == 0) U<Button>("Next").Focus();
        var d = U<StackPanel>("Dots"); d.UpdateLayout(); var p = d.Children[at].TranslatePoint(new Point(0, 0), (UIElement)U<Border>("DotsBack").Parent); tourDot.Go(new Rect(p.X - 7, p.Y, 21, 7), move);
        Action swap = () => {
            for (int i = 0; i < TourText.Length; i++) U<Grid>("S" + i).Visibility = i == n ? Visibility.Visible : Visibility.Hidden; U<Border>("List").Visibility = n == 5 ? Visibility.Visible : Visibility.Hidden; Pick(n);
            if (film != null) { if (n == 1) { film.Position = filmAt = TimeSpan.Zero; film.Play(); } else film.Pause(); }
            U<TextBlock>("Title").Text = Lang.T(TourText[n][0]); U<TextBlock>("Text").Text = Lang.T(TourText[n][1]); U<Button>("Next").Content = Lang.T(at == TourText.Length - 1 ? "Get started" : "Continue");
            PlayDemo(n); if (n == 6) Opens(tourIsl[6], "tools", 520, 60); else if (n == 7) Opens(tourIsl[7], "reply", 560, 60); else if (n == 8) Opens(tourIsl[8], "home", 760, 60); };
        if (!move) { swap(); return; }
        // out through a blur, in through a blur, like a lens finding its focus
        foreach (string k in new[] { "Scenes", "List", "Words" }) Blur(U<FrameworkElement>(k), 20, 0, 170);
        U<FrameworkElement>("Cur").BeginAnimation(UIElement.OpacityProperty, null);
        var wait = new DoubleAnimation(0, TimeSpan.FromMilliseconds(170)); int want = at; tourSwap = null;
        tourSwap = delegate { if (tour == null || tourAt != want) return; swap(); foreach (string k in new[] { "Scenes", "List", "Words" }) Blur(U<FrameworkElement>(k), 0, 1, 420); var s = new ScaleTransform(1.06, 1.06); U<Grid>("Scenes").RenderTransform = s; var a = new DoubleAnimation(1, TimeSpan.FromMilliseconds(520)) { EasingFunction = new CubicEase() }; s.BeginAnimation(ScaleTransform.ScaleXProperty, a); s.BeginAnimation(ScaleTransform.ScaleYProperty, a); };
        wait.Completed += tourSwap; U<FrameworkElement>("Cur").BeginAnimation(UIElement.OpacityProperty, wait);
    }
    static void Blur(FrameworkElement e, double to, double show, int ms)
    {
        var b = e.Effect as BlurEffect; if (b == null) e.Effect = b = new BlurEffect { Radius = to == 0 ? 20 : 0 };
        var a = new DoubleAnimation(to, TimeSpan.FromMilliseconds(ms)) { EasingFunction = new CubicEase() }; if (to == 0) a.Completed += delegate { if (b.Radius < 0.01) e.Effect = null; };   // sharp text again
        b.BeginAnimation(BlurEffect.RadiusProperty, a); e.BeginAnimation(UIElement.OpacityProperty, new DoubleAnimation(show, TimeSpan.FromMilliseconds(ms)));
    }

    // ---- the demos: keys are "second:value", b = lands with a small overshoot, l = steady, h = jump ----
    void Keys(string n, string prop, string keys)
    {
        var e = U<FrameworkElement>(n);
        if (prop == "X" || prop == "Y" || prop == "S")
        {
            var g = e.RenderTransform as TransformGroup; if (g == null) { g = new TransformGroup(); g.Children.Add(new ScaleTransform()); g.Children.Add(new TranslateTransform()); e.RenderTransform = g; }
            if (prop == "S") { Path(e, "RenderTransform.Children[0].ScaleX", keys); Path(e, "RenderTransform.Children[0].ScaleY", keys); }
            else Path(e, "RenderTransform.Children[1]." + prop, keys); return;
        }
        Path(e, prop, keys);
    }
    void Path(FrameworkElement e, string path, string keys)
    {
        var a = new DoubleAnimationUsingKeyFrames();
        foreach (string k in keys.Split(' '))
        {
            char c = k[k.Length - 1]; bool mark = c == 'b' || c == 'l' || c == 'h'; string[] q = (mark ? k.Substring(0, k.Length - 1) : k).Split(':'); double v = double.Parse(q[1], CultureInfo.InvariantCulture); var t = KeyTime.FromTimeSpan(TimeSpan.FromSeconds(double.Parse(q[0], CultureInfo.InvariantCulture)));
            if (c == 'h') a.KeyFrames.Add(new DiscreteDoubleKeyFrame(v, t)); else if (c == 'l') a.KeyFrames.Add(new LinearDoubleKeyFrame(v, t));
            else a.KeyFrames.Add(new EasingDoubleKeyFrame(v, t, c == 'b' ? (IEasingFunction)new BackEase { Amplitude = 0.28, EasingMode = EasingMode.EaseOut } : new CubicEase { EasingMode = EasingMode.EaseInOut }));
        }
        Storyboard.SetTarget(a, e); Storyboard.SetTargetProperty(a, new PropertyPath(path)); tourPlay.Children.Add(a);
    }
    void Bars(string p) { string[] k = { "0:.3 .3:1 .6:.45 .9:.9 1.2:.3", "0:.8 .3:.35 .6:1 .9:.5 1.2:.8", "0:.5 .3:1 .6:.6 .9:.25 1.2:.5", "0:1 .3:.4 .6:.75 .9:1 1.2:1" };
        for (int i = 0; i < 4; i++) { string s = ""; for (int r = 0; r < 6; r++) foreach (string f in k[i].Split(' ')) { string[] q = f.Split(':'); s += (s == "" ? "" : " ") + (double.Parse(q[0], CultureInfo.InvariantCulture) + r * 1.2).ToString("0.0", CultureInfo.InvariantCulture) + ":" + q[1]; } Keys(p + (i + 1), "S", s); } }
    void PlayDemo(int n)
    {
        if (tourPlay != null) tourPlay.Remove(tour); tourPlay = new Storyboard(); double len = TourLoop[n];
        var cur = U<FrameworkElement>("Cur"); cur.BeginAnimation(UIElement.OpacityProperty, null); cur.Opacity = 0;
        if (n == 0) { Keys("Logo0", "S", "0:.35 .75:1b"); Keys("Logo0", "Opacity", "0:0 .25:1"); }
        if (n == 2 && !Slides()) { Keys("Win2", "Opacity", "0:0 .4:0 .7:1"); Keys("Win2", "S", "0:.86 .4:.86 .95:1b"); Keys("Isl2", "Y", "0:0 6.6:0"); Bars("C"); }
        if (n == 2 && Slides())
        {
            Keys("Win2", "Opacity", "0:0 .4:0 .7:1 6.2:1 6.5:0"); Keys("Win2", "S", "0:.86 .4:.86 .95:1b"); Bars("C");
            Keys("Isl2", "Y", "0:0 1.3:0 1.7:-70 3.5:-70 3.95:0b 5.1:0 5.5:-70 6.1:-70 6.5:0"); Keys("Cur", "Opacity", "0:0 1.8:0 2.0:1 5.9:1 6.2:0"); Keys("Cur", "X", "0:610 2.0:610 2.9:440 4.4:440 5.3:620"); Keys("Cur", "Y", "0:240 2.0:240 2.9:0 4.4:0 5.3:230");
        }
        if (n == 3)
        {
            Keys("Cur", "Opacity", "0:0 .7:0 .9:1 2.6:1 2.9:0"); Keys("Cur", "X", "0:620 .9:620 1.9:440"); Keys("Cur", "Y", "0:140 .9:140 1.9:238"); Keys("Cur", "S", "0:1 2.05:1 2.15:.86 2.3:1");
            Keys("Art3", "X", "0:0 2.2:0 2.9:-222"); Keys("Art3", "Y", "0:72 2.2:72 2.9:-10"); foreach (string q in new[] { "Width", "Height" }) Keys("Art3", q, "0:116 2.2:116 2.9:262"); foreach (string q in new[] { "RadiusX", "RadiusY" }) Keys("Art3", q, "0:26 2.2:26 2.9:32");
            Keys("Clock3", "Opacity", "0:1 2.2:1 2.5:0"); Keys("Lyr3", "Opacity", "0:0 2.6:0 3.1:1"); Keys("Lyr3", "Y", "0:26 2.6:26 3.2:0"); Keys("L1", "Opacity", "0:1 5.2:1 5.5:.42"); Keys("L2", "Opacity", "0:.42 5.2:.42 5.5:1");
        }
        if (n == 4)
        {
            Keys("File4", "X", "0:130 .8:130 2.1:397"); Keys("File4", "Y", "0:190 .8:190 2.1:36"); Keys("File4", "S", "0:1 2.4:1 2.75:.2"); Keys("File4", "Opacity", "0:0 .3:1 2.5:1 2.75:0");
            Keys("Cur", "Opacity", "0:0 .3:1 3.2:1 3.5:0"); Keys("Cur", "X", "0:182 .8:182 2.1:449 2.6:449 3.4:620"); Keys("Cur", "Y", "0:256 .8:256 2.1:102 2.6:102 3.4:220");
            Keys("P4", "Width", "0:202 1.3:202 1.75:340b 2.9:340 3.25:202"); Keys("P4", "Height", "0:46 1.3:46 1.75:156b 2.9:156 3.25:46"); foreach (string q in new[] { "RadiusX", "RadiusY" }) Keys("P4", q, "0:23 1.3:23 1.7:40 2.9:40 3.25:23");
            Keys("Drop4", "Opacity", "0:0 1.5:0 1.75:1 2.75:1 2.9:0"); Keys("Send4", "Opacity", "0:0 3.1:0 3.35:1 5.9:1 6.2:0"); Keys("Ring4", "StrokeDashOffset", "0:20.9 3.3:20.9 5.6:0");
        }
        if (tourPlay.Children.Count == 0) { tourPlay = null; return; }
        if (len > 0) { tourPlay.Duration = TimeSpan.FromSeconds(len); tourPlay.RepeatBehavior = RepeatBehavior.Forever; }
        tourPlay.Begin(tour, true); if (!Motion) { tourPlay.Pause(tour); tourPlay.SeekAlignedToLastTick(tour, TimeSpan.FromSeconds(n == 0 ? 0.75 : TourStill[n]), TimeSeekOrigin.BeginTime); }
    }

    // ---- the last page: real switches and buttons ----
    void TourRows()
    {
        Action<string, FrameworkElement> row = (text, ctl) => { var g = new DockPanel(); DockPanel.SetDock(ctl, Dock.Right); ctl.VerticalAlignment = VerticalAlignment.Center; AutomationProperties.SetName(ctl, Lang.T(text)); g.Children.Add(ctl); g.Children.Add(new TextBlock { Text = Lang.T(text), FontSize = 15, VerticalAlignment = VerticalAlignment.Center }); var rows = U<StackPanel>("Rows"); var line = new Border { Height = 47, Child = g, BorderThickness = new Thickness(0, rows.Children.Count > 0 ? 1 : 0, 0, 0) }; line.SetResourceReference(Border.BorderBrushProperty, "TLine"); rows.Children.Add(line); };
        Func<string, Action, Button> go = (text, act) => { var b = Btn(text, act); return b; };
        if (Sys.Off) { row("PlayIsland is switched off", go("Turn it on", () => EndTour("start"))); return; }
        row("Start with Windows", Switch(Sys.StartsWithWindows(), s => { bootSw.IsChecked = s.IsChecked; Sys.SetStartup(s.IsChecked == true); s.IsChecked = bootSw.IsChecked = Sys.StartsWithWindows(); }));
        row("Use Win + L for this lock screen", Switch(Sys.WinL(), s => { Sys.SetWinL(s.IsChecked == true); s.IsChecked = winlSw.IsChecked = Sys.WinL(); }));
        row("Password", go(Sys.HasPassword() ? "Change" : "Set", () => EndTour("password")));
        row("Face ID", go(FaceSaved() ? "Manage" : "Set up", () => EndTour("face")));
        row("City for the weather", go("Choose", () => EndTour("look")));
    }
    void EndTour(string page)
    {
        if (tour == null || !tour.IsHitTestVisible) return; tour.IsHitTestVisible = false; style["tour"] = true; style["news"] = NewsOf; Save();
        if (page != null) ShowPage(page); var gone = tour;
        Action end = () => { if (tourPlay != null) tourPlay.Remove(gone); tourPlay = null; if (film != null) film.Close(); film = null; ((Panel)gone.Parent).Children.Remove(gone); tour = null; if (!Sys.Off && Sys.LockPids().Count == 0) Sys.StartLock(); RefreshStatus(); };   // the search for a running copy is slow: after the fade
        if (!Motion) { end(); return; }
        gone.RenderTransform = new ScaleTransform(1, 1); var a = new DoubleAnimation(1.06, TimeSpan.FromMilliseconds(380)) { EasingFunction = new CubicEase() }; gone.RenderTransform.BeginAnimation(ScaleTransform.ScaleXProperty, a); gone.RenderTransform.BeginAnimation(ScaleTransform.ScaleYProperty, a);
        var f = new DoubleAnimation(0, TimeSpan.FromMilliseconds(380)); f.Completed += delegate { end(); }; gone.BeginAnimation(UIElement.OpacityProperty, f);
    }
}
