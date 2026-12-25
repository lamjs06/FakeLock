// The clock in Settings > Lock Screen: styles, weight and colour like the Mac's Clock Appearance, and the preview in the same glass as the lock.
// The glass is digits.rs once more, for one small picture: change both together.
// C# 5 only (built with the .NET Framework csc).
using System;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using IOPath = System.IO.Path;

partial class SettingsUi
{
    // what style.json calls it, what it is called here, the font
    static readonly string[][] Faces = { new[] { "Display", "Classic", "SF Pro Display, Segoe UI Variable Display" }, new[] { "Rounded", "Rounded", "SF Pro Rounded, Segoe UI Variable Display" }, new[] { "Stencil", "Stencil", "SF Pro Rounded, Segoe UI Variable Display" },
        new[] { "Serif", "Serif", "PlayIsland Serif" }, new[] { "Slab", "Slab", "PlayIsland Slab" }, new[] { "Rail", "Rail", "SF Pro Display, Segoe UI Variable Display" } };
    static readonly string[] Weights = { "Light", "Regular", "Medium", "SemiBold", "Bold", "Heavy" };
    Image pClock; BitmapSource wallNow; string clockNow;

    void ClockCard(StackPanel page)
    {
        var c = Card(page, "Clock");
        AddRow(c, "Show large clock", "Off: the time stands beside the date.", Switch(On("clock"), s => { style["clock"] = s.IsChecked == true; Save(); }));
        Sep(c); var row = new System.Windows.Controls.Primitives.UniformGrid { Columns = 6, Margin = new Thickness(8, 10, 8, 8) }; c.Children.Add(row);
        foreach (var f in Faces)
        {
            string key = f[0]; var shape = Digits("12", key, "Bold", 34); var ink = new System.Windows.Shapes.Path { Data = shape, Width = shape.Bounds.Width, Height = shape.Bounds.Height, Stretch = Stretch.Fill }; ink.SetResourceReference(System.Windows.Shapes.Shape.FillProperty, "Label");
            var r = new RadioButton { Style = (Style)Res("Face"), GroupName = "font", Content = ink, Tag = Lang.T(f[1]), IsChecked = S("font") == key }; AutomationProperties.SetName(r, Lang.T(f[1]));
            r.Checked += delegate { style["font"] = key; Save(); }; row.Children.Add(r);
        }
        var sl = new Slider { Minimum = 0, Maximum = Weights.Length - 1, Width = 250, IsSnapToTickEnabled = true, TickFrequency = 1, SmallChange = 1, LargeChange = 1, Value = Math.Max(0, Array.IndexOf(Weights, S("weight"))) }; Liquid.Slide(sl);
        sl.ValueChanged += delegate { string w = Weights[(int)Math.Round(sl.Value)]; if (S("weight") == w) return; style["weight"] = w; Save(); }; AddRow(c, "Weight", null, sl);
        var sw = new StackPanel { Orientation = Orientation.Horizontal };
        foreach (var col in Colors)
        {
            string name = col[0]; bool clear = col[1].Length == 0; var r = new RadioButton { Style = (Style)Res("Swatch"), GroupName = "color", ToolTip = Lang.T(name), Background = clear ? LiquidBrush() : Br(col[1]), IsChecked = clear ? Colors.All(x => x[0] != S("color") || x[1].Length == 0) : S("color") == name, Margin = new Thickness(0) };
            AutomationProperties.SetName(r, Lang.T(name)); r.Checked += delegate { style["color"] = name; Save(); }; sw.Children.Add(r);
        }
        AddRow(c, "Colour", null, Liquid.Choice(sw, null, 0));
        AddBlock(c, "Password box", Pills("box", new[] { "Frosted", "Liquid Glass", "Clear", "Dark" }));
    }

