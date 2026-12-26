// Settings: one black island at the top of the window that shows what the page below is about, the Home page and the Activities page.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Shapes;

// the text behind an info button
class Hint : TextBlock
{
    readonly string full;
    public Hint(string text) { full = text; Show(); }
    public void Show() { Text = Lang.T(full); }
}

partial class SettingsUi
{
    // ---------------- the island at the top ----------------
    Grid stage, act; Rectangle isl; TranslateTransform islAt; double stageTo = 232; int staged;   // the height the stage goes to, and when it set off
    const double ActW = 640, ActH = 200;   // the room of what is in the island, always around its middle
    Border bar; string playing; int played; double prevH, prevY;
    void BuildStage()
    {
        stage = F<Grid>("Stage"); bar = new Border { VerticalAlignment = VerticalAlignment.Top, Opacity = 0 }; bar.SetResourceReference(Border.BackgroundProperty, "Control");
        islAt = new TranslateTransform(); isl = new Rectangle { Width = 150, Height = 44, RadiusX = 22, RadiusY = 22, Fill = Brushes.Black, VerticalAlignment = VerticalAlignment.Top }; act = new Grid { Width = ActW, Height = ActH, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Top };
        System.Windows.Documents.TextElement.SetForeground(act, Brushes.White); isl.RenderTransform = islAt; var mid = new TranslateTransform(); act.RenderTransform = new TransformGroup { Children = { mid, islAt } }; isl.SizeChanged += delegate { mid.Y = (isl.ActualHeight - ActH) / 2; };
        foreach (UIElement e in new UIElement[] { bar, isl, act }) { e.IsHitTestVisible = false; stage.Children.Add(e); }   // under the window's lock screen preview
        stage.MouseLeftButtonDown += delegate { if (System.Windows.Input.Mouse.LeftButton == System.Windows.Input.MouseButtonState.Pressed) win.DragMove(); };
        prevH = S("islandHeight") == "" ? 100 : Convert.ToDouble(style["islandHeight"]); prevY = S("islandOffset") == "" ? 0 : Convert.ToDouble(style["islandOffset"]);
    }
    static readonly SineEase Glide = new SineEase { EasingMode = EasingMode.EaseInOut };   // soft at both ends
    // in the middle of the stage; y is given only at the top of the screen. Always one glide, never another alignment: that jumps
    void Morph(double w, double h, double r, double y) { MorphTo(w, h, r, (stageTo - h) / 2 + y); }
    void MorphTo(double w, double h, double r, double y)
    {
        var b = new BackEase { Amplitude = 0.28, EasingMode = EasingMode.EaseOut };
        Ease(isl, FrameworkElement.WidthProperty, w, 420, b); Ease(isl, FrameworkElement.HeightProperty, h, 420, b); Ease(isl, Rectangle.RadiusXProperty, r, 320, null); Ease(isl, Rectangle.RadiusYProperty, r, 320, null); Ease(islAt, TranslateTransform.YProperty, y, 420, Glide);
    }
    // the old content goes out of focus, the new one comes in
    void Put(FrameworkElement e)
    {
        foreach (FrameworkElement old in act.Children.Cast<FrameworkElement>().ToList()) { var gone = old; if (!Motion) { act.Children.Remove(gone); continue; } Blur(gone, 12, 0, 120); After(140, () => act.Children.Remove(gone)); }
        if (e == null) return; e.HorizontalAlignment = HorizontalAlignment.Center; e.VerticalAlignment = VerticalAlignment.Center; act.Children.Add(e);
        if (Motion) { e.Opacity = 0; int n = played; After(110, () => { if (n == played) Blur(e, 0, 1, 220); }); }
    }
    static void After(int ms, Action a) { var t = new System.Windows.Threading.DispatcherTimer { Interval = TimeSpan.FromMilliseconds(ms) }; t.Tick += delegate { t.Stop(); a(); }; t.Start(); }

