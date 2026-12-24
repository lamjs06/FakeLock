// FaceCam: 2D face unlock for the fake lock screen.
// ffmpeg reads small colour frames from the webcam. YuNet (a tiny face detector) finds the face and five
// points on it (eyes, nose, mouth corners); the face is straightened to 112x112 with those points and SFace
// turns it into 128 numbers that describe who it is, not the light on it. Both models (OpenCV Zoo, Apache-2.0)
// run on Windows ML, which is built into Windows. A match = cosine similarity to a saved sample.
// All of it runs on a background thread; the UI only polls State. No liveness check (a photo works too).
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Threading;
using Windows.AI.MachineLearning;

public static class FaceCam {
  // State: what the camera thread is doing; lock.ps1's Face-Poll / Enroll-Poll read it every 100 ms
  public const int Off = 0, Looking = 1, Comparing = 2, Matched = 3, NoMatch = 4, Saved = 5, Failed = 9;
  public static volatile int State;
  public static volatile string Error = "";
  // LastDist / Threshold: 1 - cosine similarity (0 = identical, smaller = more alike), so the log reads the same way
  public static double LastDist = -1, Threshold = 1 - MATCH;
  public static volatile int Frames, Brightness, FaceWidth;   // for the log / troubleshooting
  // setup: live colour preview (BGRA, FW x FH, raw camera = not mirrored) and the 4 head directions done
  public static volatile int Dirs, PreviewSeq, CenterDone;   // Dirs bits: 1 up, 2 right, 4 down, 8 left (as you see yourself in a mirror)
  public static readonly object PreviewLock = new object();
  public static byte[] Preview;
  public const int Width = 480, Height = 270;
  // Device = your webcam's DirectShow name. List yours with: ffmpeg -list_devices true -f dshow -i dummy
  public static string Ffmpeg = "ffmpeg", Device = "Integrated Camera", DataFile = "face.dat";
  // models\ next to face.dat unless set
  public static string ModelDir;

  // MATCH: SFace cosine similarity for "same person". OpenCV's published value is 0.363; a bit above it
  // keeps strangers out. LEARN: a look this close to the setup samples is clearly you and is kept.
  const double MATCH = 0.42, LEARN = 0.55, PW_LEARN = 0.30;
  const int FW = 480, FH = 270, DET = 640, EMB = 128;
  static Process ff; static Thread th; static volatile bool stop;
  static List<float[]> refs = new List<float[]>();
  // Note(what, e): a failure with a harmless fallback; debug output only (camera thread, not the UI's log.txt)
  static void Note(string what, Exception e) { Trace.WriteLine("FakeLock FaceCam " + what + ": " + e.Message); }

  public static bool Enrolled { get { return !NeedsSetup; } }   // an old-format face.dat counts as not set up

  // Start(enroll): stops any previous run, then starts the camera thread. enroll=false compares against the
  // saved face (State 9 if none is saved); enroll=true records a new face and writes face.dat on success.
  public static void Start(bool enroll) {
    Stop();
    State = Looking; Error = ""; stop = false; LastDist = -1; Dirs = 0; CenterDone = 0;
    if (!enroll && !Load()) { State = Failed; Error = "no face saved"; return; }
    th = new Thread(() => Run(enroll)); th.IsBackground = true; th.Start();
  }

  // Stop(): signals the thread, kills ffmpeg (frees the webcam at once) and waits up to 1.5 s for it to end.
  public static void Stop() {
    stop = true;
    try { if (ff != null && !ff.HasExited) ff.Kill(); } catch (Exception e) { Note("stopping ffmpeg", e); }   // killing ffmpeg releases the camera at once
    ff = null;
    if (th != null && th != Thread.CurrentThread) th.Join(1500);
    th = null;
  }

  public static void Reset() { Stop(); File.Delete(DataFile); State = Off; }   // a locked file throws: the caller logs it, so a "reset" never silently keeps your face

