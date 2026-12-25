// The very first page of the tour: choose a language, and the island writes hello in it. Continue: the island opens, writes it large, becomes the island of the app icon, and page one opens around it.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Effects;
using System.Windows.Shapes;

partial class SettingsUi
{
    // the same strokes as HELLO and NIHAO in rust/src/notes.rs
    static readonly string[] HelloPen = {
        "M0,86 C22,76 45,40 45,15 45,2 33,0 29,14 24,34 19,72 15,100 19,78 31,60 42,60 53,60 50,74 48,85 46,96 51,101 60,99 75,95 92,84 92,71 92,62 84,59 77,62 66,67 63,99 84,100 106,100 131,42 131,15 131,2 120,0 115,14 108,36 101,100 121,100 141,100 166,42 166,15 166,2 155,0 150,14 143,36 136,100 155,100 174,100 182,60 204,60 186,57 174,69 174,82 174,93 182,100 193,100 206,100 216,90 216,78 216,67 212,61 204,60 204,66 210,71 218,71 224,71 229,69 233,66" };
    // traced from Apple's own: joined strokes
    static readonly string[] NihaoPen = {
        "M28.6,8.1 C22.9,25.3 14.7,40.9 4,53.2",
        "M21.2,30.2 C21.2,49.9 20.4,74.5 20,92.6",
        "M59.8,4.8 C55.7,19.6 48.3,31.9 38.9,40.9 C49.1,27.8 61.4,19.6 75.3,18.4 C92.6,17.9 95,29.4 80.3,44.2",
        "M62.2,40.9 C64.7,54 66.3,70.4 64.7,82.7 C63,96.7 53.2,99.1 45,94.2 C33.5,86.8 31.9,71.2 42.5,62.2 C53.2,54 72.1,52.4 86,57.3 C99.1,62.2 96.7,79.4 85.2,90.1",
        "M146.7,6.5 C137.7,23.7 127.8,40.1 131.1,56.5 C134.4,72.9 147.5,84.4 158.2,91.7",
        "M155.7,30.2 C155.7,54 148.3,81.1 128.6,88.5 C115.5,92.6 107.3,80.3 108.1,65.5 C109.8,45.8 135.2,29.4 164.7,27.8",
        "M171.3,21.2 C174.6,9.7 186.9,3.2 195.1,7.3 C204.1,14.7 190.1,31.1 177,38.4 C191,39.3 195.1,58.1 194.2,72.9 C193.4,89.3 184.4,98.3 174.6,94.2 C163.1,88.5 159.8,73.7 167.2,62.2 C176.2,49.9 196.7,50.7 216.4,55.7" };
    Grid hi; Action hiEnd, hiLang;   // the language page while it is there; what brings page one at once; what writes the page in a new language