    // the island for a page
    void Stage(string page)
    {
        if (stage == null) return; bool look = page == "look"; stageTo = page == "start" ? 232 : look ? Tall : 148; staged = Environment.TickCount;
        if (look) prev.Visibility = Visibility.Visible; else After(240, () => { if (Root(shown) != "look") prev.Visibility = Visibility.Collapsed; });
        int fade = shown == null ? 0 : 220; Ease(prev, UIElement.OpacityProperty, look ? 1 : 0, fade, null); Ease(act, UIElement.OpacityProperty, look ? 0 : 1, fade, null); Ease(F<Border>("StageBack"), UIElement.OpacityProperty, look ? 0 : 1, fade, null);
        Ease(stage, FrameworkElement.HeightProperty, stageTo, shown == null ? 0 : 420, Glide); Ease(bar, UIElement.OpacityProperty, page == "island" ? 1 : 0, 200, null);
        playing = null; played++;
        if (look) { Ease(isl, UIElement.OpacityProperty, 0, 160, null); return; }
        if (page == "island") { ShowIsland(prevH, prevY, true); return; }
        Ease(isl, UIElement.OpacityProperty, 1, 200, null);
        if (page == "start" || page == "general") Hello(page == "start" ? 1.05 : 0.72, page == "start");
        else if (page == "acts") Perform("media");
        else if (page == "face") { Morph(108, 108, 32, 0); Put(new Path { Data = Geometry.Parse("M8,30 V20 A12,12 0 0 1 20,8 H30 M70,8 H80 A12,12 0 0 1 92,20 V30 M92,70 V80 A12,12 0 0 1 80,92 H70 M30,92 H20 A12,12 0 0 1 8,80 V70 M34,37 V45 M66,37 V45 M51,37 V56 H46 M34,67 C42,75 58,75 66,67"), Stroke = Brushes.White, StrokeThickness = 5.5, StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round, StrokeLineJoin = PenLineJoin.Round, Stretch = Stretch.Uniform, Width = 56, Height = 56 }); }
        else if (page == "password") { var dots = HStack(); for (int i = 0; i < 6; i++) dots.Children.Add(new Ellipse { Width = 9, Height = 9, Fill = Brushes.White, Margin = new Thickness(4.5, 0, 4.5, 0) }); Pill(0xE72E, dots); }
    }
    // hello as the pen writes it; on Home the island then goes back to its small size
    void Hello(double k, bool rest)
    {
        played++; Morph(290 * k, 138 * k, 46 * k, 0); Put(null); int n = played; var w = Word(k * 0.84, 0, Motion ? 260 : -1, Brushes.White); act.Children.Add(w);
        if (rest && Motion) After(2500, () => { if (n == played) { Morph(Song(52).Width, 52, 26, 0); Put(Song(52)); } });
    }
    void Pill(int glyph, FrameworkElement right)
    {
        const double h = 56; var g = new Grid { Width = 272, Height = h }; var i = Tx(G(glyph), 21, "#FFFFFF"); i.FontFamily = glyphFont; i.VerticalAlignment = VerticalAlignment.Center; i.Margin = new Thickness(20, 0, 0, 0);
        right.HorizontalAlignment = HorizontalAlignment.Right; right.VerticalAlignment = VerticalAlignment.Center; right.Margin = new Thickness(0, 0, 21, 0); g.Children.Add(i); g.Children.Add(right); Morph(272, h, h / 2, 0); Put(g);
    }
    // the island with a song, `u` high
    static Grid Song(double u)
    {
        var g = new Grid { Height = u, Width = u * 4.6 }; var bars = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, u * 0.4, 0) };
        foreach (double k in new[] { 0.2, 0.42, 0.3, 0.46, 0.24 }) bars.Children.Add(new Border { Width = u * 0.07, Height = u * k, CornerRadius = new CornerRadius(u * 0.035), Background = Brushes.White, Margin = new Thickness(u * 0.035, 0, u * 0.035, 0) });
        g.Children.Add(new Border { Width = u * 0.6, Height = u * 0.6, CornerRadius = new CornerRadius(u * 0.16), HorizontalAlignment = HorizontalAlignment.Left, Margin = new Thickness(u * 0.2, 0, 0, 0), Background = new ImageBrush(Picture("cover.png")) }); g.Children.Add(bars); return g;
    }
    // the top of the screen with its menu bar, in the chosen shape, size and place, a little larger than life
    void ShowIsland(double height, double offset) { ShowIsland(height, offset, false); }
    void ShowIsland(double height, double offset, bool comes)
    {
        prevH = height; prevY = offset; if (stage == null || bar == null) return; played++; const double z = 1.35; bool pill = S("shape") == "island"; double gap = pill ? 6 * z : 0, u = 44 * z * height / 100 - 2 * gap; bar.Height = 44 * z;
        // the notch is a pill whose upper part is above the screen
        double more = pill ? 0 : u * 0.45; MorphTo(u * 4.4, u + more, pill ? u / 2 : u * 0.42, gap + offset * z - more); Ease(isl, UIElement.OpacityProperty, On("notch") ? 1 : 0.2, 200, null);
        if (!On("notch")) { act.Children.Clear(); return; } var s = Song(u); s.Margin = new Thickness(0, more, 0, 0); if (comes) { Put(s); return; }
        act.Children.Clear(); s.HorizontalAlignment = HorizontalAlignment.Center; s.VerticalAlignment = VerticalAlignment.Center; act.Children.Add(s);
    }
    // the island as it looks for one activity
    void Perform(string key)
    {
        if (playing == key) return; playing = key; played++;
        Func<string, FrameworkElement> say = t => Tx(t, 16, "#FFFFFF", FontWeights.SemiBold);
        switch (key)
        {
            case "media": Morph(Song(56).Width, 56, 28, 0); Put(Song(56)); break;
            case "hello": Hello(0.72, false); break;
            case "volume": var level = new Grid { Width = 110, Height = 7 }; level.Children.Add(new Border { CornerRadius = new CornerRadius(3.5), Background = Br("#48484A") }); level.Children.Add(new Border { CornerRadius = new CornerRadius(3.5), Background = Brushes.White, Width = 70, HorizontalAlignment = HorizontalAlignment.Left }); Pill(0xE767, level); break;
            case "glance": Pill(0xE706, say("28°")); break;
            case "notifications": Pill(0xE8BD, say("New message")); break;
            case "codes": Pill(0xE8D7, say("Copy code")); break;
            case "clipboard": Pill(0xE8C8, say("Copied")); break;
            case "battery": Pill(0xE83F, say("80%")); break;
            case "devices": Pill(0xE7F6, say("90%")); break;
            case "network": Pill(0xE701, say("Connected")); break;
            case "keyboard": Pill(0xE765, say("Caps Lock")); break;
            case "frozen": Pill(0xE7BA, say("Not responding")); break;
            case "agents": Pill(0xE99A, say("Working")); break;
            case "progress": Pill(0xE896, say("42%")); break;
            case "meetings": Pill(0xE714, say("Join")); break;
            case "reminders": Pill(0xEA8F, say("18:00")); break;
            case "duolingo": Pill(0xE013, say("1:13:53")); break;
            case "teleprompter": Pill(0xE8E4, say("0:35")); break;
            case "translate": Pill(0xF2B7, say("Good morning")); break;
            case "ocr": Pill(0xE8D2, say("Copied")); break;
            case "notes": Pill(0xE70B, say("Notes")); break;
            case "keywipe": Pill(0xE765, say("0:30")); break;
            case "breather": Pill(0xE95E, say("Take a break")); break;
            case "stats": Pill(0xE9D9, say("CPU 30%")); break;
            case "uninstall": Pill(0xE74D, say("Uninstalled")); break;
        }
    }

    // ---------------- Home ----------------
    TextBlock heroTitle, heroSub; Button runBtn, lockBtn; readonly Dictionary<string, TextBlock> links = new Dictionary<string, TextBlock>(); readonly Dictionary<string, Grid> steps = new Dictionary<string, Grid>(); StackPanel setup, about; bool? isRunning; bool hasFace;
    readonly List<CheckBox> acts = new List<CheckBox>();
    void BuildStart()
    {
        var p = Page("start", 0xE80F, "#0A84FF", "Home", null, null);
        var top = new DockPanel(); enabledSw = Switch(On("enabled"), sw => SetEnabled(sw.IsChecked == true)); AutomationProperties.SetName(enabledSw, Lang.T("Use PlayIsland")); enabledSw.ToolTip = Lang.T("Off stops PlayIsland, gives Win + L back to the Windows lock screen, stops it starting with Windows and brings back the WacOS notch. On puts it all back.");
        enabledSw.VerticalAlignment = VerticalAlignment.Center; enabledSw.LayoutTransform = new ScaleTransform(1.2, 1.2); DockPanel.SetDock(enabledSw, Dock.Right); top.Children.Add(enabledSw);
        heroTitle = Tx("Checking...", 28, "Label", FontWeights.SemiBold); heroSub = Tx("", 13, "Label2"); heroSub.Margin = new Thickness(0, 4, 24, 0); top.Children.Add(new StackPanel { Children = { heroTitle, heroSub } }); p.Children.Add(top);

        // only what is still to do; it goes when all is done
        setup = new StackPanel { Visibility = Visibility.Collapsed }; p.Children.Add(setup); var c = Card(setup, "Finish setting up");
        Action<string, string, string, Button> step = (key, title, hint, btn) => steps[key] = AddRow(c, title, hint, btn, true).Grid;
        step("pw", "Set a lock password", "Without a password, any key opens the lock.", Btn("Set password", () => { ShowPage("password"); newPw.Focus(); }));
        step("ff", "Install ffmpeg", "Needed for Face ID, screen recording and video wallpapers. About 100 MB.", Btn("Install", InstallFfmpeg));
        step("face", "Set up Face ID", "Unlock by looking at your webcam.", Btn("Set up", () => ShowPage("face")));

        about = new StackPanel(); p.Children.Add(about); c = Card(about, null);   // once nothing is left to do
        Link(c, "island", "Dynamic Island", 0, null); Link(c, "acts", "Activities", 0, null); Link(c, "look", "Lock Screen", 0, null);

        lockBtn = Btn("Lock now", () => { if (Sys.Off) { Say("Turn on Use PlayIsland first"); return; } if (Asked("lock")) Say("Locking..."); }, "Accent"); lockBtn.Margin = new Thickness(0);
        runBtn = Btn("Restart", () => { if (Sys.LockPids().Count > 0) { Sys.StopLock(); Say("Restarting PlayIsland..."); } else Say("Starting PlayIsland..."); Sys.StartLock(); RefreshStatus(); });
        var btns = HStack(lockBtn, runBtn); btns.Margin = new Thickness(0, 18, 0, 0); p.Children.Add(btns);
        navs["start"].Checked += delegate { UpdateHome(); };
    }
    void InstallFfmpeg()
    {
        try
        {
            System.Diagnostics.Process.Start("cmd.exe", "/c title Installing ffmpeg & winget install --id Gyan.FFmpeg -e --accept-source-agreements --accept-package-agreements & echo. & echo Done. Close this window and press Restart in PlayIsland. & pause");
            Say("Installing ffmpeg in a new window...");
        }
        catch { System.Diagnostics.Process.Start("https://ffmpeg.org/download.html"); Say("Download ffmpeg and add it to PATH."); }
    }
    // what Home says; also after a change of the language
    void UpdateHome()
    {
        if (runBtn == null) return; bool run = isRunning == true;
        heroTitle.Text = Lang.T(isRunning == null ? "Checking..." : run ? "PlayIsland is on" : Sys.Off ? "PlayIsland is off" : "PlayIsland is stopped"); heroSub.Text = Lang.T(Sys.Off ? "Win + L uses the Windows lock screen." : run ? "Move the mouse to the top of the screen and click the island." : "Press Start to bring the island back.");
        runBtn.Content = Lang.T(run ? "Restart" : "Start"); runBtn.Visibility = lockBtn.Visibility = Sys.Off ? Visibility.Collapsed : Visibility.Visible;
        links["island"].Text = Lang.T(!On("notch") ? "Off" : S("shape") == "island" ? "Floating pill" : "Notch at the top edge"); links["acts"].Text = string.Format(Lang.T("{0} of {1} are on"), acts.Count(a => a.IsChecked == true), acts.Count);
        foreach (var g in groups) { int on = g.Value.Count(a => a.IsChecked == true); links[g.Key].Text = on == g.Value.Count ? Lang.T("On") : on == 0 ? Lang.T("Off") : string.Format(Lang.T("{0} of {1} are on"), on, g.Value.Count); }
        links["me"].Text = Name(); links["wall"].Text = Lang.T(S("wallpaper") == "" ? "Desktop" : "Your own"); links["clock"].Text = Lang.T(On("clock") ? "On" : "Off");
        links["look"].Text = Lang.T(!On("lockScreen") ? "Off" : hasFace ? "Opens with Face ID" : "On");
    }

    // ---------------- Activities ----------------
    // the pointer or the keyboard on a row: the island above shows it
    void Act(StackPanel c, string key, string title, string hint, bool on, string keys = null)
    {
        var sw = Switch(on, s => { style[key] = s.IsChecked == true; Save(); UpdateHome(); Say(title + ": " + (s.IsChecked == true ? "on" : "off")); }); acts.Add(sw); groups[into].Add(sw); FrameworkElement right = sw; if (keys != null) { sw.Margin = new Thickness(12, 0, 0, 0); right = HStack(Keys(keys), sw); AutomationProperties.SetName(sw, Lang.T(title)); }
        var g = AddRow(c, title, hint, right).Grid; g.Background = Brushes.Transparent; g.MouseEnter += delegate { Perform(key); }; sw.GotKeyboardFocus += delegate { Perform(key); };
    }
    void BuildActs()
    {
        var p = Page("acts", 0xECAA, "#FF2D55", "Activities", "Activities", "What the island may show.");
        var c = Card(p, null); Action<string, string, int, string> group = (key, title, glyph, colour) => { Link(c, key, title, glyph, colour); groups[key] = new List<CheckBox>(); };
        group("a-music", "Music and messages", 0xE8D6, "#FF2D55"); group("a-pc", "This PC", 0xE7F8, "#0A84FF"); group("a-work", "Work and study", 0xE8FD, "#FF9500"); group("a-tools", "Tools", 0xECAA, "#5E5CE6"); Link(c, "a-facts", "Weather and calendar", 0xE706, "#32ADE6");
        Func<string, string, StackPanel> open = (key, title) => { into = key; return Card(Sub(key, "acts", "Activities", title, "Point at one to see it in the island."), null); };
        c = open("a-music", "Music and messages");
        Act(c, "media", "Now playing", null, On("media"));
        Act(c, "notifications", "Notifications", "Shows the message for 5 seconds. Rest the pointer on it to answer, click it to open the app", On("notifications"));
        Act(c, "codes", "Login codes", "One click copies the code from a notification. The island never shows the digits", On("codes"));
        Act(c, "clipboard", "Copied", "The message, and the clipboard page with your last 24 copies. They stay in memory; only texts you pin are saved, encrypted. Password managers are left out", On("clipboard"));
        Act(c, "glance", "Small facts when nothing runs", "One icon and one value: date, weather or rain, sunset, next event, a low battery", On("glance"));
        Act(c, "hello", "Hello", "The island writes hello once after you sign in to Windows", On("hello"));
        c = open("a-pc", "This PC");
        Act(c, "volume", "Volume and brightness", null, On("volume"));
        Act(c, "battery", "Battery and power mode", null, On("battery"));
        Act(c, "devices", "Earbuds and Bluetooth", null, On("devices"));
        Act(c, "network", "Wi-Fi, VPN and internet", null, On("network"));
        Act(c, "keyboard", "Caps Lock and input language", null, On("keyboard"));
        Act(c, "frozen", "Apps that do not respond", "Wait for the app or close it", On("frozen"));
        c = open("a-work", "Work and study");
        Act(c, "agents", "AI agents", "Claude Code and Copilot progress, Antigravity usage and alerts", On("agents"));
        Act(c, "progress", "Downloads and file copies", null, On("progress"));
        Act(c, "meetings", "Join meetings", "Two minutes before a calendar event with a Google Meet, Zoom or Teams link", On("meetings"));
        Act(c, "reminders", "Reminders", "Press Ctrl + Alt + M and write, for example: call mom 6pm", On("reminders"), "Ctrl Alt M");
        Act(c, "duolingo", "Duolingo", "Every evening: how long the day still is for your lesson, until you press Done today", S("duolingo") == "True");
        if (S("duoAt") == "") style["duoAt"] = "20:00"; AddRow(c, "Duolingo starts at", null, Pills("duoAt", new[] { "18:00", "20:00", "21:00", "22:00" }));
        AddRow(c, "Duolingo message", null, Btn("Preview", () => { if (Sys.LockPids().Count == 0) { Say("Start PlayIsland first"); return; } if (Asked("duoTry")) Say("Click the island to open it"); }));
        AddRow(c, "Your own figure", "Put PNG pictures with a clear background in this folder: happy, waits, bored, sad, angry and party. With only happy.png it stays the same all evening. Without pictures you see Pip.", Btn("Open folder", () => { System.IO.Directory.CreateDirectory(Sys.P("figure")); System.Diagnostics.Process.Start("explorer.exe", Sys.P("figure")); }));
        c = open("a-tools", "Tools");
        Act(c, "translate", "Translate", "Select text and press Ctrl + Alt + T. The text goes to Google Translate, only when you ask", On("translate"), "Ctrl Alt T");
        Act(c, "ocr", "Text Capture", "Press Ctrl + Alt + O and mark a part of the screen. The text is read on this PC", On("ocr"), "Ctrl Alt O");
        Act(c, "notes", "Notes", "A notepad in the island. It stays on this PC", On("notes"));
        Act(c, "teleprompter", "Teleprompter", "Your script under the camera, at a steady speed", On("teleprompter"));
        Act(c, "stats", "System Stats", null, On("stats"));
        Act(c, "breather", "Breather", "Breaks for eyes, back and water. You choose them in the island", On("breather"));
        Act(c, "keywipe", "KeyWipe", "Locks the keys while you clean them. Ctrl + Alt + Del always works", On("keywipe"));
        Act(c, "uninstall", "Uninstall", "Drop an app or a folder on the island. It ends what still runs. Apps use their own uninstaller, folders go to the Recycle Bin", On("uninstall"));
        c = Card((StackPanel)((Border)c.Parent).Parent, "Screen recording"); AddRow(c, "Start and stop", "Saved to your Videos folder.", Keys("Ctrl Alt R"));
        AddRow(c, "Record screen sound", "Recordings include what your speakers play, not your microphone. A change counts from the next recording.", Switch(On("recSound"), s => {
            style["recSound"] = s.IsChecked == true; Save(); Say("Record screen sound: " + (s.IsChecked == true ? "on" : "off")); }));
        factsPage = Sub("a-facts", "acts", "Activities", "Weather and calendar", null);
    }
    StackPanel factsPage; string into; readonly Dictionary<string, List<CheckBox>> groups = new Dictionary<string, List<CheckBox>>();
    // the keys of a shortcut, as small key caps
    static FrameworkElement Keys(string keys)
    {
        var s = HStack(); foreach (string k in keys.Split(' ')) { var t = Tx(k, 11, "Label2", FontWeights.Medium); var b = new Border { CornerRadius = new CornerRadius(5), Padding = new Thickness(6, 2, 6, 3), Margin = new Thickness(3, 0, 0, 0), Child = t, VerticalAlignment = VerticalAlignment.Center }; b.SetResourceReference(Border.BackgroundProperty, "Control"); s.Children.Add(b); } return s;
    }
    static Hint Sentence(string text)
    {
        var h = new Hint(text) { FontSize = 12, LineHeight = 16, TextWrapping = TextWrapping.Wrap }; h.SetResourceReference(TextBlock.ForegroundProperty, "Label2"); return h;
    }
}
