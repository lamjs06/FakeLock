// The Home editor: the island's Home page on your wallpaper, with every widget below it. Click or drag to add, drag to arrange, drag the right edge to resize.
// The pictures are drawn by the island itself just before it opens this window (rust/src/tools.rs, pictures).
using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Effects;
using System.Windows.Media.Imaging;
using System.Windows.Shapes;

partial class SettingsUi
{
    // key, name, what it shows, picture, kind
    static readonly string[][] Widgets = {
        new[] { "player", "Now playing", "Song and controls", "player", "Media" }, new[] { "calendar", "Calendar", "Your next events", "calendar", "Productivity" }, new[] { "timer", "Focus timer", "Focus and break", "focus", "Productivity" }, new[] { "notes", "Notes", "Your notepad", "notes", "Productivity" },
        new[] { "stats", "System Stats", "Two live numbers", "stats", "System" }, new[] { "breather", "Breather", "Eyes, stretch, water", "breather", "Productivity" }, new[] { "files", "Files", "The last files on the shelf", "files", "System" }, new[] { "tools", "Tools", "Four tools, one click", "tools", "Productivity" } };
    static readonly object[][] Presets = { new object[] { "Music only", new[] { "player" } }, new object[] { "Study", new[] { "timer", "notes", "calendar" } }, new object[] { "Work", new[] { "player", "calendar", "tools" } }, new object[] { "This PC", new[] { "stats", "files", "player" } }, new object[] { "Everything", new[] { "player", "timer", "stats", "notes" } }, new object[] { "Empty", new string[0] } };
    static readonly double[] Sizes = { 0.85, 1, 1.25 };
    const int Most = 4;
    List<string> homeNow; readonly Dictionary<string, double> edSize = new Dictionary<string, double>(); int slots = 3; Window ed; Border edIsland; StackPanel edRow; WrapPanel edAll; Canvas edTop; TextBlock edCount; string edKind = "All", edFind = ""; bool edPresets; Action<int> edSlot;
    readonly Dictionary<string, ImageSource> edPics = new Dictionary<string, ImageSource>(); string dragKey, sizeKey; Point dragFrom; double sizeFrom; Image dragGhost; Drop edDrop; Border edUnder; Canvas edFront;

    public static void RunHome()
    {
        var app = new Application(); var ui = new SettingsUi(); ui.LoadStyle(); ui.BuildEditor(); ui.ed.Loaded += delegate { ui.ed.Activate(); }; app.Run(ui.ed);
    }
    // the same start as the island: without a choice it is the player, and the day if there is a calendar
    static List<string> HomeDefault() { var l = new List<string> { "player" }; if (File.Exists(Sys.P("calendar.txt"))) l.Add("calendar"); return l; }
    static string SizeName(double z) { return z < 0.9 ? "85" : z > 1.1 ? "125" : "100"; }

