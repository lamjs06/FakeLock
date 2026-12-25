// The lock screen at the top of Settings > Lock Screen: a small display on its own wallpaper, out of focus.
// The settings scroll away under its soft lower edge, and the display gets smaller to make room for them.
// C# 5 only (built with the .NET Framework csc).
using System;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Media;
using System.Windows.Media.Effects;
using System.Windows.Media.Imaging;

partial class SettingsUi
{
    const double Tall = 304, Low = 184, Glow = 64;   // the stage: at the top of the page, scrolled, and its soft edge
    Grid screenWall, blurWall; double screenW = 504; ScrollViewer lookView;

    // `drawn`: clock, name and password box, made for a screen 284 high
    void LookStage(StackPanel page, Grid drawn)
    {
        const double h = 284; double w = h * Math.Min(1.9, Math.Max(1.5, SystemParameters.PrimaryScreenWidth / SystemParameters.PrimaryScreenHeight)); screenW = w; var round = new CornerRadius(20);
        screenWall = new Grid(); blurWall = new Grid();
        var screen = new Grid { Width = w, Height = h };
        screen.Children.Add(new Border { CornerRadius = round, Background = Brushes.Black, Effect = new DropShadowEffect { BlurRadius = 34, ShadowDepth = 10, Direction = 270, Opacity = 0.45 } });   // apart from the text, which an effect would blur
        screen.Children.Add(screenWall); screen.Children.Add(drawn);
        screen.Children.Add(new Border { CornerRadius = round, BorderThickness = new Thickness(1.2), BorderBrush = Br("#4DFFFFFF") });
        var all = new Grid { ClipToBounds = true };    // clipped: the fade is measured on what is drawn
        all.Children.Add(blurWall); all.Children.Add(new Border { Background = Br("#33000000") });
        var fade = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(0, 1) }; var from = new GradientStop(Black(255), 0.9); fade.GradientStops.Add(from); var half = new GradientStop(Black(110), 0.95); fade.GradientStops.Add(half); fade.GradientStops.Add(new GradientStop(Black(0), 1));
        var back = new Grid { OpacityMask = fade }; back.Children.Add(all);
        var front = new Grid(); front.Children.Add(back); front.Children.Add(new Viewbox { Child = screen, Margin = new Thickness(0, 20, 0, 42) });
        prev = new Border { IsHitTestVisible = false, Child = front }; stage.Children.Add(prev);

        // the page lies under the whole stage, so nothing jumps when the stage changes its height
        lookView = pages["look"]; var sv = lookView; Panel.SetZIndex(stage, 1); page.Margin = new Thickness(32, Tall + 8, 32, 36);
        stage.SizeChanged += delegate
        {
            double now = stage.ActualHeight; from.Offset = 1 - Glow / Math.Max(Glow, now); half.Offset = (1 + from.Offset) / 2; sv.Margin = new Thickness(0, -now, 0, 0);
            var bar = sv.Template == null ? null : sv.Template.FindName("PART_VerticalScrollBar", sv) as ScrollBar; if (bar != null) bar.Margin = new Thickness(0, now, 0, 0);
        };
        sv.ScrollChanged += (o, e) => { if (shown != "look" || e.OriginalSource != sv || e.VerticalChange == 0 || sv.VerticalOffset == 0 && Environment.TickCount - staged < 480) return; stage.BeginAnimation(FrameworkElement.HeightProperty, null); stage.Height = Math.Max(Low, Tall - sv.VerticalOffset); };
        stage.MouseWheel += (o, e) => { if (shown == "look") sv.ScrollToVerticalOffset(sv.VerticalOffset - e.Delta * 0.4); };
        // the keyboard must not lead to a control behind the stage
        page.RequestBringIntoView += (o, e) =>
        {
            var t = e.TargetObject as FrameworkElement; if (t == null || !t.IsDescendantOf(sv)) return; e.Handled = true;
            double y = t.TransformToAncestor(sv).Transform(new Point(0, 0)).Y, end = y + t.ActualHeight + 12 - sv.ViewportHeight, over = y - 12 - (y < Tall ? Math.Max(Low, stage.ActualHeight) : 0);
            if (y < stage.ActualHeight + 12) sv.ScrollToVerticalOffset(sv.VerticalOffset + over); else if (end > 0) sv.ScrollToVerticalOffset(sv.VerticalOffset + end);
        };
    }
    // the other pages end below the stage: what scrolls up there fades out
    static void SoftTop(ScrollViewer sv)
    {
        sv.ScrollChanged += (o, e) =>
        {
            if (e.OriginalSource != sv || e.VerticalChange == 0) return; double h = Math.Min(32, sv.VerticalOffset);
            sv.OpacityMask = h <= 0 ? null : new LinearGradientBrush(Black(0), Black(255), new Point(0, 0), new Point(0, h)) { MappingMode = BrushMappingMode.Absolute };
        };
    }
    static Color Black(byte a) { return Color.FromArgb(a, 0, 0, 0); }

    // a new wallpaper comes in over the old one
    void ShowWall(BitmapSource b, ImageSource soft)
    {
        wallNow = b; Clocks();
        Brush sharp = b == null ? Br("#3A3A3C") : new ImageBrush(b) { Stretch = Stretch.UniformToFill }, blur = soft == null ? Br("#2C2C2E") : new ImageBrush(soft) { Stretch = Stretch.UniformToFill };
        FadeOver(screenWall, new Border { CornerRadius = new CornerRadius(20), Background = sharp }); FadeOver(blurWall, new Border { Background = blur, Margin = new Thickness(-20) });
    }
    static void FadeOver(Grid g, Border now)
    {
        var old = g.Children.Cast<UIElement>().ToList(); g.Children.Add(now); if (old.Count == 0) return;
        now.Opacity = Motion ? 0 : 1; Ease(now, UIElement.OpacityProperty, 1, 320, null); After(340, () => { foreach (var x in old) g.Children.Remove(x); });
    }
}
