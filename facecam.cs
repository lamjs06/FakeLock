// FaceCam: lightweight 2D face unlock for the fake lock screen.
// ffmpeg reads small grey frames from the webcam, Windows' built-in FaceDetector finds the face,
// and an LBP-histogram pattern (classic LBPH) is compared with the saved face. All of it runs on a
// background thread; the UI only polls State. No liveness check (a photo works too) - by design.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Threading;
using Windows.Graphics.Imaging;
using Windows.Foundation;
using Windows.Media.FaceAnalysis;
using Windows.Security.Cryptography;

public static class FaceCam {
  // 0 off, 1 looking (no face), 2 face seen (comparing), 3 match, 4 no match, 5 enrolled, 9 error
  public static volatile int State;
  public static volatile string Error = "";
  public static double LastDist = -1, Threshold = 0;
  public static volatile int Frames, Brightness, FaceWidth;   // for the log / troubleshooting
  // setup: live colour preview (BGRA, FW x FH, raw camera = not mirrored) and the 4 head directions done
  public static volatile int Dirs, PreviewSeq, CenterDone;   // Dirs bits: 1 up, 2 right, 4 down, 8 left (as you see yourself in a mirror)
  public static readonly object PreviewLock = new object();
  public static byte[] Preview;
  public const int Width = 480, Height = 270;
  // Device = your webcam's DirectShow name. List yours with: ffmpeg -list_devices true -f dshow -i dummy
  public static string Ffmpeg = "ffmpeg", Device = "Integrated Camera", DataFile = "face.dat";

  const int FW = 480, FH = 270, CROP = 96, GRID = 6, CELL = CROP / GRID, BINS = 59;
  static Process ff; static Thread th; static volatile bool stop;
  static List<float[]> refs = new List<float[]>();
  static readonly byte[] uniform = BuildUniform();

  public static bool Enrolled { get { return !NeedsSetup; } }   // an old-format face.dat counts as not set up

  // Start(enroll): stops any previous run, then starts the camera thread. enroll=false compares against the
  // saved face (State 9 if none is saved); enroll=true records a new face and writes face.dat on success.
  public static void Start(bool enroll) {
    Stop();
    State = 1; Error = ""; stop = false; LastDist = -1; Dirs = 0; CenterDone = 0;
    if (!enroll && !Load()) { State = 9; Error = "no face saved"; return; }
    th = new Thread(() => Run(enroll)); th.IsBackground = true; th.Start();
  }

  // Stop(): signals the thread, kills ffmpeg (frees the webcam at once) and waits up to 1.5 s for it to end.
  public static void Stop() {
    stop = true;
    try { if (ff != null && !ff.HasExited) ff.Kill(); } catch { }   // killing ffmpeg releases the camera at once
    ff = null;
    if (th != null && th != Thread.CurrentThread) th.Join(1500);
    th = null;
  }

  public static void Reset() { Stop(); try { File.Delete(DataFile); } catch { } State = 0; }