    // ---- what floats over the wallpaper is glass (Liquid.cs): the bar, the search and the drops. Cards and widgets are content, so they are plain ----
    FrameworkElement edBack;   // the wallpaper the glass looks at
    static readonly ControlTemplate Bare = (ControlTemplate)System.Windows.Markup.XamlReader.Parse("<ControlTemplate xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' TargetType='ContentControl'><Border Background='Transparent'><ContentPresenter HorizontalAlignment='Center' VerticalAlignment='Center'/></Border></ControlTemplate>");
    // the wallpaper out of focus, made once and small: every piece of glass looks at it
    static ImageSource Soft(ImageSource wall)
    {
        double h = 300, w = h * wall.Width / wall.Height; var v = new DrawingVisual { Effect = new BlurEffect { Radius = 14 } }; using (var d = v.RenderOpen()) d.DrawImage(wall, new Rect(0, 0, w, h)); var b = new RenderTargetBitmap((int)w, (int)h, 96, 96, PixelFormats.Pbgra32); b.Render(v); b.Freeze(); return b;
    }
    static readonly Color Chosen = Color.FromRgb(0x40, 0x9C, 0xFF);
    static Border Flat(double round, string fill) { return new Border { CornerRadius = new CornerRadius(round), Background = Br(fill) }; }
    // a light line round a piece of glass, brighter above and below
    static Border Edge(double round, double k = 1) { return new Border { CornerRadius = new CornerRadius(round), BorderThickness = new Thickness(1), IsHitTestVisible = false, BorderBrush = new LinearGradientBrush(new GradientStopCollection { new GradientStop(Color.FromArgb((byte)(34 * k), 255, 255, 255), 0), new GradientStop(Color.FromArgb((byte)(14 * k), 255, 255, 255), 0.35), new GradientStop(Color.FromArgb((byte)(12 * k), 255, 255, 255), 0.7), new GradientStop(Color.FromArgb((byte)(30 * k), 255, 255, 255), 1) }, 90) }; }
    // a capsule of glass over the wallpaper with something on it
    Grid Glass(double high, string tint, UIElement on, double edge = 1) { var g = new Grid { Height = high, Children = { Liquid.Plate(edBack, high / 2, high / 2), Flat(high / 2, tint), Edge(high / 2, edge) } }; g.Children.Add(on); return g; }
    Button EdBtn(string text, string tint, string lit, Action go, double pad = 18)
    {
        var t = Tx(text, 14, "#FFFFFF", FontWeights.SemiBold); t.VerticalAlignment = VerticalAlignment.Center; t.HorizontalAlignment = HorizontalAlignment.Center; t.Margin = new Thickness(pad, 0, pad, 0); var g = Glass(40, tint, t);
        var b = new Button { Template = Bare, Content = g, Height = 40, Margin = new Thickness(10, 0, 0, 0), Cursor = Cursors.Hand, VerticalAlignment = VerticalAlignment.Top }; AutomationProperties.SetName(b, Lang.T(text)); b.Click += delegate { go(); };
        b.MouseEnter += delegate { ((Border)g.Children[1]).Background = Br(lit); }; b.MouseLeave += delegate { ((Border)g.Children[1]).Background = Br(tint); }; return b;
    }
    // a small flat round button on a widget
    static Button EdDot(string text, string name, Action go)
    {
        var f = Flat(12, "#59606068"); var t = Tx(text, 14, "#FFFFFF", FontWeights.SemiBold); t.HorizontalAlignment = HorizontalAlignment.Center; t.VerticalAlignment = VerticalAlignment.Center; t.Margin = new Thickness(0, -2, 0, 0); f.Width = f.Height = 24; f.Child = t;
        var b = new Button { Template = Bare, Content = f, Width = 24, Height = 24, Cursor = Cursors.Hand }; AutomationProperties.SetName(b, Lang.T(name)); b.Click += delegate { go(); }; b.MouseEnter += delegate { f.Background = Br("#8C70707A"); }; b.MouseLeave += delegate { f.Background = Br("#59606068"); }; return b;
    }
    // a track with a drop of glass that slides to the chosen word; the mouse can also drag it
    FrameworkElement EdSegment(string[] items, int at, Action<int> pick, out Action<int> show)
    {
        var row = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(3) }; bool quiet = true; var all = new RadioButton[items.Length];
        for (int i = 0; i < items.Length; i++)
        {
            int n = i; var t = Tx(items[i], 14, "#FFFFFF", FontWeights.SemiBold); t.Margin = new Thickness(17, 0, 17, 0); var r = all[i] = new RadioButton { Template = Bare, Content = t, Height = 34, Cursor = Cursors.Hand, IsChecked = i == at }; AutomationProperties.SetName(r, Lang.T(items[i])); var ink = new SolidColorBrush(i == at ? Chosen : System.Windows.Media.Colors.White); t.Foreground = ink;
            // the word takes its colour while the drop comes over it
            Action<Color> turn = to => { if (Motion && r.IsLoaded) ink.BeginAnimation(SolidColorBrush.ColorProperty, new ColorAnimation(to, TimeSpan.FromMilliseconds(260))); else { ink.BeginAnimation(SolidColorBrush.ColorProperty, null); ink.Color = to; } };
            r.Checked += delegate { turn(Chosen); if (!quiet) pick(n); }; r.Unchecked += delegate { turn(System.Windows.Media.Colors.White); }; row.Children.Add(r);
        }
        var drop = Liquid.Choice(row, "EdKnob", 0); drop.Resources["EdKnob"] = Br("#CC000000");
        // shown from outside: nothing is picked again
        show = i => { quiet = true; all[i].IsChecked = true; quiet = false; }; quiet = false; var g = Glass(40, "#B31C1C1E", drop); g.HorizontalAlignment = HorizontalAlignment.Left; return g;
    }
    // the calendar is an empty sheet: today's date is written on it
    static ImageSource Dated(ImageSource sheet)
    {
        var g = new DrawingGroup(); using (var d = g.Open())
        {
            d.DrawImage(sheet, new Rect(0, 0, 192, 192)); var c = CultureInfo.GetCultureInfo(Lang.Zh ? "zh-CN" : "en-US"); var now = DateTime.Now;
            Action<string, double, double, FontWeight, string> line = (s, y, size, w, ink) => { var t = new FormattedText(s, c, FlowDirection.LeftToRight, new Typeface(new FontFamily("SF Pro Text, Segoe UI Variable Text, Segoe UI, Microsoft YaHei UI"), FontStyles.Normal, w, FontStretches.Normal), size, Br(ink)); d.DrawText(t, new Point(96 - t.Width / 2, y - t.Height / 2)); };
            line(now.ToString("ddd", c).ToUpperInvariant(), 51, 35, FontWeights.Bold, "#FF3B30"); line(now.Day.ToString(), 115, 96, FontWeights.Normal, "#1C1C1E");
        }
        var i = new DrawingImage(g); i.Freeze(); return i;
    }
    static ImageSource ToolIcon(string n) { try { var p = Picture("icon-" + n + ".png"); return n == "calendar" ? Dated(p) : p; } catch (Exception e) { Sys.Log("picture " + n, e); return null; } }
    static Image IconOf(string n, double size) { var i = new Image { Source = ToolIcon(n), Width = size, Height = size }; RenderOptions.SetBitmapScalingMode(i, BitmapScalingMode.HighQuality); return i; }

    void BuildEditor()
    {
        object saved; homeNow = new List<string>(); if (style.TryGetValue("home", out saved) && saved is IEnumerable && !(saved is string)) foreach (string s in ((IEnumerable)saved).Cast<object>().Select(o => o.ToString())) { var p = s.Split(':'); double z; if (homeNow.Contains(p[0]) || homeNow.Count >= Most || !Widgets.Any(w => w[0] == p[0])) continue; homeNow.Add(p[0]); if (p.Length > 1 && double.TryParse(p[1], NumberStyles.Float, CultureInfo.InvariantCulture, out z)) edSize[p[0]] = Sizes.OrderBy(q => Math.Abs(q - z)).First(); } else homeNow = HomeDefault();
        slots = Math.Min(Most, Math.Max(homeNow.Count + (homeNow.Count < Most ? 1 : 0), 2)); Liquid.Buttons();
        foreach (var w in Widgets) foreach (double z in Sizes) { string f = w[0] + "-" + SizeName(z); try { var b = new BitmapImage(); b.BeginInit(); b.CacheOption = BitmapCacheOption.OnLoad; b.CreateOptions = BitmapCreateOptions.IgnoreImageCache; b.UriSource = new Uri(System.IO.Path.Combine(Sys.P("widgets"), f + ".png")); b.EndInit(); b.Freeze(); edPics[f] = b; } catch (Exception e) { Sys.Log("picture of the widget " + f, e); } }
        ed = new Window { Title = "PlayIsland", WindowStyle = WindowStyle.None, ResizeMode = ResizeMode.NoResize, Background = Br("#101014"), Left = 0, Top = 0, Width = SystemParameters.PrimaryScreenWidth, Height = SystemParameters.PrimaryScreenHeight, Topmost = true, ShowInTaskbar = false, Foreground = Brushes.White, FontSize = 14, UseLayoutRounding = true, FontFamily = new FontFamily("SF Pro Text, Segoe UI Variable Text, Segoe UI, PingFang UI SC, PingFang SC, Microsoft YaHei UI") };
        // your wallpaper, far out of focus, under everything
        ImageSource wall = WallBmp(WallSrc(), 1600); var all = new Grid { ClipToBounds = true }; var under = new Grid { ClipToBounds = true }; edBack = under; if (wall != null) under.Children.Add(new Image { Source = Soft(wall), Stretch = Stretch.UniformToFill, Margin = new Thickness(-60) }); under.Children.Add(new Border { Background = Br("#A60A0A14") }); all.Children.Add(under);
        edTop = new Canvas { IsHitTestVisible = false }; var page = new DockPanel { MaxWidth = 1280, Margin = new Thickness(40, 30, 40, 0) }; all.Children.Add(page); all.Children.Add(edTop); ed.Content = all;
        var bar = new DockPanel { LastChildFill = false }; DockPanel.SetDock(bar, Dock.Top); page.Children.Add(bar); Action<int> none;
        var btns = HStack(EdBtn("Reset", "#B31C1C1E", "#CC2C2C2E", () => { homeNow = HomeDefault(); edSize.Clear(); EdFill(); }), EdBtn("Cancel", "#B31C1C1E", "#CC2C2C2E", () => EdClose()), EdBtn("Done", "#B85A62F0", "#E06A72FF", EdSave, 22)); DockPanel.SetDock(btns, Dock.Right); bar.Children.Add(btns);
        var view = EdSegment(new[] { "Gallery", "Presets" }, 0, i => { edPresets = i == 1; EdFill(); }, out none); DockPanel.SetDock(view, Dock.Right); bar.Children.Add(view);
        var head = Tx("Home", 26, "#FFFFFF", FontWeights.SemiBold); head.VerticalAlignment = VerticalAlignment.Center; head.Margin = new Thickness(4, 0, 22, 0); bar.Children.Add(head); bar.Children.Add(EdSegment(new[] { "1", "2", "3", "4" }, slots - 1, i => { slots = i + 1; while (homeNow.Count > slots) homeNow.RemoveAt(homeNow.Count - 1); EdFill(); }, out edSlot));
        edRow = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Center }; edUnder = new Border { Child = edRow }; edFront = new Canvas { IsHitTestVisible = false }; edIsland = new Border { Background = Brushes.Black, CornerRadius = new CornerRadius(48), Child = new Grid { Children = { edUnder, edFront } }, Height = 198, VerticalAlignment = VerticalAlignment.Center, HorizontalAlignment = HorizontalAlignment.Center, Effect = new DropShadowEffect { BlurRadius = 40, ShadowDepth = 8, Opacity = 0.45 } };
        edRow.SizeChanged += delegate { edRow.Clip = new RectangleGeometry(new Rect(0, 0, edRow.ActualWidth, 198), 48, 48); };
        var card = new Border { Height = 262, CornerRadius = new CornerRadius(44), Margin = new Thickness(0, 22, 0, 0), Background = wall != null ? (Brush)new ImageBrush(wall) { Stretch = Stretch.UniformToFill, AlignmentY = AlignmentY.Top } : Br("#26262B"), Child = new Viewbox { Child = edIsland, Stretch = Stretch.Uniform, StretchDirection = StretchDirection.DownOnly, Margin = new Thickness(26, 0, 26, 0) } }; DockPanel.SetDock(card, Dock.Top); page.Children.Add(card);
        var hint = Tx("Drag a widget's right edge to resize it, drag widgets to reorder, or drag from the gallery", 13, "#B8FFFFFF"); hint.HorizontalAlignment = HorizontalAlignment.Center; hint.Margin = new Thickness(0, 14, 0, 14); DockPanel.SetDock(hint, Dock.Top); page.Children.Add(hint);
        var tools = new DockPanel { LastChildFill = false }; DockPanel.SetDock(tools, Dock.Top); page.Children.Add(tools); string[] kinds = { "All", "Productivity", "System", "Media" }; tools.Children.Add(EdSegment(kinds, 0, i => { edKind = kinds[i]; EdFill(); }, out none));
        var mag = Tx(G(0xE721), 13, "#B8FFFFFF"); mag.FontFamily = glyphFont; mag.VerticalAlignment = VerticalAlignment.Center; mag.Margin = new Thickness(14, 0, 8, 0); var tip = Tx("Search", 14, "#99FFFFFF"); tip.VerticalAlignment = VerticalAlignment.Center; tip.IsHitTestVisible = false; var box = new TextBox { Background = Brushes.Transparent, BorderThickness = new Thickness(0), Foreground = Brushes.White, CaretBrush = Brushes.White, FontSize = 14, VerticalContentAlignment = VerticalAlignment.Center, Margin = new Thickness(-2, 0, 12, 0) }; AutomationProperties.SetName(box, Lang.T("Search")); box.TextChanged += delegate { edFind = box.Text.Trim(); tip.Visibility = box.Text.Length > 0 ? Visibility.Hidden : Visibility.Visible; EdFill(); };
        var inner = new DockPanel(); DockPanel.SetDock(mag, Dock.Left); inner.Children.Add(mag); var both = new Grid(); both.Children.Add(tip); both.Children.Add(box); inner.Children.Add(both); var find = Glass(40, "#B31C1C1E", inner); find.Width = 250; DockPanel.SetDock(find, Dock.Right); tools.Children.Add(find);
        edCount = Tx("", 14, "#FFFFFF", FontWeights.SemiBold); edCount.Margin = new Thickness(6, 14, 0, 4); DockPanel.SetDock(edCount, Dock.Top); page.Children.Add(edCount);
        edAll = new WrapPanel { HorizontalAlignment = HorizontalAlignment.Left, Margin = new Thickness(-8, 0, -8, 30) }; page.Children.Add(new ScrollViewer { Content = edAll, VerticalScrollBarVisibility = ScrollBarVisibility.Hidden, Focusable = false });
        ed.PreviewKeyDown += (o, e) => { if (e.Key == Key.Escape) { if (dragKey != null) EdDrop(false); else EdClose(); e.Handled = true; } };
        ed.MouseMove += (o, e) => { if (sizeKey != null) EdSizeTo(sizeKey, sizeFrom + (e.GetPosition(edIsland).X - dragFrom.X)); else EdMove(e); }; ed.MouseLeftButtonUp += delegate { if (sizeKey != null) { sizeKey = null; ed.ReleaseMouseCapture(); if (edDrop != null) edDrop.Release(); } else EdDrop(true); }; ed.LostMouseCapture += delegate { sizeKey = null; if (edDrop != null) edDrop.Release(); if (dragKey != null) EdDrop(false); };
        EdFill(); if (Motion) { all.Opacity = 0; ed.Loaded += delegate { all.BeginAnimation(UIElement.OpacityProperty, new DoubleAnimation(1, TimeSpan.FromMilliseconds(260))); }; }
    }
    // the drop on the edge of the widget you resize; it flows to its new place
    void EdGrip(bool move)
    {
        var g = edRow.Children.OfType<FrameworkElement>().FirstOrDefault(q => sizeKey != null && q.Tag as string == sizeKey); if (g == null) return; if (edDrop == null) edDrop = new Drop(edUnder, edFront, new Border(), 20, 22, 0);
        edDrop.Go(new Rect(LayoutInformation.GetLayoutSlot(g).X + g.Width - 6, 74, 5, 50), move);
    }
    double SizeOf(string k) { double z; return edSize.TryGetValue(k, out z) ? z : 1; }
    double WideOf(string k, double z) { ImageSource i; return edPics.TryGetValue(k + "-" + SizeName(z), out i) ? i.Width / i.Height * 198 : 260 * z; }
    // the nearest of the three widths
    void EdSizeTo(string k, double w) { double z = Sizes.OrderBy(q => Math.Abs(WideOf(k, q) - w)).First(); if (z == SizeOf(k)) return; edSize[k] = z; EdFill(); }
    // draws both lists again; what moved slides to its new place
    void EdFill()
    {
        slots = Math.Max(slots, Math.Max(1, homeNow.Count)); if (edSlot != null) edSlot(slots - 1);
        var was = edRow.Children.OfType<FrameworkElement>().Where(e => e.Tag is string && e.IsLoaded).ToDictionary(e => (string)e.Tag, e => e.TranslatePoint(new Point(0, 0), edIsland).X - edIsland.ActualWidth / 2); edRow.Children.Clear();
        foreach (string k in homeNow)
        {
            string key = k; double w = WideOf(key, SizeOf(key)); var g = new Grid { Tag = key, Background = Brushes.Transparent, Cursor = Cursors.SizeAll, Height = 198, Width = w, RenderTransform = new TranslateTransform() }; var skin = Flat(30, "#0DFFFFFF"); skin.BorderBrush = Br("#17FFFFFF"); skin.BorderThickness = new Thickness(1); skin.Margin = new Thickness(7, 9, 7, 9); g.Children.Add(skin); g.Children.Add(EdPic(key, SizeOf(key), 198)); AutomationProperties.SetName(g, Lang.T(Widgets.First(q => q[0] == key)[1]));
            var x = EdDot("\u2212", "Remove", () => { homeNow.Remove(key); EdFill(); }); x.HorizontalAlignment = HorizontalAlignment.Right; x.VerticalAlignment = VerticalAlignment.Top; x.Margin = new Thickness(0, 15, 15, 0); g.Children.Add(x);
            // the handle: a light line; while you pull it, a drop of glass lies over it
            g.Children.Add(new Border { Width = 5, Height = 50, CornerRadius = new CornerRadius(2.5), Background = Br("#A6FFFFFF"), HorizontalAlignment = HorizontalAlignment.Left, Margin = new Thickness(w - 6, 0, 0, 0), IsHitTestVisible = false });
            var grip = new Border { Width = 18, HorizontalAlignment = HorizontalAlignment.Right, Margin = new Thickness(0, 60, -9, 60), Background = Brushes.Transparent, Cursor = Cursors.SizeWE }; Panel.SetZIndex(g, 1); grip.MouseLeftButtonDown += (o, e) => { sizeKey = key; sizeFrom = WideOf(key, SizeOf(key)); dragFrom = e.GetPosition(edIsland); ed.CaptureMouse(); e.Handled = true; EdGrip(false); edDrop.Press(); }; g.Children.Add(grip);
            g.MouseLeftButtonDown += (o, e) => EdTake(key, e); if (key == dragKey) g.Opacity = 0.25; edRow.Children.Add(g);
        }
        for (int i = homeNow.Count; i < slots; i++) { var hole = Flat(30, "#12FFFFFF"); hole.Width = 226; hole.Height = 180; hole.Margin = new Thickness(7, 9, 7, 9); var t = new StackPanel { VerticalAlignment = VerticalAlignment.Center }; var plus = Tx("+", 26, "#B8FFFFFF"); plus.HorizontalAlignment = HorizontalAlignment.Center; t.Children.Add(plus); if (i == homeNow.Count) { var add = Tx("Add widget", 13, "#B8FFFFFF", FontWeights.SemiBold); add.HorizontalAlignment = HorizontalAlignment.Center; t.Children.Add(add); } hole.Child = t; edRow.Children.Add(hole); }
        ed.UpdateLayout(); EdGrip(true);
        if (Motion) foreach (var e in edRow.Children.OfType<FrameworkElement>().Where(e => e.Tag is string)) { double from; var t = (TranslateTransform)e.RenderTransform; if (was.TryGetValue((string)e.Tag, out from)) t.BeginAnimation(TranslateTransform.XProperty, new DoubleAnimation(from - (e.TranslatePoint(new Point(0, 0), edIsland).X - edIsland.ActualWidth / 2), 0, TimeSpan.FromMilliseconds(340)) { EasingFunction = new Settle() }); else e.BeginAnimation(UIElement.OpacityProperty, new DoubleAnimation(0, e.Opacity, TimeSpan.FromMilliseconds(220))); }
        edAll.Children.Clear(); if (edPresets) { EdPresets(); return; } int count = 0;
        foreach (var w in Widgets)
        {
            if (edKind != "All" && w[4] != edKind || edFind.Length > 0 && (w[1] + " " + Lang.T(w[1]) + " " + Lang.T(w[2])).IndexOf(edFind, StringComparison.CurrentCultureIgnoreCase) < 0) continue; count++;
            string key = w[0]; bool on = homeNow.Contains(key), full = !on && homeNow.Count >= Most; var name = new DockPanel { Margin = new Thickness(14, 12, 14, 10) }; var pic = IconOf(w[3], 34); pic.Margin = new Thickness(0, 0, 11, 0); name.Children.Add(pic); var mark = Tx(G(on ? 0xE73E : 0xE710), 13, on ? "#0A84FF" : "#B8FFFFFF"); mark.FontFamily = glyphFont; mark.VerticalAlignment = VerticalAlignment.Center; DockPanel.SetDock(mark, Dock.Right); name.Children.Add(mark);
            var sub = Tx(w[2], 12, "#99FFFFFF"); sub.TextWrapping = TextWrapping.NoWrap; sub.TextTrimming = TextTrimming.CharacterEllipsis; name.Children.Add(new StackPanel { VerticalAlignment = VerticalAlignment.Center, Children = { Tx(w[1], 14, "#FFFFFF", FontWeights.SemiBold), sub } });
            var show = EdPic(key, 1, 112); show.HorizontalAlignment = HorizontalAlignment.Center; var dark = new Border { Background = Brushes.Black, CornerRadius = new CornerRadius(18), Margin = new Thickness(10, 0, 10, 10), Height = 124, Child = show }; var card = Flat(24, "#8C1C1C1E"); card.Width = 296; card.Margin = new Thickness(8); card.Cursor = full ? Cursors.Arrow : Cursors.Hand; card.Opacity = full ? 0.4 : 1; card.Focusable = !full; card.Child = new StackPanel { Children = { name, dark } };
            AutomationProperties.SetName(card, Lang.T(w[1])); card.MouseEnter += delegate { if (!full) card.Background = Br("#B32C2C2E"); }; card.MouseLeave += delegate { card.Background = Br("#8C1C1C1E"); }; card.MouseLeftButtonDown += (o, e) => { if (!full) EdTake(key, e); }; card.KeyDown += (o, e) => { if (e.Key == Key.Enter || e.Key == Key.Space) { EdToggle(key); e.Handled = true; } }; edAll.Children.Add(card);
        }
        edCount.Text = Lang.T("Live widgets") + "   " + count;
    }
    // ready-made pages
    void EdPresets()
    {
        edCount.Text = Lang.T("Presets") + "   " + Presets.Length;
        foreach (var p in Presets)
        {
            var keys = (string[])p[1]; var row = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(16, 16, 16, 8), Height = 44 }; foreach (string k in keys) { var i = IconOf(Widgets.First(w => w[0] == k)[3], 44); i.Margin = new Thickness(0, 0, 10, 0); row.Children.Add(i); } if (keys.Length == 0) { var t = Tx(G(0xE738), 20, "#B8FFFFFF"); t.FontFamily = glyphFont; t.VerticalAlignment = VerticalAlignment.Center; row.Children.Add(t); }
            var n = Tx((string)p[0], 15, "#FFFFFF", FontWeights.SemiBold); n.Margin = new Thickness(16, 0, 16, 16); string plain = homeNow.SequenceEqual(keys) ? "#3DFFFFFF" : "#8C1C1C1E"; var card = Flat(24, plain); card.MouseEnter += delegate { card.Background = Br("#B32C2C2E"); }; card.MouseLeave += delegate { card.Background = Br(plain); }; card.Width = 296; card.Margin = new Thickness(8); card.Cursor = Cursors.Hand; card.Focusable = true; card.Child = new StackPanel { Children = { row, n } }; AutomationProperties.SetName(card, Lang.T((string)p[0]));
            Action use = () => { homeNow = keys.ToList(); slots = Math.Max(1, keys.Length); EdFill(); }; card.MouseLeftButtonDown += (o, e) => { use(); e.Handled = true; }; card.KeyDown += (o, e) => { if (e.Key == Key.Enter || e.Key == Key.Space) { use(); e.Handled = true; } }; edAll.Children.Add(card);
        }
    }
    FrameworkElement EdPic(string key, double z, double h)
    {
        ImageSource i; if (edPics.TryGetValue(key + "-" + SizeName(z), out i)) { var p = new Image { Source = i, Height = h, Stretch = Stretch.Uniform }; RenderOptions.SetBitmapScalingMode(p, BitmapScalingMode.HighQuality); if (h > 150) p.OpacityMask = null; return h > 150 ? (FrameworkElement)new Border { CornerRadius = new CornerRadius(24), Child = p, Clip = new RectangleGeometry(new Rect(14, 14, Math.Max(1, i.Width / i.Height * h - 28), h - 28), 20, 20) } : p; }
        var t = Tx(Widgets.First(w => w[0] == key)[1], 15, "#98989D"); t.VerticalAlignment = VerticalAlignment.Center; t.HorizontalAlignment = HorizontalAlignment.Center; return t;
    }
    void EdToggle(string key) { if (!homeNow.Remove(key) && homeNow.Count < Most) homeNow.Add(key); EdFill(); }
    void EdTake(string key, MouseButtonEventArgs e) { dragKey = key; dragFrom = e.GetPosition(ed); ed.CaptureMouse(); e.Handled = true; }
    // a click changes nothing until the hand moved 6 px
    void EdMove(MouseEventArgs e)
    {
        if (dragKey == null) return; var p = e.GetPosition(ed); if (dragGhost == null) { if ((p - dragFrom).Length < 6) return; ImageSource i; edPics.TryGetValue(dragKey + "-" + SizeName(SizeOf(dragKey)), out i); dragGhost = new Image { Source = i, Height = 150, Opacity = 0.92, Effect = new DropShadowEffect { BlurRadius = 30, ShadowDepth = 6, Opacity = 0.5 } }; edTop.Children.Add(dragGhost); }
        Canvas.SetLeft(dragGhost, p.X - dragGhost.ActualWidth / 2); Canvas.SetTop(dragGhost, p.Y - 75); EdPlace(p);
    }
    // where the widget would stand under the mouse; outside the island it goes
    void EdPlace(Point p)
    {
        var q = ed.TranslatePoint(p, edIsland); bool over = q.X > -40 && q.Y > -40 && q.X < edIsland.ActualWidth + 40 && q.Y < edIsland.ActualHeight + 40; int now = homeNow.IndexOf(dragKey);
        if (!over) { if (now >= 0) { homeNow.RemoveAt(now); EdFill(); } return; } if (now < 0 && homeNow.Count >= Most) return;
        int at = 0; foreach (var e in edRow.Children.OfType<FrameworkElement>().Where(e => e.Tag is string && (string)e.Tag != dragKey)) { double x = LayoutInformation.GetLayoutSlot(e).X + edRow.TranslatePoint(new Point(0, 0), edIsland).X; if (q.X > x + e.ActualWidth / 2) at++; }
        if (at == now) return; if (now >= 0) homeNow.RemoveAt(now); homeNow.Insert(Math.Min(at, homeNow.Count), dragKey); EdFill();
    }
    void EdDrop(bool ok)
    {
        string key = dragKey; bool moved = dragGhost != null; dragKey = null; if (key == null) return; if (moved) { edTop.Children.Remove(dragGhost); dragGhost = null; } ed.ReleaseMouseCapture();
        // a click: in the gallery it adds or removes, on the island it does nothing
        if (ok && !moved && edAll.IsMouseOver) EdToggle(key); else EdFill();
    }
    void EdSave() { style["home"] = homeNow.Select(k => SizeOf(k) == 1 ? k : k + ":" + SizeOf(k).ToString(CultureInfo.InvariantCulture)).ToArray(); File.WriteAllText(Sys.P("style.json"), json.Serialize(style), new System.Text.UTF8Encoding(true)); EdClose(); }
    void EdClose()
    {
        try { if (Directory.Exists(Sys.P("widgets"))) Directory.Delete(Sys.P("widgets"), true); } catch (Exception e) { Sys.Log("pictures of the widgets", e); }   // they show your notes and events
        ed.Close();
    }
}
