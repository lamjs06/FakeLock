// Liquid glass of the Settings window: springs, and a drop of glass that swells under the mouse, bends what lies under it
// (lens.hlsl), stretches while it moves and settles. Used by the switches, the sliders, the sidebar and the choice pills.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Reflection;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Effects;
using System.Windows.Media.Media3D;

class Spring
{
    public double X, V, To, Response = 0.36, Damping = 0.68;
    public Spring(double x) { X = To = x; }
    public void Go(double to, double response, double damping) { To = to; Response = response; Damping = damping; }
    // true while it moves
    public bool Step(double dt)
    {
        double w = 2 * Math.PI / Response; dt /= 4;
        for (int i = 0; i < 4; i++) { V += (w * w * (To - X) - 2 * Damping * w * V) * dt; X += V * dt; }
        if (Math.Abs(X - To) < 0.002 && Math.Abs(V) < 0.02) { X = To; V = 0; return false; }
        return true;
    }
}
// calls every running animation once per frame, and nothing at all when all of them rest
static class Frames
{
    static readonly List<Func<double, bool>> run = new List<Func<double, bool>>();
    static readonly Stopwatch clock = new Stopwatch();
    public static void Add(Func<double, bool> f)
    {
        if (run.Contains(f)) return;
        run.Add(f); if (run.Count == 1) { clock.Restart(); CompositionTarget.Rendering += Tick; }
    }
    static void Tick(object o, EventArgs e)
    {
        double dt = Math.Min(clock.Elapsed.TotalSeconds, 0.05); clock.Restart(); if (dt <= 0) return;
        foreach (var f in run.ToArray()) if (!f(dt)) run.Remove(f);
        if (run.Count == 0) CompositionTarget.Rendering -= Tick;
    }
}
class Bend : ShaderEffect
{
    static readonly PixelShader shader = Load();
    static PixelShader Load() { var p = new PixelShader(); using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream("lens.ps")) p.SetStreamSource(s); return p; }
    public static readonly DependencyProperty InputProperty = RegisterPixelShaderSamplerProperty("Input", typeof(Bend), 0);
    public static readonly DependencyProperty KProperty = DependencyProperty.Register("K", typeof(Point4D), typeof(Bend), new UIPropertyMetadata(new Point4D(1, 1, 1, 0), PixelShaderConstantCallback(0)));
    public Point4D K { set { SetValue(KProperty, value); } }
    public Bend() { PixelShader = shader; UpdateShaderValue(InputProperty); UpdateShaderValue(KProperty); }
}
class Drop
{
    readonly Border under, solid, rim; readonly Grid glass; readonly VisualBrush see; readonly Bend bend = new Bend(); readonly System.Windows.Shapes.Rectangle view;
    readonly Spring x = new Spring(0), y = new Spring(0), w = new Spring(0), h = new Spring(0), lift = new Spring(0);
    readonly double growX, growY, round; double age = 9; bool held, placed;
    public Action Moved;   // after every step, for what follows the drop
    // under: the picture the glass looks at (its child), front: where the glass is drawn, solid: the drop at rest,
    // grow: how much larger the glass is, round: corner radius at rest (0 = a capsule)
    public Drop(Border under, Canvas front, Border solid, double growX, double growY, double round)
    {
        this.under = under; this.solid = solid; this.growX = growX; this.growY = growY; this.round = round;
        see = new VisualBrush(under.Child) { ViewboxUnits = BrushMappingMode.Absolute, Stretch = Stretch.Fill };
        view = new System.Windows.Shapes.Rectangle { Fill = see, Effect = bend };
        rim = new Border { BorderThickness = new Thickness(1), Background = new SolidColorBrush(Color.FromArgb(10, 255, 255, 255)) };
        rim.BorderBrush = new LinearGradientBrush(new GradientStopCollection { new GradientStop(Color.FromArgb(90, 255, 255, 255), 0), new GradientStop(Color.FromArgb(30, 255, 255, 255), 0.4), new GradientStop(Color.FromArgb(40, 140, 140, 150), 0.7), new GradientStop(Color.FromArgb(70, 255, 255, 255), 1) }, 90);
        rim.Effect = new DropShadowEffect { BlurRadius = 8, ShadowDepth = 1, Opacity = 0.25 };
        glass = new Grid { IsHitTestVisible = false, Visibility = Visibility.Collapsed }; glass.Children.Add(view); front.Children.Add(glass); front.Children.Add(rim); rim.IsHitTestVisible = false; rim.Visibility = Visibility.Collapsed;
        solid.HorizontalAlignment = HorizontalAlignment.Left; solid.VerticalAlignment = VerticalAlignment.Top; solid.IsHitTestVisible = false;
    }
    public double X { get { return x.X; } }
    public void Press() { held = true; age = 0; lift.Go(1, 0.24, 0.62); Run(); }
    public void Release() { if (!held) return; held = false; Run(); }
    public void Go(Rect q, bool move)
    {
        if (!placed || !move || !SystemParameters.ClientAreaAnimation)
        { placed = true; Set(x, q.X); Set(y, q.Y); Set(w, q.Width); Set(h, q.Height); Set(lift, 0); held = false; Show(); return; }
        if (x.To == q.X && y.To == q.Y && w.To == q.Width && h.To == q.Height) return;
        double r = held ? 0.16 : 0.36, d = held ? 0.86 : 0.68;
        x.Go(q.X, r, d); y.Go(q.Y, r, d); w.Go(q.Width, r, d); h.Go(q.Height, r, d);
        if (!held) { age = 0; lift.Go(1, 0.24, 0.62); } Run();
    }
    static void Set(Spring s, double v) { s.X = s.To = v; s.V = 0; }
    void Run() { if (SystemParameters.ClientAreaAnimation) Frames.Add(Step); }
    bool Step(double dt)
    {
        age += dt; if (!held && lift.To > 0 && age > 0.26 && Math.Abs(x.X - x.To) + Math.Abs(y.X - y.To) < 2) lift.Go(0, 0.34, 0.8);
        bool on = x.Step(dt) | y.Step(dt) | w.Step(dt) | h.Step(dt) | lift.Step(dt); Show(); return on || held || lift.To > 0;
    }
    void Show()
    {
        double l = lift.X, c = Math.Max(0, Math.Min(1, l)), vx = Math.Min(Math.Abs(x.V) / 1400, 1), vy = Math.Min(Math.Abs(y.V) / 1400, 1);
        double ww = Math.Max(2, w.X * (1 + 0.3 * vx - 0.14 * vy) + growX * l), hh = Math.Max(2, h.X * (1 + 0.3 * vy - 0.14 * vx) + growY * l);
        var q = new Rect(x.X + (w.X - ww) / 2, y.X + (h.X - hh) / 2, ww, hh); double r = Math.Min(ww, hh) / 2; if (round > 0) r = Math.Min(r, round + (hh / 2 - round) * c);
        solid.Margin = new Thickness(q.X, q.Y, -999, -999); solid.Width = ww; solid.Height = hh; solid.CornerRadius = new CornerRadius(r); solid.Opacity = 1 - c;
        bool show = c > 0.02; glass.Visibility = rim.Visibility = show ? Visibility.Visible : Visibility.Collapsed;
        if (show)
        {
            if (Liquid.On != (view.Effect == bend)) view.Effect = Liquid.On ? (Effect)bend : new BlurEffect { Radius = 5 };
            see.Viewbox = q; view.Width = ww; view.Height = hh; bend.K = new Point4D(ww, hh, r, c);
            glass.Clip = new RectangleGeometry(new Rect(0, 0, ww, hh), r, r); Canvas.SetLeft(glass, q.X); Canvas.SetTop(glass, q.Y);
            rim.Width = ww; rim.Height = hh; rim.CornerRadius = new CornerRadius(r); rim.Opacity = c; Canvas.SetLeft(rim, q.X); Canvas.SetTop(rim, q.Y);
            // the original must not show through the bent picture of it
            under.Clip = new CombinedGeometry(GeometryCombineMode.Exclude, new RectangleGeometry(new Rect(-999, -999, 9999, 9999)), new RectangleGeometry(q, r, r));
        }
        else under.Clip = null;
        if (Moved != null) Moved();
    }
}
// drags the drop of a Choice along its buttons; the nearest one is chosen when the mouse lets go
class Hand
{
    readonly Panel panel; readonly Drop drop; readonly Action back; Point from; bool moved;
    public Hand(Panel panel, Drop drop, Action back) { this.panel = panel; this.drop = drop; this.back = back; }
    static Rect Box(RadioButton r, Panel p) { return new Rect(r.TranslatePoint(new Point(0, 0), p), new Size(r.ActualWidth, r.ActualHeight)); }
    public RadioButton Near(Point m)
    {
        RadioButton best = null; double at = 1e9;
        foreach (UIElement u in panel.Children)
        {
            var r = u as RadioButton; if (r == null || !r.IsEnabled || r.ActualWidth <= 0) continue; var q = Box(r, panel);
            // the distance to its edge; the row counts more than the place in it
            double dx = Math.Max(0, Math.Max(q.X - m.X, m.X - q.Right)), dy = Math.Max(0, Math.Max(q.Y - m.Y, m.Y - q.Bottom)), d = dx + 3 * dy; if (d < at) { at = d; best = r; }
        }
        return best;
    }
    public void Take(Point m)
    {
        from = m; moved = false; var r = Near(m); if (r.IsChecked == true) drop.Press();
        Frames.Add(dt => { bool down = Mouse.LeftButton == MouseButtonState.Pressed; if (down) Follow(Mouse.GetPosition(panel)); else End(Mouse.GetPosition(panel)); return down; });
    }
    public void Follow(Point m)
    {
        if (!moved && Math.Abs(m.X - from.X) + Math.Abs(m.Y - from.Y) < 5) return; var r = Near(m); if (r == null) return;
        if (!moved) { moved = true; drop.Press(); }
        // under the mouse, but never outside the buttons
        Rect all = Rect.Empty; foreach (UIElement u in panel.Children) { var b = u as RadioButton; if (b != null && b.ActualWidth > 0) all.Union(Box(b, panel)); }
        var q = Box(r, panel); q.X = Math.Max(all.X, Math.Min(all.Right - q.Width, m.X - q.Width / 2)); q.Y = Math.Max(all.Y, Math.Min(all.Bottom - q.Height, m.Y - q.Height / 2)); drop.Go(q, true);
    }
    public void End(Point m)
    {
        drop.Release(); if (!moved) return; moved = false; var r = Near(m); if (r != null && r.IsChecked != true) r.IsChecked = true; else back();
    }
}
static class Liquid
{
    // "Liquid glass" in Settings. Off: a drop blurs what lies under it and bends nothing
    public static bool On = true;
    // a button swells while it is held and wobbles when it is let go
    public static void Buttons()
    {
        EventManager.RegisterClassHandler(typeof(ButtonBase), UIElement.PreviewMouseLeftButtonDownEvent, new MouseButtonEventHandler((o, e) => { if (o is Button) Hold((ButtonBase)o); }), true);
    }
    static void Hold(ButtonBase b)
    {
        if (!SystemParameters.ClientAreaAnimation) return;
        var t = b.RenderTransform as ScaleTransform; if (t == null || t.IsFrozen) { t = new ScaleTransform(); b.RenderTransform = t; b.RenderTransformOrigin = new Point(0.5, 0.5); }
        // a wide button grows by as many pixels as a small one
        double grow = Math.Min(0.14, 6 / Math.Max(b.ActualWidth, 1)), tall = Math.Min(0.14, 4 / Math.Max(b.ActualHeight, 1)); var x = new Spring(t.ScaleX); var y = new Spring(t.ScaleY); x.Go(1 + grow, 0.22, 0.7); y.Go(1 + tall, 0.22, 0.7); double age = 0; bool up = false;
        Frames.Add(dt => {
            age += dt; if (!up && age > 0.09 && Mouse.LeftButton != MouseButtonState.Pressed) { up = true; x.Go(1, 0.32, 0.32); y.Go(1, 0.27, 0.32); }
            bool on = x.Step(dt) | y.Step(dt); t.ScaleX = x.X; t.ScaleY = y.X; return on || !up; });
    }
    // one drop behind the chosen button of a panel; it flows to the next one, and the mouse can drag it. fill null = a ring. `host` takes the place of the panel
    public static Grid Choice(Panel panel, string fill, double round)
    {
        var host = new Grid { Margin = panel.Margin }; panel.Margin = new Thickness(0); var solid = new Border(); if (fill != null) solid.SetResourceReference(Border.BackgroundProperty, fill); else { solid.BorderThickness = new Thickness(2); solid.SetResourceReference(Border.BorderBrushProperty, "Label"); }
        var under = new Border { Child = panel }; var front = new Canvas { IsHitTestVisible = false }; host.Children.Add(solid); host.Children.Add(under); host.Children.Add(front);
        var drop = new Drop(under, front, solid, 10, 8, round); solid.Visibility = Visibility.Collapsed;
        Action<bool> place = move => { bool any = false; foreach (UIElement u in panel.Children) { var r = u as RadioButton; if (r == null || r.IsChecked != true || r.ActualWidth <= 0) continue; any = true; solid.Visibility = Visibility.Visible; drop.Go(new Rect(r.TranslatePoint(new Point(0, 0), panel), new Size(r.ActualWidth, r.ActualHeight)), move); } if (!any) solid.Visibility = Visibility.Collapsed; };
        panel.AddHandler(ToggleButton.CheckedEvent, new RoutedEventHandler(delegate { place(host.IsVisible); }));
        panel.SizeChanged += delegate { place(false); }; host.Loaded += delegate { place(false); };
        // new buttons (cameras) are measured first
        panel.LayoutUpdated += delegate { if (solid.Visibility != Visibility.Visible && host.IsVisible) place(false); };
        var hand = new Hand(panel, drop, delegate { place(true); }); host.Tag = hand;
        panel.PreviewMouseLeftButtonDown += (o, e) => { if (hand.Near(e.GetPosition(panel)) != null) hand.Take(e.GetPosition(panel)); };
        return host;
    }
    // a plate of clear glass that stands still: it looks at `behind`, enlarges it a little and bends it at its edge. `deep`: how far the edge reaches in, `round`: its corner
    public static FrameworkElement Plate(FrameworkElement behind, double deep, double round)
    {
        var see = new VisualBrush(behind) { ViewboxUnits = BrushMappingMode.Absolute, Stretch = Stretch.Fill }; var bend = new Bend(); var v = new System.Windows.Shapes.Rectangle { Fill = see, Effect = On ? (Effect)bend : new BlurEffect { Radius = 6 }, IsHitTestVisible = false }; var g = new Grid { IsHitTestVisible = false, Children = { v } }; Rect was = Rect.Empty;
        Action fit = () => {
            if (!g.IsLoaded || g.ActualWidth < 1 || PresentationSource.FromVisual(behind) == null) return; var q = new Rect(g.TranslatePoint(new Point(0, 0), behind), new Size(g.ActualWidth, g.ActualHeight)); if (q == was) return; was = q;
            see.Viewbox = q; double r = Math.Min(round, Math.Min(q.Width, q.Height) / 2); bend.K = new Point4D(q.Width, q.Height, Math.Min(deep, Math.Min(q.Width, q.Height) / 2), 1);
            // a mask, because a clip does not cut the corners off what an effect draws
            g.OpacityMask = new DrawingBrush(new GeometryDrawing(Brushes.Black, null, new RectangleGeometry(new Rect(0, 0, q.Width, q.Height), r, r))); };
        g.Loaded += delegate { fit(); }; g.LayoutUpdated += delegate { fit(); }; return g;
    }
    // lets go when the mouse does, wherever that is
    static void Let(Drop d) { Frames.Add(dt => { if (Mouse.LeftButton == MouseButtonState.Pressed) return true; d.Release(); return false; }); }
    static T Part<T>(Control c, string n) where T : class { return c.Template == null ? null : c.Template.FindName(n, c) as T; }
    static readonly DependencyProperty DropProperty = DependencyProperty.RegisterAttached("Drop", typeof(Drop), typeof(Liquid));
    static Drop Of(Control c, double growX, double growY, Border solid) { var d = (Drop)c.GetValue(DropProperty); if (d == null) { d = new Drop(Part<Border>(c, "W"), Part<Canvas>(c, "Front"), solid, growX, growY, 0); c.SetValue(DropProperty, d); } return d; }
    // the knob of a switch; the green comes with it
    public static void Switch(CheckBox c, bool move)
    {
        var k = Part<Border>(c, "K"); var on = Part<UIElement>(c, "On"); if (k == null || on == null) return; bool first = c.GetValue(DropProperty) == null; var d = Of(c, 13, 9, k);
        if (first) { d.Moved = delegate { on.Opacity = Math.Max(0, Math.Min(1, (d.X - 2) / 18)); }; c.PreviewMouseLeftButtonDown += delegate { d.Press(); Let(d); }; }
        d.Go(new Rect(c.IsChecked == true ? 20 : 2, 2, 22, 18), move);
    }
    public static void Slide(Slider s)
    {
        Action<bool> place = move => { var k = Part<Border>(s, "K"); if (k == null || s.ActualWidth <= 0) return; bool first = s.GetValue(DropProperty) == null; var d = Of(s, 12, 9, k); if (first) { var fill = Part<FrameworkElement>(s, "Fill"); d.Moved = delegate { fill.Width = Math.Max(0, d.X + 13); }; }
            d.Go(new Rect((s.Value - s.Minimum) / (s.Maximum - s.Minimum) * (s.ActualWidth - 26), 6, 26, 16), move); };
        s.Loaded += delegate { place(false); }; s.ValueChanged += delegate { place(s.IsLoaded); }; s.SizeChanged += delegate { place(false); };
        s.PreviewMouseLeftButtonDown += delegate { var d = (Drop)s.GetValue(DropProperty); if (d != null) { d.Press(); Let(d); } };
    }
}
