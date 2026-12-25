// What's new after an update, the choice between that and the welcome tour for the maker of the app, and the island that opens into real pages on both.
using System;
using System.IO;
using System.Linq;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Effects;

partial class SettingsUi
{
    // another word here shows the page once to everybody who updates
    const string NewsOf = "2.1";
    static readonly string[][] NewsText = {
        new[] { "tools", "Ten tools in the island", "Translate, notes, text from the screen and more." }, new[] { "home", "Your own Home", "Up to four widgets, in any size and order." },
        new[] { "message", "Answer from the island", "Rest the pointer on a message and write back." }, new[] { "share", "Drop to share", "Let a file go on Shelf or on Quick Share." },
        new[] { "player", "Playing Next for BitChord", "What comes next on the lock screen, with sharp covers." }, new[] { "stats", "Easier to read", "Larger text, calm buttons and new icons." } };
    Grid news; System.Windows.Threading.DispatcherTimer newsTurn;

    // which page comes when the window opens
    void Welcome()
    {
        bool old = style.ContainsKey("tour") || File.Exists(Sys.P("updated.txt"));
        if (!old) ShowTour(); else if (S("news") != NewsOf) ShowNews();
    }
    // a page over the whole window, on the background of the tour
    Grid Over(double wave)
    {
        bool light = LightTheme(); var g = new Grid { Background = Br(light ? "#FFFFFF" : "#1C1C1E"), ClipToBounds = true }; System.Windows.Documents.TextElement.SetForeground(g, Br(light ? "#1D1D1F" : "#F5F5F7"));
        g.Children.Add(new Image { Source = Picture("wave-" + (light ? "light" : "dark") + ".png"), Height = wave, VerticalAlignment = VerticalAlignment.Top, Stretch = Stretch.Fill, OpacityMask = new LinearGradientBrush(new GradientStopCollection { new GradientStop(System.Windows.Media.Colors.Black, 0.75), new GradientStop(System.Windows.Media.Colors.Transparent, 1) }, 90) });
        var drag = new Border { Height = 46, VerticalAlignment = VerticalAlignment.Top, Background = Brushes.Transparent }; drag.MouseLeftButtonDown += (o, e) => { if (e.LeftButton == System.Windows.Input.MouseButtonState.Pressed) win.DragMove(); }; g.Children.Add(drag);
        var host = (Grid)((Border)win.Content).Child; Grid.SetColumnSpan(g, 9); Panel.SetZIndex(g, 98); host.Children.Add(g); System.Windows.Input.KeyboardNavigation.SetTabNavigation(g, System.Windows.Input.KeyboardNavigationMode.Cycle);
        // on this page the red and yellow buttons still work
        foreach (var b in new[] { new[] { "#FF5F57", "14" }, new[] { "#FEBC2E", "34" } }) { bool close = b[1] == "14"; var l = new Button { Style = (Style)Res("Light"), Background = Br(b[0]), Content = close ? "\uE8BB" : "\uE921", HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(double.Parse(b[1]), 10, 0, 0) }; AutomationProperties.SetName(l, Lang.T(close ? "Close" : "Minimise")); l.Click += delegate { if (close) win.Close(); else win.WindowState = WindowState.Minimized; }; g.Children.Add(l); }
        return g;
    }
    static void Away(Grid g, Action then)
    {
        g.IsHitTestVisible = false; Action end = () => { var p = g.Parent as Panel; if (p != null) p.Children.Remove(g); if (then != null) then(); }; if (!Motion) { end(); return; }
        g.RenderTransformOrigin = new Point(0.5, 0.5); var s = new ScaleTransform(1, 1); g.RenderTransform = s; Ease(s, ScaleTransform.ScaleXProperty, 1.05, 340, null); Ease(s, ScaleTransform.ScaleYProperty, 1.05, 340, null); var f = new DoubleAnimation(0, TimeSpan.FromMilliseconds(320)); f.Completed += delegate { end(); }; g.BeginAnimation(UIElement.OpacityProperty, f);
    }
    static Button Big(string text, Action go) { var b = new Button { Content = Lang.T(text), Width = 230, Height = 44, IsDefault = true, FontSize = 15, FontWeight = FontWeights.SemiBold, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Bottom, Margin = new Thickness(0, 0, 0, 32) }; b.Click += delegate { go(); }; return b; }