  // Run(enroll): background loop. Reads raw frames from ffmpeg (dshow webcam), finds the face with Windows'
  // FaceDetector, describes it with Describe() and either matches it (2 frames in a row under Threshold)
  // or collects setup samples (straight on, then up / right / down / left). Reports progress via State.
  static void Run(bool enroll) {
    try {
      var psi = new ProcessStartInfo(Ffmpeg,
        "-loglevel error -f dshow -video_size 640x360 -framerate 30 -pixel_format nv12 -i video=\"" + Device + "\" " +
        "-vf \"fps=" + (enroll ? 20 : 10) + ",scale=" + FW + ":" + FH + ",format=" + (enroll ? "bgra" : "gray") + "\" -f rawvideo -");
      psi.UseShellExecute = false; psi.CreateNoWindow = true; psi.RedirectStandardOutput = true; psi.RedirectStandardError = true;
      ff = Process.Start(psi);
      var p = ff;
      p.ErrorDataReceived += (s, e) => { if (!string.IsNullOrEmpty(e.Data)) Error = e.Data; };
      p.BeginErrorReadLine();
      var det = Wait(FaceDetector.CreateAsync());
      var outp = p.StandardOutput.BaseStream;
      int bpp = enroll ? 4 : 1;   // setup reads colour for the preview, unlock reads cheap grey
      var raw = new byte[FW * FH * bpp];
      var frame = enroll ? new byte[FW * FH] : raw;
      if (enroll) { lock (PreviewLock) Preview = new byte[raw.Length]; }
      var samples = new List<float[]>(); var centre = new List<float[]>();
      double c0x = 0, c0y = 0, c0w = 0, sx = 0, sy = 0; var perDir = new int[4]; int lastTake = 0;
      int faceFrames = 0, good = 0, n = 0;
      while (!stop) {
        int got = 0;
        while (got < raw.Length) { int r = outp.Read(raw, got, raw.Length - got); if (r <= 0) break; got += r; }
        if (got < raw.Length) { if (!stop) { State = 9; if (Error == "") Error = "camera stopped"; } break; }
        n++; Frames = n;
        if (enroll) {
          lock (PreviewLock) { Buffer.BlockCopy(raw, 0, Preview, 0, raw.Length); } PreviewSeq = n;
          for (int k = 0, q = 0; k < frame.Length; k++, q += 4) frame[k] = (byte)((29 * raw[q] + 150 * raw[q + 1] + 77 * raw[q + 2]) >> 8);   // BGRA -> BT.601 luma, same as ffmpeg gray
        }
        if (n % 10 == 1) { long t = 0; for (int k = 0; k < frame.Length; k += 97) t += frame[k]; Brightness = (int)(t / (frame.Length / 97)); }
        var bmp = SoftwareBitmap.CreateCopyFromBuffer(CryptographicBuffer.CreateFromByteArray(frame), BitmapPixelFormat.Gray8, FW, FH);   // detector runs on grey either way
        var faces = Wait(det.DetectFacesAsync(bmp));
        bmp.Dispose();
        if (faces.Count == 0) { if (State == 2) State = 1; good = 0; continue; }
        var box = faces[0].FaceBox;
        foreach (var fc in faces) if (fc.FaceBox.Width > box.Width) box = fc.FaceBox;
        FaceWidth = (int)box.Width;
        if (box.Width < 40) { State = 1; continue; }   // too far away / tiny false hit
        State = 2;
        var h = Describe(frame, (int)box.X, (int)box.Y, (int)box.Width, (int)box.Height);
        if (enroll) {
          double cx = box.X + box.Width / 2.0, cy = box.Y + box.Height / 2.0;
          if (CenterDone == 0) {
            // look straight first: 5 samples ~1 s, and remember where the face sits
            if (n - lastTake >= 2) { centre.Add(h); lastTake = n; c0x += cx; c0y += cy; c0w += box.Width; }
            if (centre.Count >= 5) { c0x /= 5; c0y /= 5; c0w /= 5; CenterDone = 1; samples.AddRange(centre); }
            continue;
          }
          // then move the head up / right / down / left (2D: the face moves in the picture); mirror x so
          // "right" is right as you see yourself in the preview
          // a nod or a turn in place only shifts the face box a little: smooth out the jitter and take small moves
          sx = sx == 0 ? cx : sx * 0.5 + cx * 0.5; sy = sy == 0 ? cy : sy * 0.5 + cy * 0.5;
          double dx = -(sx - c0x) / c0w, dy = (sy - c0y) / c0w;
          int dir = -1;
          if (Math.Abs(dy) >= Math.Abs(dx)) { if (dy < -0.055) dir = 0; else if (dy > 0.055) dir = 2; }
          else { if (dx > 0.065) dir = 1; else if (dx < -0.065) dir = 3; }
          if (dir >= 0 && perDir[dir] < 2 && n - lastTake >= 2) { samples.Add(h); perDir[dir]++; lastTake = n; Dirs |= 1 << dir; }
          if (Dirs == 15) { Save(samples, centre); State = 5; break; }
          continue;
        }
        faceFrames++; if (faceFrames == 1) { LastDesc = null; lastBest = double.MaxValue; }
        double best = double.MaxValue, bestBase = double.MaxValue;
        for (int i = 0; i < refs.Count; i++) { double d = Chi2(h, refs[i]); best = Math.Min(best, d); if (i < baseCount) bestBase = d < bestBase ? d : bestBase; }
        LastDist = best;
        if (LastDesc == null || best < lastBest) { LastDesc = h; lastBest = best; }   // closest frame this try (for LearnLast)
        // only your face: close to the looks (STRICT x threshold) AND still near the setup samples themselves,
        // so learned looks can never walk the match over to someone else
        good = best < Threshold * STRICT && bestBase < Threshold ? good + 1 : 0;
        if (good >= 3) { if (best < Threshold * 0.6 && best > Threshold * 0.35) Learn(h); State = 3; break; }   // three frames in a row agree -> unlock; learn only clearly-you looks
        if (faceFrames >= 25) { State = 4; break; }   // ~2.5 s of a face that isn't you -> fail
      }
    } catch (Exception ex) { State = 9; Error = ex.GetBaseException().Message; }
    finally { try { if (ff != null && !ff.HasExited) ff.Kill(); } catch { } }
  }