    // ---- the shapes ----
    static string fontDir;
    // the two fonts of the clock are in this program; WPF only reads them from a folder
    static string FontDir()
    {
        if (fontDir != null) return fontDir; string dir = Sys.P("cache\\fonts"); var a = Assembly.GetExecutingAssembly();
        try { Directory.CreateDirectory(dir); foreach (string n in a.GetManifestResourceNames().Where(x => x.StartsWith("font-"))) using (var s = a.GetManifestResourceStream(n)) { string f = IOPath.Combine(dir, n.Substring(5)); if (File.Exists(f) && new FileInfo(f).Length == s.Length) continue; using (var o = File.Create(f)) s.CopyTo(o); } }
        catch (Exception e) { Sys.Log("fonts of the clock", e); }
        return fontDir = dir;
    }
    static FontFamily FaceFont(string face)
    {
        string n = (Faces.FirstOrDefault(f => f[0] == face) ?? new[] { "", "", face == "Mono" ? "SF Mono, Cascadia Mono" : Faces[1][2] })[2];
        return n.StartsWith("PlayIsland") ? new FontFamily(new Uri(FontDir() + "\\"), "./#" + n) : new FontFamily(n);
    }
    static double Cut(char c) { return "05689".IndexOf(c) >= 0 ? 0.5 : c == '2' ? 0.52 : c == '3' ? 0.55 : c == '4' ? 0.56 : 0; }
    // the digits as one shape around 0,0; the colon stands in the middle of the digits
    static Geometry Digits(string s, string face, string weight, double px)
    {
        FontWeight w; try { w = (FontWeight)new FontWeightConverter().ConvertFromString(weight); } catch { w = FontWeights.SemiBold; }   // unknown weight name: the default
        if (weight == "Heavy") w = FontWeights.ExtraBold; var type = new Typeface(FaceFont(face), FontStyles.Normal, w, FontStretches.Normal); var all = new GeometryGroup { FillRule = FillRule.Nonzero }; double x = 0;
        Func<char, FormattedText> set = c => new FormattedText(c.ToString(), System.Globalization.CultureInfo.InvariantCulture, FlowDirection.LeftToRight, type, px, Brushes.Black); var zero = set('0').BuildGeometry(new Point()).Bounds; double mid = zero.Y + zero.Height / 2;
        foreach (char c in s)
        {
            var t = set(c); Geometry g = t.BuildGeometry(new Point()); var b = g.Bounds;
            if (face == "Stencil" && Cut(c) > 0) g = Geometry.Combine(g, new RectangleGeometry(new Rect(b.X + b.Width * Cut(c) - 0.018 * px, b.Y - 1, 0.036 * px, b.Height + 2)), GeometryCombineMode.Exclude, null, 0.02, ToleranceType.Absolute);
            if (face == "Rail") g = Geometry.Combine(g, g.GetWidenedPathGeometry(new Pen(Brushes.Black, Math.Max(0.06 * px, 2)), 0.02, ToleranceType.Absolute), GeometryCombineMode.Intersect, null, 0.02, ToleranceType.Absolute);
            all.Children.Add(new GeometryGroup { FillRule = FillRule.Nonzero, Children = { g }, Transform = new TranslateTransform(x, -(c == ':' ? b.Y + b.Height / 2 : mid)) }); x += t.WidthIncludingTrailingWhitespace - 0.01 * px;
        }
        var o = new GeometryGroup { FillRule = FillRule.Nonzero, Children = { all }, Transform = new TranslateTransform(-x / 2, 0) }; o.Freeze(); return o;
    }