    // ---- an island that opens into a page of the real one ----
    class Stage2 { public Grid Host; public Border Isl; public Image Pic; public double Top; }
    static Stage2 IslandOn(Grid host, double top)
    {
        var pic = new Image { Stretch = Stretch.Fill, Opacity = 0 }; RenderOptions.SetBitmapScalingMode(pic, BitmapScalingMode.HighQuality); var cut = new Grid { Children = { pic } }; var isl = new Border { Width = 150, Height = 40, CornerRadius = new CornerRadius(20), Background = Brushes.Black, Child = cut, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, top, 0, 0), Effect = new DropShadowEffect { BlurRadius = 34, ShadowDepth = 10, Opacity = 0.32, Direction = 270 } };
        // everything inside keeps the round shape while it grows
        isl.SizeChanged += delegate { double r = Math.Min(isl.ActualHeight / 2, 46); isl.CornerRadius = new CornerRadius(r); cut.Clip = new RectangleGeometry(new Rect(0, 0, isl.ActualWidth, isl.ActualHeight), r, r); }; host.Children.Add(isl); return new Stage2 { Host = host, Isl = isl, Pic = pic, Top = top };
    }
    static void Opens(Stage2 s, string picture, double wide, int wait)
    {
        var p = Picture(picture + (Lang.Zh ? "-zh" : "-en") + ".png"); double w = wide, h = wide * p.PixelHeight / p.PixelWidth; var pop = new BackEase { Amplitude = 0.28, EasingMode = EasingMode.EaseOut };
        if (!Motion) { s.Pic.Source = p; s.Pic.Opacity = 1; s.Isl.Width = w; s.Isl.Height = h; return; }
        // small first, then the new page: as the island itself changes its pages
        s.Isl.Width = s.Isl.ActualWidth > 0 ? s.Isl.ActualWidth : 150; s.Isl.Height = s.Isl.ActualHeight > 0 ? s.Isl.ActualHeight : 40; Blur(s.Pic, 16, 0, 140);
        After(wait + 1, () => { s.Isl.BeginAnimation(FrameworkElement.WidthProperty, null); s.Isl.BeginAnimation(FrameworkElement.HeightProperty, null); Move(s.Isl, FrameworkElement.WidthProperty, 0, 220, 150, null, 230, 520, w, pop); Move(s.Isl, FrameworkElement.HeightProperty, 0, 220, 40, null, 230, 520, h, pop); After(330, () => { s.Pic.Source = p; Blur(s.Pic, 0, 1, 380); }); });
    }

    void ShowNews()
    {
        if (news != null) return; news = Over(330); var g = news; var s = IslandOn(g, 22); string[] pages = { "tools", "home", "reply" }; double[] wide = { 470, 700, 470 }; int at = 0;
        var title = new TextBlock { Text = Lang.T("What's new in PlayIsland"), FontSize = 30, FontWeight = FontWeights.SemiBold, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, 292, 0, 0) }; g.Children.Add(title);
        var rows = new System.Windows.Controls.Primitives.UniformGrid { Columns = 2, Width = 744, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, 350, 0, 0) }; g.Children.Add(rows); int n = 0;
        foreach (var t in NewsText)
        {
            var row = new DockPanel { Margin = new Thickness(12, 9, 12, 9) }; var i = IconOf(t[0], 42); i.Margin = new Thickness(0, 0, 14, 0); i.VerticalAlignment = VerticalAlignment.Top; row.Children.Add(i); var sub = new TextBlock { Text = Lang.T(t[2]), FontSize = 13, Opacity = 0.68, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(0, 1, 0, 0) }; row.Children.Add(new StackPanel { Children = { new TextBlock { Text = Lang.T(t[1]), FontSize = 15, FontWeight = FontWeights.SemiBold }, sub } }); rows.Children.Add(row);
            if (Motion) { row.Opacity = 0; var up = new TranslateTransform(0, 18); row.RenderTransform = up; int wait = 520 + 90 * n++; Move(row, UIElement.OpacityProperty, wait, 360, 1, null); Move(up, TranslateTransform.YProperty, wait, 520, 0, new CubicEase { EasingMode = EasingMode.EaseOut }); }
        }
        Action done = () => { if (newsTurn != null) newsTurn.Stop(); newsTurn = null; style["news"] = NewsOf; style["tour"] = true; Save(); news = null; Away(g, null); }; var go = Big("Continue", done); go.Style = (Style)Res("Accent"); go.Background = Br("#0071E3"); go.Foreground = Brushes.White; g.Children.Add(go); go.Loaded += delegate { go.Focus(); };
        g.Loaded += delegate { Opens(s, pages[0], wide[0], 260); }; newsTurn = new System.Windows.Threading.DispatcherTimer { Interval = TimeSpan.FromSeconds(4.2) }; newsTurn.Tick += delegate { at++; if (at >= pages.Length) { newsTurn.Stop(); at = 0; Opens(s, pages[0], wide[0], 0); return; } Opens(s, pages[at], wide[at], 0); }; if (Motion) newsTurn.Start();
    }
    // only on the PC where the app is made (owner.txt, written by rust/install.ps1): Welcome tour in Settings, General, asks which one to show
    void ShowChoice()
    {
        var g = Over(345); var t = new TextBlock { Text = Lang.T("Which one do you want to see?"), FontSize = 30, FontWeight = FontWeights.SemiBold, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, 118, 0, 0) }; g.Children.Add(t);
        var row = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, 196, 0, 0) }; g.Children.Add(row);
        foreach (var c in new[] { new[] { "message", "New user", "Hello, the languages and every page of the tour" }, new[] { "tools", "After an update", "Only what is new" } })
        {
            bool tourToo = c[1] == "New user"; var pic = IconOf(c[0], 74); pic.Margin = new Thickness(0, 26, 0, 16); var sub = new TextBlock { Text = Lang.T(c[2]), FontSize = 13, Opacity = 0.68, TextWrapping = TextWrapping.Wrap, TextAlignment = TextAlignment.Center, Margin = new Thickness(24, 5, 24, 26) }; var head = new TextBlock { Text = Lang.T(c[1]), FontSize = 18, FontWeight = FontWeights.SemiBold, HorizontalAlignment = HorizontalAlignment.Center };
            var b = new Button { Style = (Style)Res("Line"), Width = 260, Content = new StackPanel { Children = { pic, head, sub } } }; AutomationProperties.SetName(b, Lang.T(c[1])); var card = new Border { CornerRadius = new CornerRadius(26), Background = Br(LightTheme() ? "#F2FFFFFF" : "#2C2C2E"), BorderBrush = Br(LightTheme() ? "#14000000" : "#22FFFFFF"), BorderThickness = new Thickness(1), Margin = new Thickness(12), Child = b, Effect = new DropShadowEffect { BlurRadius = 26, ShadowDepth = 6, Opacity = 0.16 } }; b.Click += delegate { Away(g, null); if (tourToo) ShowTour(); else ShowNews(); }; row.Children.Add(card);
        }
        var skip = Btn("Not now", () => Away(g, null)); skip.HorizontalAlignment = HorizontalAlignment.Center; skip.VerticalAlignment = VerticalAlignment.Bottom; skip.Margin = new Thickness(0, 0, 0, 40); g.Children.Add(skip);
    }
}