  // no Windows SDK here, so no AsTask(): wait on the WinRT call directly (we're on a background thread)
  static T Wait<T>(IAsyncOperation<T> op) {
    while (op.Status == AsyncStatus.Started) Thread.Sleep(2);
    if (op.Status != AsyncStatus.Completed) throw op.ErrorCode ?? new Exception("WinRT call " + op.Status);
    return op.GetResults();
  }

  // crop the face (a bit taller than the box, which cuts the chin), scale to 96x96, equalise, LBP histograms
  static float[] Describe(byte[] f, int x, int y, int w, int h) {
    var c = new byte[CROP * CROP];
    // inner face: skip the top 15% of the box (hairline) and 10% each side (background / ears)
    double x0 = x + w * 0.10, y0 = y + h * 0.15, sy = h * 0.95 / CROP, sx = w * 0.80 / CROP;
    for (int j = 0; j < CROP; j++) for (int i = 0; i < CROP; i++) {
      int px = Math.Min(FW - 1, Math.Max(0, (int)(x0 + i * sx)));
      int py = Math.Min(FH - 1, Math.Max(0, (int)(y0 + j * sy)));
      c[j * CROP + i] = f[py * FW + px];
    }
    var hist = new int[256]; int inside = 0;
    for (int k = 0; k < c.Length; k++) if (oval[k]) { hist[c[k]]++; inside++; }   // equalise on the face only   // histogram equalisation: lighting matters less
    var map = new byte[256]; int sum = 0;
    for (int k = 0; k < 256; k++) { sum += hist[k]; map[k] = (byte)(sum * 255 / inside); }
    for (int k = 0; k < c.Length; k++) c[k] = map[c[k]];
    var d = new float[GRID * GRID * BINS];
    for (int j = 1; j < CROP - 1; j++) for (int i = 1; i < CROP - 1; i++) {
      if (!oval[j * CROP + i]) continue;   // corners of the square = background
      int ctr = c[j * CROP + i], code = 0;
      if (c[(j - 1) * CROP + i - 1] >= ctr) code |= 1;   if (c[(j - 1) * CROP + i] >= ctr) code |= 2;
      if (c[(j - 1) * CROP + i + 1] >= ctr) code |= 4;   if (c[j * CROP + i + 1] >= ctr) code |= 8;
      if (c[(j + 1) * CROP + i + 1] >= ctr) code |= 16;  if (c[(j + 1) * CROP + i] >= ctr) code |= 32;
      if (c[(j + 1) * CROP + i - 1] >= ctr) code |= 64;  if (c[j * CROP + i - 1] >= ctr) code |= 128;
      int cell = Math.Min(GRID - 1, j / CELL) * GRID + Math.Min(GRID - 1, i / CELL);
      d[cell * BINS + uniform[code]]++;
    }
    for (int cell = 0; cell < GRID * GRID; cell++) {   // each cell sums to 1
      float s = 0; for (int b = 0; b < BINS; b++) s += d[cell * BINS + b];
      if (s > 0) for (int b = 0; b < BINS; b++) d[cell * BINS + b] /= s;
    }
    return d;
  }

  // Chi2(a, b): chi-square distance between two LBP histograms. 0 = identical; smaller = more alike.
  public static double Chi2(float[] a, float[] b) {
    double s = 0;
    for (int k = 0; k < a.Length; k++) { double t = a[k] + b[k]; if (t > 0) { double u = a[k] - b[k]; s += u * u / t; } }
    return s;
  }

  static readonly bool[] oval = BuildOval();
  static bool[] BuildOval() {
    var m = new bool[CROP * CROP]; double r = CROP / 2.0;
    for (int j = 0; j < CROP; j++) for (int i = 0; i < CROP; i++) { double u = (i + 0.5 - r) / r, v = (j + 0.5 - r) / r; m[j * CROP + i] = u * u + v * v <= 1.0; }
    return m;
  }
  static byte[] BuildUniform() {   // the 58 "uniform" LBP codes get their own bin, everything else shares bin 58
    var m = new byte[256]; byte next = 0;
    for (int k = 0; k < 256; k++) {
      int t = 0; for (int b = 0; b < 8; b++) if (((k >> b) & 1) != ((k >> ((b + 1) % 8)) & 1)) t++;
      m[k] = t <= 2 ? next++ : (byte)58;
    }
    return m;
  }