    void Hello()
    {
        if (hi != null) return; hi = new Grid(); tour.Children.Insert(tour.Children.IndexOf(U<FrameworkElement>("Drag")), hi); Rest(false);
        // the background of page one, so that only the island moves in between
        var back = new Image { Height = 345, VerticalAlignment = VerticalAlignment.Top, Stretch = Stretch.Fill, OpacityMask = new LinearGradientBrush(new GradientStopCollection { new GradientStop(System.Windows.Media.Colors.Black, 0.8), new GradientStop(System.Windows.Media.Colors.Transparent, 1) }, 90) }; back.SetBinding(Image.SourceProperty, new System.Windows.Data.Binding("Source") { Source = U<Image>("Wave") });
        var isl = new Rectangle { Width = 270, Height = 124, RadiusX = 46, RadiusY = 46, Fill = Brushes.Black }; var up = new TranslateTransform(0, -130); isl.RenderTransform = up;
        var mini = new Grid { IsHitTestVisible = false };
        var ask = new StackPanel { VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, 290, 0, 0) };
        var big = new TextBlock { FontSize = 34, FontWeight = FontWeights.SemiBold, FontFamily = U<TextBlock>("Title").FontFamily, HorizontalAlignment = HorizontalAlignment.Center }; var also = new TextBlock { FontSize = 17, Opacity = 0.75, HorizontalAlignment = HorizontalAlignment.Center, Margin = new Thickness(0, 6, 0, 26) };
        var pick = LangPick(); pick.HorizontalAlignment = HorizontalAlignment.Center; pick.LayoutTransform = new ScaleTransform(1.3, 1.3);
        ask.Children.Add(big); ask.Children.Add(also); ask.Children.Add(pick);
        var go = new Button { Style = (Style)tour.Resources["Round"], Width = 230, IsDefault = true, Background = Br("#0071E3"), Foreground = Brushes.White, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, 554, 0, 0) };
        hiLang = () => {
            // the other language stays below it, so nobody is lost after a wrong click
            string en = "Choose your language", zh = "选择你的语言"; big.Text = Lang.Zh ? zh : en; also.Text = Lang.Zh ? en : zh; go.Content = Lang.T("Continue");
            foreach (UIElement old in mini.Children.Cast<UIElement>().ToList()) { var gone = old; Fade(gone, 0, 0, 120); if (mini.Children.Count > 1) mini.Children.Remove(mini.Children[0]); }
            mini.Children.Add(Word(0.8, -130, Motion ? 120 : -1, Brushes.White)); };
        hiLang();
        go.Loaded += delegate { go.Focus(); };
        go.Click += delegate { if (hiEnd != null) return; style["lang"] = Lang.Zh ? "zh" : "en"; Save(); hiLang = null; Fade(mini, 0, 0, 120); Greet(back, isl, up, new FrameworkElement[] { ask, go }); };
        foreach (UIElement e in new UIElement[] { back, ask, go, isl, mini }) hi.Children.Add(e);
        hi.Background = Brushes.Transparent; hi.MouseLeftButtonDown += delegate { if (hiEnd != null) hiEnd(); };
    }
    // page one, all but the window buttons and the light or dark switch
    void Rest(bool show)
    {
        foreach (UIElement e in tour.Children)
        {
            var f = e as FrameworkElement; if (f == null || f == hi || f.Name == "Drag" || f.Name == "TourClose" || f.Name == "TourMin" || f.Name == "LookAt") continue;
            f.BeginAnimation(UIElement.OpacityProperty, null); f.Opacity = show ? 1 : 0; f.IsEnabled = f.IsHitTestVisible = show;   // something invisible still catches clicks
        }
    }
    void Greet(Image back, Rectangle isl, TranslateTransform up, FrameworkElement[] ask)
    {
        var logo = U<Image>("Logo0"); bool done = false;
        hiEnd = () => { if (done || tour == null) return; done = true; hiEnd = null; Rest(true); logo.RenderTransform = null; tour.Children.Remove(hi); hi = null; U<Button>("Next").Focus(); };
        if (!Motion) { hiEnd(); return; }
        foreach (var e in ask) { e.IsHitTestVisible = false; Blur(e, 20, 0, 220); }
        var word = Word(1.15, -40, 230, Brushes.White); Fade(word, 0, 1430, 100); hi.Children.Add(word);
        // the island opens, holds while it is written on, then takes the place of the island in the icon (its size there: 0.662 and 0.26 of the icon)
        double to = logo.TranslatePoint(new Point(logo.ActualWidth / 2, logo.ActualHeight / 2), tour).Y - tour.ActualHeight / 2, w = logo.ActualWidth * 0.662, h = logo.ActualHeight * 0.26;
        var open = new BackEase { Amplitude = 0.32, EasingMode = EasingMode.EaseOut }; var land = new BackEase { Amplitude = 0.22, EasingMode = EasingMode.EaseOut };
        Move(isl, FrameworkElement.WidthProperty, 60, 480, 372, open, 1540, 460, w, land); Move(isl, FrameworkElement.HeightProperty, 60, 480, 206, open, 1540, 460, h, land);
        Move(isl, Rectangle.RadiusXProperty, 60, 300, 72, null, 1540, 380, h / 2, null); Move(isl, Rectangle.RadiusYProperty, 60, 300, 72, null, 1540, 380, h / 2, null);
        Move(up, TranslateTransform.YProperty, 60, 480, -40, open, 1540, 460, to, land);
        Fade(back, 0, 1580, 420);
        // page one: the icon grows behind the island, the rest comes into focus
        var big = new ScaleTransform(0.55, 0.55); logo.RenderTransformOrigin = new Point(0.5, 0.5); logo.RenderTransform = big;
        Move(big, ScaleTransform.ScaleXProperty, 1560, 520, 1, open); Move(big, ScaleTransform.ScaleYProperty, 1560, 520, 1, open);
        int at = 1580;
        foreach (UIElement e in tour.Children)
        {
            var f = e as FrameworkElement; if (f == null || f.IsEnabled) continue;
            f.IsEnabled = f.IsHitTestVisible = true; Fade(f, 1, at, 300); if (f.Name != "Hero") at += 25;
        }
        var last = Fade(isl, 0, 2080, 160); last.Completed += delegate { if (hiEnd != null) hiEnd(); }; isl.BeginAnimation(UIElement.OpacityProperty, last);
    }
    // hello or 你好 by one pen, stroke after stroke. `at`: when it starts, in ms; below 0: it is there at once.
    static FrameworkElement Word(double k, double y, int at, Brush ink)
    {
        double thick = Lang.Zh ? 8.2 : 9, w = Lang.Zh ? 221 : 233; var c = new Canvas { Width = w, Height = 102, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center, IsHitTestVisible = false, RenderTransformOrigin = new Point(0.5, 0.5), RenderTransform = new TransformGroup { Children = { new ScaleTransform(k, k), new TranslateTransform(0, y) } } };
        var pens = (Lang.Zh ? NihaoPen : HelloPen).Select(p => Geometry.Parse(p)).ToList(); var len = pens.Select(p => Length(p.GetFlattenedPathGeometry().Figures[0])).ToList(); const double lift = 14;
        double all = len.Sum() + lift * (len.Count - 1), done = 0, ms = 1150;
        for (int i = 0; i < pens.Count; i++)
        {
            var p = new Path { Data = pens[i], Stroke = ink, StrokeThickness = thick, StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round, StrokeLineJoin = PenLineJoin.Round, StrokeDashCap = PenLineCap.Round }; c.Children.Add(p);
            if (at >= 0)
            {
                double n = len[i] / thick + 1; p.StrokeDashArray = new DoubleCollection { n, n + 1 }; p.StrokeDashOffset = n; p.Opacity = 0; int from = at + (int)(ms * done / all);
                Move(p, UIElement.OpacityProperty, from, 20, 1, null); Move(p, Shape.StrokeDashOffsetProperty, from, (int)(ms * len[i] / all), 0, pens.Count > 1 ? new QuadraticEase { EasingMode = EasingMode.EaseInOut } : (IEasingFunction)new SineEase { EasingMode = EasingMode.EaseInOut });
            }
            done += len[i] + lift;
        }
        AutomationProperties.SetName(c, Lang.Zh ? "你好" : "hello"); return c;
    }
    static double Length(PathFigure f)
    {
        double n = 0; var at = f.StartPoint; Action<Point> to = q => { n += (q - at).Length; at = q; };
        foreach (var s in f.Segments) { var l = s as LineSegment; if (l != null) to(l.Point); var m = s as PolyLineSegment; if (m != null) foreach (var q in m.Points) to(q); }
        if (f.IsClosed) to(f.StartPoint); return n;
    }
    static DoubleAnimation Fade(UIElement e, double to, int at, int ms)
    {
        var a = new DoubleAnimation(to, TimeSpan.FromMilliseconds(ms)) { BeginTime = TimeSpan.FromMilliseconds(at) }; e.BeginAnimation(UIElement.OpacityProperty, a); return a;
    }
    // one value over time: from what it is, to `v1` in ms1 from t1; then, if asked, to `v2` in ms2 from t2
    static void Move(IAnimatable o, DependencyProperty p, int t1, int ms1, double v1, IEasingFunction e1, int t2 = 0, int ms2 = 0, double v2 = 0, IEasingFunction e2 = null)
    {
        var soft = new CubicEase { EasingMode = EasingMode.EaseInOut }; double v0 = (double)((DependencyObject)o).GetValue(p); var a = new DoubleAnimationUsingKeyFrames();
        a.KeyFrames.Add(new DiscreteDoubleKeyFrame(v0, KeyTime.FromTimeSpan(TimeSpan.Zero))); a.KeyFrames.Add(new LinearDoubleKeyFrame(v0, KeyTime.FromTimeSpan(TimeSpan.FromMilliseconds(t1)))); a.KeyFrames.Add(new EasingDoubleKeyFrame(v1, KeyTime.FromTimeSpan(TimeSpan.FromMilliseconds(t1 + ms1)), e1 ?? soft));
        if (ms2 > 0) { a.KeyFrames.Add(new LinearDoubleKeyFrame(v1, KeyTime.FromTimeSpan(TimeSpan.FromMilliseconds(t2)))); a.KeyFrames.Add(new EasingDoubleKeyFrame(v2, KeyTime.FromTimeSpan(TimeSpan.FromMilliseconds(t2 + ms2)), e2 ?? soft)); }
        o.BeginAnimation(p, a);
    }
}