    // ---- the glass ----
    // the clock of the preview: `px` high letters, their middle `top` below the top of a screen of w x h points
    void DrawClock(double w, double h, double px, double top)
    {
        string t = DateTime.Now.ToString("HH:mm"); bool big = On("clock"); pClock.Visibility = big ? Visibility.Visible : Visibility.Hidden; string key = t + S("font") + S("weight") + S("color") + (wallNow == null ? 0 : wallNow.GetHashCode()); if (key == clockNow) return; clockNow = key;
        const double z = 2; int W = (int)(px * 4.2 * z), H = (int)(px * 1.4 * z); double left = w / 2 - W / z / 2, up = top - H / z / 2; pClock.Width = W / z; pClock.Height = H / z; pClock.Margin = new Thickness(0, up, 0, 0);
        Func<Action<DrawingContext>, byte[]> shot = draw => { var v = new DrawingVisual(); using (var d = v.RenderOpen()) draw(d); var b = new RenderTargetBitmap(W, H, 96, 96, PixelFormats.Pbgra32); b.Render(v); var p = new byte[W * H * 4]; b.CopyPixels(p, W * 4, 0); return p; };
        var shape = Digits(t, S("font"), S("weight"), px * z); var ink = shot(d => { d.PushTransform(new TranslateTransform(W / 2.0, H / 2.0)); d.DrawGeometry(Brushes.White, null, shape); });
        var back = shot(d => { d.DrawRectangle(Br("#3A3A3C"), null, new Rect(0, 0, W, H)); if (wallNow == null) return; double k = Math.Max(w / wallNow.PixelWidth, h / wallNow.PixelHeight) * z, ww = wallNow.PixelWidth * k, hh = wallNow.PixelHeight * k; d.DrawImage(wallNow, new Rect((w * z - ww) / 2 - left * z, (h * z - hh) / 2 - up * z, ww, hh)); });
        var col = Colors.FirstOrDefault(x => x[0] == S("color") && x[1].Length > 0); Color date; var o = Glassy(ink, back, W, H, px * z, col == null ? (Color?)null : (Color)ColorConverter.ConvertFromString(col[1]), S("font") == "Display" || S("font") == "Rail", out date);
        var pic = BitmapSource.Create(W, H, 96, 96, PixelFormats.Pbgra32, null, o, W * 4); pic.Freeze(); pClock.Source = pic; pDate.Foreground = new SolidColorBrush(date);
    }
    static byte[] Glassy(byte[] shape, byte[] back, int w, int h, double px, Color? tint, bool fillet, out Color date)
    {
        int n = w * h; var a = new float[n]; for (int i = 0; i < n; i++) a[i] = shape[i * 4 + 3] / 255f; if (fillet) { int r = Math.Max(1, (int)Math.Round(px * 0.018)); var sharp = a; a = Soft(a, w, h, r); for (int i = 0; i < n; i++) a[i] = Math.Max(0, Math.Min(sharp[i], (a[i] - 0.5f) * 2 * r + 0.5f)); } var d = Depth(a, w, h); var hill = Soft(d, w, h, 1);
        float[][] soft = new float[3][], near = new float[3][]; for (int c = 0; c < 3; c++) { var v = new float[n]; for (int i = 0; i < n; i++) v[i] = back[i * 4 + c] / 255f; soft[c] = Soft(v, w, h, (int)Math.Round(px * 0.043)); near[c] = Soft(v, w, h, (int)Math.Round(px * 0.01)); }
        var lum = new float[n]; for (int i = 0; i < n; i++) lum[i] = (back[i * 4] * 0.11f + back[i * 4 + 1] * 0.59f + back[i * 4 + 2] * 0.3f) / 255f; lum = Soft(lum, w, h, (int)(px * 0.147)); var close = Soft(a, w, h, (int)Math.Ceiling(px * 0.015)); var wide = Soft(a, w, h, (int)(px * 0.06)); int fall = (int)(px * 0.02);
        double edge = px * 0.055, lineW = Math.Max(1, px * 0.0085); var o = new byte[n * 4]; var ink = tint.HasValue ? new[] { tint.Value.B / 255.0, tint.Value.G / 255.0, tint.Value.R / 255.0 } : null;
        for (int y = 1; y < h - 1; y++) for (int x = 1; x < w - 1; x++)
        {
            int i = y * w + x; double shade = (0.10 * close[i] + 0.06 * (y >= fall ? wide[i - fall * w] : 0)) * (1 - a[i]) * (1 + 2.6 * Math.Max(0, Math.Min(1, (lum[i] - 0.68) / 0.24))); o[i * 4 + 3] = (byte)Math.Round(255 * Math.Min(1, a[i] + shade)); if (a[i] <= 0) continue;
            double gx = hill[i + 1] - hill[i - 1], gy = hill[i + w] - hill[i - w], len = Math.Max(Math.Sqrt(gx * gx + gy * gy), 1e-3), nx = gx / len, ny = gy / len, k = Math.Max(0, Math.Min(1, 1 - d[i] / edge)), m = Math.Pow(k, 1.5) * 0.85, push = k * k * px * 0.16;
            int j = Math.Max(0, Math.Min(h - 1, (int)Math.Round(y + ny * push))) * w + Math.Max(0, Math.Min(w - 1, (int)Math.Round(x + nx * push))); double to = nx * 0.55 + ny * 0.83;
            double line = Math.Max(0, Math.Min(1, 1 - Math.Max(0, d[i] - 0.4) / lineW)) * (0.07 + 0.3 * Math.Pow(Math.Max(0, -to), 1.5) + 0.24 * Math.Pow(Math.Max(0, to), 2)), more = (0.23 + 0.24 * Math.Pow(1 - lum[i], 2.2)) * (ink == null ? 1 : 0.35) + line;
            var v = new double[3]; for (int c = 0; c < 3; c++) v[c] = soft[c][i] * (1 - m) + near[c][j] * m; double grey = v[0] * 0.11 + v[1] * 0.59 + v[2] * 0.3;
            for (int c = 0; c < 3; c++) { double z = (ink == null ? v[c] : ink[c] * (0.41 + 0.34 * grey) + v[c] * 0.25) + more; o[i * 4 + c] = (byte)Math.Round(255 * Math.Min(1, z) * a[i]); }
        }
        var s = new double[3]; int seen = 0; for (int i = 0; i < n / 6; i++) { for (int c = 0; c < 3; c++) s[c] += back[i * 4 + c] / 255.0; seen++; } for (int c = 0; c < 3; c++) s[c] /= seen; double cool = 1 - s.Min();
        Func<double, double, byte> f = (v, plus) => (byte)(255 * Math.Max(0, Math.Min(1, v + (1 - v) * 0.72 + plus * cool))); date = tint.HasValue ? Color.FromRgb((byte)(tint.Value.R * 0.75 + 64), (byte)(tint.Value.G * 0.75 + 64), (byte)(tint.Value.B * 0.75 + 64)) : Color.FromRgb(f(s[2], -0.05), f(s[1], 0.03), f(s[0], 0.03)); return o;
    }
    // two box blurs each way
    static float[] Soft(float[] v, int w, int h, int n)
    {
        v = (float[])v.Clone(); if (n <= 0) return v; var o = new float[v.Length]; float k = 1f / (2 * n + 1);
        for (int pass = 0; pass < 4; pass++)
        {
            bool across = pass % 2 == 0; int len = across ? w : h, step = across ? 1 : w, lines = across ? h : w, next = across ? w : 1;
            for (int l = 0; l < lines; l++) { int at = l * next; float sum = 0; for (int i = -n; i <= n; i++) sum += v[at + Math.Max(0, Math.Min(len - 1, i)) * step]; for (int i = 0; i < len; i++) { o[at + i * step] = sum * k; sum += v[at + Math.Min(len - 1, i + n + 1) * step] - v[at + Math.Max(0, i - n) * step]; } }
            var t = v; v = o; o = t;
        }
        return v;
    }
    // how far every point is from the outside
    static float[] Depth(float[] a, int w, int h)
    {
        var d = new float[a.Length]; for (int i = 0; i < d.Length; i++) d[i] = a[i] >= 0.99f ? 1e6f : a[i]; const float q = 1.414f;
        for (int y = 1; y < h - 1; y++) for (int x = 1; x < w - 1; x++) { int i = y * w + x; if (d[i] > 0) d[i] = Math.Min(d[i], Math.Min(Math.Min(d[i - 1], d[i - w]) + 1, Math.Min(d[i - w - 1], d[i - w + 1]) + q)); }
        for (int y = h - 2; y > 0; y--) for (int x = w - 2; x > 0; x--) { int i = y * w + x; if (d[i] > 0) d[i] = Math.Min(d[i], Math.Min(Math.Min(d[i + 1], d[i + w]) + 1, Math.Min(d[i + w + 1], d[i + w - 1]) + q)); }
        return d;
    }
}