  // ---------------- models (loaded once per process, ~80 ms) ----------------
  static LearningModelSession detS, recS; static string detIn, recIn;
  static readonly object modelLock = new object();
  static void LoadModels() {
    lock (modelLock) {
      if (detS != null) return;
      string dir = ModelDir ?? Path.Combine(Path.GetDirectoryName(Path.GetFullPath(DataFile)), "models");
      string dp = Path.Combine(dir, "face_detection_yunet_2023mar.onnx"), rp = Path.Combine(dir, "face_recognition_sface_2021dec.onnx");
      if (!File.Exists(dp) || !File.Exists(rp)) throw new Exception("Face ID models missing in " + dir);
      var dev = new LearningModelDevice(LearningModelDeviceKind.Cpu);
      var dm = LearningModel.LoadFromFilePath(dp); var rm = LearningModel.LoadFromFilePath(rp);
      foreach (var f in dm.InputFeatures) detIn = f.Name;
      foreach (var f in rm.InputFeatures) recIn = f.Name;
      detS = new LearningModelSession(dm, dev); recS = new LearningModelSession(rm, dev);
    }
  }

  // Run(enroll): background loop. Reads BGRA frames from ffmpeg (dshow webcam), finds the face with YuNet,
  // describes it with SFace and either matches it (2 frames in a row) or collects setup samples
  // (straight on, then up / right / down / left). Reports progress via State.
  static void Run(bool enroll) {
    try {
      var psi = new ProcessStartInfo(Ffmpeg,
        "-loglevel error -f dshow -video_size 640x360 -framerate 30 -pixel_format nv12 -i video=\"" + Device + "\" " +
        "-vf \"fps=" + (enroll ? 20 : 15) + ",scale=" + FW + ":" + FH + ",format=bgra\" -f rawvideo -");
      psi.UseShellExecute = false; psi.CreateNoWindow = true; psi.RedirectStandardOutput = true; psi.RedirectStandardError = true;
      ff = Process.Start(psi);
      var p = ff;
      p.ErrorDataReceived += (s, e) => { if (!string.IsNullOrEmpty(e.Data)) Error = e.Data; };
      p.BeginErrorReadLine();
      LoadModels();   // while the camera warms up
      var outp = p.StandardOutput.BaseStream;
      var raw = new byte[FW * FH * 4];
      if (enroll) { lock (PreviewLock) Preview = new byte[raw.Length]; }
      var samples = new List<float[]>(); var centre = new List<float[]>();
      double c0x = 0, c0y = 0, c0w = 0, sx = 0, sy = 0; var perDir = new int[4]; int lastTake = 0;
      int faceFrames = 0, good = 0, n = 0;
      while (!stop) {
        int got = 0;
        while (got < raw.Length) { int r = outp.Read(raw, got, raw.Length - got); if (r <= 0) break; got += r; }
        if (got < raw.Length) { if (!stop) { State = Failed; if (Error == "") Error = "camera stopped"; } break; }
        n++; Frames = n;
        if (enroll) { lock (PreviewLock) { Buffer.BlockCopy(raw, 0, Preview, 0, raw.Length); } PreviewSeq = n; }
        if (n % 10 == 1) { long t = 0; int c = 0; for (int k = 0; k < raw.Length; k += 4 * 97) { t += (29 * raw[k] + 150 * raw[k + 1] + 77 * raw[k + 2]) >> 8; c++; } Brightness = (int)(t / c); }
        var face = Detect(raw);
        if (face == null) { if (State == Comparing) State = Looking; good = 0; continue; }
        FaceWidth = (int)face[2];
        if (face[2] < 40) { State = Looking; continue; }   // too far away / tiny false hit
        State = Comparing;
        var h = Describe(raw, face);
        if (enroll) {
          double cx = face[0] + face[2] / 2.0, cy = face[1] + face[3] / 2.0;
          if (CenterDone == 0) {
            // look straight first: 5 samples ~0.5 s, and remember where the face sits
            if (n - lastTake >= 2) { centre.Add(h); lastTake = n; c0x += cx; c0y += cy; c0w += face[2]; }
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
          if (Dirs == 15) { Save(samples, centre); State = Saved; break; }
          continue;
        }
        faceFrames++; if (faceFrames == 1) { LastDesc = null; lastBest = -1; }
        double best = -1, bestBase = -1;
        for (int i = 0; i < refs.Count; i++) { double s = Cos(h, refs[i]); if (s > best) best = s; if (i < baseCount && s > bestBase) bestBase = s; }
        LastDist = 1 - best;
        if (LastDesc == null || best > lastBest) { LastDesc = h; lastBest = best; }   // closest frame this try (for LearnLast)
        // learned looks help (new room, glasses) but the face must also stay near the setup samples themselves
        good = best >= MATCH && bestBase >= MATCH - 0.05 ? good + 1 : 0;
        if (good >= 2) { if (bestBase >= LEARN && best < 0.8) Learn(h); State = Matched; break; }   // two frames agree -> unlock
        if (faceFrames >= 30) { State = NoMatch; break; }   // ~2 s of a face that isn't you -> fail
      }
    } catch (Exception ex) { State = Failed; Error = ex.GetBaseException().Message; }
    finally { try { if (ff != null && !ff.HasExited) ff.Kill(); } catch (Exception e) { Note("stopping ffmpeg", e); } }
  }

  // ---------------- YuNet: face box + 5 points ----------------
  static readonly float[] detBuf = new float[3 * DET * DET];
  static readonly int[] detXMap = BuildXMap();
  static int[] BuildXMap() {
    const double sc = (double)DET / FW;
    var m = new int[DET];
    for (int x = 0; x < DET; x++) m[x] = Math.Min(FW - 1, (int)(x / sc));
    return m;
  }
  // Detect(bgra): the most confident face as { x, y, w, h, score, lx0, ly0 ... lx4, ly4 } in frame pixels, or null.
  // The 480x270 frame is scaled into the top-left of a 640x640 input (BGR, 0-255, as OpenCV feeds it).
  static double[] Detect(byte[] f) {
    const double sc = (double)DET / FW; int dh = (int)(FH * sc);
    int plane = DET * DET;
    for (int y = 0; y < dh; y++) {
      int fyOff = Math.Min(FH - 1, (int)(y / sc)) * FW;
      int rowOff = y * DET;
      for (int x = 0; x < DET; x++) {
        int q = (fyOff + detXMap[x]) * 4, o = rowOff + x;
        detBuf[o] = f[q]; detBuf[plane + o] = f[q + 1]; detBuf[2 * plane + o] = f[q + 2];
      }
    }
    var b = new LearningModelBinding(detS);
    b.Bind(detIn, TensorFloat.CreateFromArray(new long[] { 1, 3, DET, DET }, detBuf));
    var r = detS.Evaluate(b, "d").Outputs;
    double[] best = null; double bs = 0.6;   // OpenCV's demo uses 0.9; 0.6 still finds faces in dim rooms
    double bs2 = bs * bs;
    foreach (int s in new[] { 8, 16, 32 }) {
      var cls = View(r, "cls_" + s); var obj = View(r, "obj_" + s); var box = View(r, "bbox_" + s); var kps = View(r, "kps_" + s);
      int cols = DET / s, count = cls.Count;
      for (int i = 0; i < count; i++) {
        float cf = cls[i], of = obj[i];
        if (cf <= 0f || of <= 0f) continue;
        double c = cf > 1f ? 1.0 : cf, o = of > 1f ? 1.0 : of;
        double sc2 = c * o;
        if (sc2 <= bs2) continue;
        double score = Math.Sqrt(sc2);
        bs = score; bs2 = sc2; int row = i / cols, col = i % cols;
        double cx = (col + box[i * 4]) * s, cy = (row + box[i * 4 + 1]) * s, w = Math.Exp(box[i * 4 + 2]) * s, hh = Math.Exp(box[i * 4 + 3]) * s;
        if (best == null) best = new double[15];
        best[0] = (cx - w / 2) / sc; best[1] = (cy - hh / 2) / sc; best[2] = w / sc; best[3] = hh / sc; best[4] = score;
        for (int k = 0; k < 5; k++) { best[5 + k * 2] = (kps[i * 10 + k * 2] + col) * s / sc; best[6 + k * 2] = (kps[i * 10 + k * 2 + 1] + row) * s / sc; }
      }
    }
    return best;
  }
  static float[] Arr(IReadOnlyList<float> v) { var a = new float[v.Count]; for (int i = 0; i < a.Length; i++) a[i] = v[i]; return a; }
  static IReadOnlyList<float> View(IReadOnlyDictionary<string, object> r, string name) {
    return ((TensorFloat)r[name]).GetAsVectorView();
  }

  // ---------------- align + SFace ----------------
  // where the 5 points sit on the 112x112 face SFace was trained on (the standard ArcFace template)
  static readonly double[] tpl = { 38.2946, 51.6963, 73.5318, 51.5014, 56.0252, 71.7366, 41.5493, 92.3655, 70.7299, 92.2041 };
  static readonly float[] recBuf = new float[3 * 112 * 112];
  // Describe(bgra, face): straightens the face with a similarity transform (rotate + scale + shift, least
  // squares over the 5 points), samples it bilinearly into 112x112 RGB and returns SFace's unit-length 128 numbers.
  static float[] Describe(byte[] f, double[] d) {
    // fit tpl = a*p - b*p.y + t (x), b*p.x + a*p.y + t (y)
    double mx = 0, my = 0, ux = 0, uy = 0;
    for (int k = 0; k < 5; k++) { mx += d[5 + 2 * k]; my += d[6 + 2 * k]; ux += tpl[2 * k]; uy += tpl[2 * k + 1]; }
    mx /= 5; my /= 5; ux /= 5; uy /= 5;
    double sxx = 0, sab = 0, sba = 0;
    for (int k = 0; k < 5; k++) {
      double px = d[5 + 2 * k] - mx, py = d[6 + 2 * k] - my, qx = tpl[2 * k] - ux, qy = tpl[2 * k + 1] - uy;
      sxx += px * px + py * py; sab += px * qx + py * qy; sba += px * qy - py * qx;
    }
    double a = sab / sxx, bb = sba / sxx;
    // inverse map: source = R^-1 (dst - t)
    double det = a * a + bb * bb, ia = a / det, ib = -bb / det;
    int plane = 112 * 112;
    for (int y = 0; y < 112; y++) for (int x = 0; x < 112; x++) {
      double qx = x - ux, qy = y - uy;
      double srcX = ia * qx - ib * qy + mx, srcY = ib * qx + ia * qy + my;
      int x0 = (int)Math.Floor(srcX), y0 = (int)Math.Floor(srcY); double fx = srcX - x0, fy = srcY - y0;
      int o = y * 112 + x;
      double w00 = (1 - fx) * (1 - fy), w10 = fx * (1 - fy), w01 = (1 - fx) * fy, w11 = fx * fy;
      if (x0 >= 0 && x0 + 1 < FW && y0 >= 0 && y0 + 1 < FH) {
        int i00 = (y0 * FW + x0) * 4, i10 = i00 + 4, i01 = i00 + FW * 4, i11 = i01 + 4;
        for (int c = 0; c < 3; c++) {
          int ch = 2 - c;
          recBuf[c * plane + o] = (float)(f[i00 + ch] * w00 + f[i10 + ch] * w10 + f[i01 + ch] * w01 + f[i11 + ch] * w11);
        }
      } else {
        for (int c = 0; c < 3; c++) {   // BGRA channel 2-c -> RGB plane c (OpenCV feeds SFace RGB, 0-255)
          double v = Px(f, x0, y0, 2 - c) * w00 + Px(f, x0 + 1, y0, 2 - c) * w10
                   + Px(f, x0, y0 + 1, 2 - c) * w01 + Px(f, x0 + 1, y0 + 1, 2 - c) * w11;
          recBuf[c * plane + o] = (float)v;
        }
      }
    }
    var b = new LearningModelBinding(recS);
    b.Bind(recIn, TensorFloat.CreateFromArray(new long[] { 1, 3, 112, 112 }, recBuf));
    float[] e = null;
    foreach (var kv in recS.Evaluate(b, "r").Outputs) { var tf = kv.Value as TensorFloat; if (tf != null) e = Arr(tf.GetAsVectorView()); }
    double n = 0; foreach (var x in e) n += x * x; n = Math.Sqrt(n);
    for (int k = 0; k < e.Length; k++) e[k] = (float)(e[k] / n);
    return e;
  }
  static double Px(byte[] f, int x, int y, int c) {
    x = x < 0 ? 0 : x >= FW ? FW - 1 : x; y = y < 0 ? 0 : y >= FH ? FH - 1 : y; return f[(y * FW + x) * 4 + c];
  }
  // Cos(a, b): cosine similarity of two unit vectors. 1 = identical, about 0 = unrelated.
  public static double Cos(float[] a, float[] b) { double s = 0; for (int k = 0; k < a.Length; k++) s += a[k] * b[k]; return s; }

  // Save(all, straight): writes face.dat. LastDist = the spread of your straight-on samples (for the log).
  static void Save(List<float[]> s, List<float[]> c) {
    double mean = 0; int cnt = 0;
    for (int i = 0; i < c.Count; i++) for (int j = i + 1; j < c.Count; j++) { mean += 1 - Cos(c[i], c[j]); cnt++; }
    refs.Clear(); refs.AddRange(s); learned.Clear(); baseCount = s.Count;
    Threshold = 1 - MATCH;
    Write();
    LastDist = mean / Math.Max(1, cnt);
  }
  const double MAGIC = -3.0;   // v3 header: SFace samples (v2 = LBP histograms, set up again)
  static readonly List<float[]> learned = new List<float[]>(); static int baseCount;
  public static float[] LastDesc; static double lastBest = -1;
  static void Write() {
    var tmp = DataFile + ".tmp";
    using (var w = new BinaryWriter(File.Create(tmp))) {
      w.Write(MAGIC); w.Write(Threshold); w.Write(baseCount); w.Write(learned.Count); w.Write(EMB);
      for (int i = 0; i < baseCount; i++) foreach (var x in refs[i]) w.Write(x);
      foreach (var v in learned) foreach (var x in v) w.Write(x);
    }
    File.Copy(tmp, DataFile, true); File.Delete(tmp);
  }
  // keep the newest 12 learned looks (new room, hair, glasses); the setup samples always stay
  static void Learn(float[] h) {
    try {
      foreach (var r in refs) if (Cos(h, r) > 0.85) return;   // already covered
      learned.Add(h); if (learned.Count > 12) learned.RemoveAt(0);
      refs.RemoveRange(baseCount, refs.Count - baseCount); refs.AddRange(learned); Write(); Learned++;
    } catch (Exception e) { Note("saving a learned look to face.dat", e); }
  }
  public static volatile int Learned;
  // you typed the password right after Face ID missed: that missed face was you, learn it (Apple does the same)
  public static bool LearnLast() {
    var h = LastDesc; if (h == null || refs.Count == 0) return false;
    double b = -1; for (int i = 0; i < baseCount; i++) b = Math.Max(b, Cos(h, refs[i]));
    if (b < PW_LEARN) return false;   // not near your setup face (someone else tried first / bad frame): don't
    Learn(h); LastDesc = null; return true;
  }
  public static bool NeedsSetup { get { if (!File.Exists(DataFile)) return true; try { using (var r = new BinaryReader(File.OpenRead(DataFile))) return r.ReadDouble() != MAGIC; } catch { return true; } } }

  // Load(): reads face.dat into refs. False when the file is missing or in an old format.
  static bool Load() {
    if (!File.Exists(DataFile)) return false;
    refs.Clear(); learned.Clear();
    using (var r = new BinaryReader(File.OpenRead(DataFile))) {
      if (r.ReadDouble() != MAGIC) return false;   // old format: set up again
      r.ReadDouble(); Threshold = 1 - MATCH; baseCount = r.ReadInt32(); int nl = r.ReadInt32(), len = r.ReadInt32();
      for (int i = 0; i < baseCount + nl; i++) { var v = new float[len]; for (int k = 0; k < len; k++) v[k] = r.ReadSingle(); refs.Add(v); if (i >= baseCount) learned.Add(v); }
    }
    return refs.Count > 0;
  }

  // self-test hook (not used by the lock): describe one BGRA frame, null when no face
  public static float[] DescribeFrame(byte[] bgra) { LoadModels(); var d = Detect(bgra); return d == null ? null : Describe(bgra, d); }
  public static double[] DetectFrame(byte[] bgra) { LoadModels(); return Detect(bgra); }
}