  // Save(straight, turned): sets the match Threshold from the straight-on samples and writes face.dat.
  static void Save(List<float[]> s, List<float[]> c) {
    // threshold: comfortably above how different your straight-on samples are from each other
    // (the turned-head samples are kept as extra references, so a slightly turned face matches too)
    double max = 0, mean = 0; int cnt = 0;
    for (int i = 0; i < c.Count; i++) for (int j = i + 1; j < c.Count; j++) { double d = Chi2(c[i], c[j]); max = Math.Max(max, d); mean += d; cnt++; }
    mean /= Math.Max(1, cnt);
    Threshold = Math.Max(max * 1.5, mean * 2.2);
    refs.Clear(); refs.AddRange(s); learned.Clear(); baseCount = s.Count;
    Write();
    LastDist = mean;
  }
  const double STRICT = 0.8;   // match limit as a share of the setup threshold (1.0 let other people in)
  const double MAGIC = -2.0;   // v2 header (v1 files started with the threshold, always positive)
  static readonly List<float[]> learned = new List<float[]>(); static int baseCount;
  public static float[] LastDesc; static double lastBest = double.MaxValue;
  static void Write() {
    var tmp = DataFile + ".tmp";
    using (var w = new BinaryWriter(File.Create(tmp))) {
      w.Write(MAGIC); w.Write(Threshold); w.Write(baseCount); w.Write(learned.Count); w.Write(refs[0].Length);
      for (int i = 0; i < baseCount; i++) foreach (var x in refs[i]) w.Write(x);
      foreach (var v in learned) foreach (var x in v) w.Write(x);
    }
    File.Copy(tmp, DataFile, true); File.Delete(tmp);
  }
  // keep the newest 12 learned looks (new hair, glasses, lighting); the setup samples always stay
  static void Learn(float[] h) {
    try {
      foreach (var r in refs) if (Chi2(h, r) < Threshold * 0.35) return;   // already covered
      learned.Add(h); if (learned.Count > 12) learned.RemoveAt(0);
      refs.RemoveRange(baseCount, refs.Count - baseCount); refs.AddRange(learned); Write(); Learned++;
    } catch { }
  }
  public static volatile int Learned;
  // you typed the password right after Face ID missed: that missed face was you, learn it (Apple does the same)
  public static bool LearnLast() {
    var h = LastDesc; if (h == null || refs.Count == 0) return false;
    if (lastBest > Threshold * 1.1) return false;   // not close to you (someone else / bad frame): don't (2.2 taught it strangers)
    Learn(h); LastDesc = null; return true;
  }
  public static bool NeedsSetup { get { if (!File.Exists(DataFile)) return true; try { using (var r = new BinaryReader(File.OpenRead(DataFile))) return r.ReadDouble() != MAGIC; } catch { return true; } } }

  // Load(): reads face.dat into refs and Threshold. False when the file is missing or in an old format.
  static bool Load() {
    if (!File.Exists(DataFile)) return false;
    refs.Clear();
    learned.Clear();
    using (var r = new BinaryReader(File.OpenRead(DataFile))) {
      if (r.ReadDouble() != MAGIC) return false;   // old format: set up again
      Threshold = r.ReadDouble(); baseCount = r.ReadInt32(); int nl = r.ReadInt32(), len = r.ReadInt32();
      for (int i = 0; i < baseCount + nl; i++) { var v = new float[len]; for (int k = 0; k < len; k++) v[k] = r.ReadSingle(); refs.Add(v); if (i >= baseCount) learned.Add(v); }
    }
    // drop learned looks that drifted away from the setup face (the old loose learning took in other people)
    int before = learned.Count;
    learned.RemoveAll(v => { double b = double.MaxValue; for (int i = 0; i < baseCount; i++) b = Math.Min(b, Chi2(v, refs[i])); return b > Threshold * 0.8; });
    if (learned.Count != before) { refs.RemoveRange(baseCount, refs.Count - baseCount); refs.AddRange(learned); try { Write(); } catch { } }
    return refs.Count > 0;
  }
}
