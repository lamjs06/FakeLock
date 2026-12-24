// Runs the Face ID engine (facecam.cs) in its own process for the Rust app.
//   FaceHelper.exe <data folder> <camera>          prints "state N" lines (numbers from FaceCam), ends on a result or when stdin closes
//   FaceHelper.exe <data folder> <camera> setup    small window with the camera picture that saves your face
using System; using System.Drawing; using System.IO; using System.Runtime.InteropServices; using System.Threading; using System.Windows.Forms;
static class FaceHelper {
  static string Ffmpeg() {
    string path = Environment.GetEnvironmentVariable("Path", EnvironmentVariableTarget.Machine) + ";" + Environment.GetEnvironmentVariable("Path", EnvironmentVariableTarget.User);
    foreach (var d in path.Split(';')) { try { var f = Path.Combine(Environment.ExpandEnvironmentVariables(d.Trim().Trim('"')), "ffmpeg.exe"); if (d.Trim().Length > 0 && File.Exists(f)) return f; } catch (ArgumentException) { } }
    return "ffmpeg";
  }
  [STAThread] static int Main(string[] a) {
    if (a.Length < 2) return 1;
    FaceCam.DataFile = Path.Combine(a[0], "face.dat"); FaceCam.ModelDir = Path.Combine(a[0], "models"); FaceCam.Device = a[1]; FaceCam.Ffmpeg = Ffmpeg();
    if (a.Length > 2 && a[2] == "enroll") return Enroll();
    if (a.Length > 2 && a[2] == "setup") { Application.EnableVisualStyles(); Application.Run(new Setup()); return 0; }
    if (!FaceCam.Enrolled) { Console.WriteLine("state 9"); return 2; }
    var end = new ManualResetEvent(false); new Thread(() => { int c; while ((c = Console.In.Read()) >= 0) if (c == 'l') Console.WriteLine(FaceCam.LearnLast() ? "learned this look" : "nothing to learn"); end.Set(); }) { IsBackground = true }.Start();
    FaceCam.Start(false); int last = -1;
    while (!end.WaitOne(40)) {
      int s = FaceCam.State; if (s != last) { last = s; Console.WriteLine("state " + s); Console.Out.Flush(); }
      if (s == FaceCam.Failed) Console.WriteLine("camera: " + FaceCam.Error); if (s == FaceCam.Matched || s == FaceCam.Failed) break;
    }
    FaceCam.Stop(); return 0;
  }
  // Setup drawn by the island: records of one size on stdout. State, directions done, looked straight, 0, then 270 x 270 BGRA:
  // the middle of the camera picture, mirrored. It ends when it is saved, when it fails, or when stdin closes.
  static int Enroll() {
    const int side = 270; int left = (FaceCam.Width - side) / 2; var rec = new byte[4 + side * side * 4]; var all = new byte[FaceCam.Width * FaceCam.Height * 4]; var o = Console.OpenStandardOutput();
    var end = new ManualResetEvent(false); new Thread(() => { while (Console.In.Read() >= 0) { } end.Set(); }) { IsBackground = true }.Start();
    FaceCam.Start(true); int seq = -1;
    try {
      while (!end.WaitOne(20)) {
        int s = FaceCam.State; bool stop = s == FaceCam.Saved || s == FaceCam.Failed; if (FaceCam.PreviewSeq == seq && !stop) continue;
        if (FaceCam.Preview != null) { seq = FaceCam.PreviewSeq; lock (FaceCam.PreviewLock) Buffer.BlockCopy(FaceCam.Preview, 0, all, 0, all.Length); for (int y = 0, d = 4; y < side; y++) for (int x = side - 1; x >= 0; x--, d += 4) { int f = (y * FaceCam.Width + left + x) * 4; rec[d] = all[f]; rec[d + 1] = all[f + 1]; rec[d + 2] = all[f + 2]; rec[d + 3] = 255; } }
        rec[0] = (byte)s; rec[1] = (byte)FaceCam.Dirs; rec[2] = (byte)(FaceCam.CenterDone != 0 ? 1 : 0); o.Write(rec, 0, rec.Length); o.Flush(); if (stop) break;
      }
    } catch (IOException) { }
    FaceCam.Stop(); return 0;
  }
  sealed class Setup : Form {
    readonly PictureBox pic = new PictureBox { Dock = DockStyle.Fill, SizeMode = PictureBoxSizeMode.Zoom, BackColor = Color.Black }; readonly Label txt = new Label { Dock = DockStyle.Bottom, Height = 64, TextAlign = ContentAlignment.MiddleCenter, ForeColor = Color.White, BackColor = Color.Black, Font = new Font("Segoe UI", 12), Text = "Look at the camera" };
    readonly System.Windows.Forms.Timer t = new System.Windows.Forms.Timer { Interval = 40 }; readonly DateTime t0 = DateTime.Now; int seq = -1;
    public Setup() {
      Text = "Set up Face ID"; ClientSize = new Size(640, 424); StartPosition = FormStartPosition.CenterScreen; Controls.Add(pic); Controls.Add(txt); t.Tick += Tick; Shown += (s, e) => { FaceCam.Start(true); t.Start(); }; FormClosed += (s, e) => FaceCam.Stop();
    }
    void Tick(object s, EventArgs e) {
      if (FaceCam.PreviewSeq != seq && FaceCam.Preview != null) { seq = FaceCam.PreviewSeq; var b = new Bitmap(FaceCam.Width, FaceCam.Height, System.Drawing.Imaging.PixelFormat.Format32bppRgb); var d = b.LockBits(new Rectangle(0, 0, b.Width, b.Height), System.Drawing.Imaging.ImageLockMode.WriteOnly, b.PixelFormat); lock (FaceCam.PreviewLock) Marshal.Copy(FaceCam.Preview, 0, d.Scan0, FaceCam.Width * FaceCam.Height * 4); b.UnlockBits(d); var o = pic.Image; pic.Image = b; if (o != null) o.Dispose(); }
      if (FaceCam.State == FaceCam.Saved) { t.Stop(); txt.Text = "Face ID is set up. You can close this window."; FaceCam.Stop(); }
      else if (FaceCam.State == FaceCam.Failed || (DateTime.Now - t0).TotalSeconds > 60) { t.Stop(); txt.Text = "Face ID was not saved. " + FaceCam.Error; FaceCam.Stop(); }
      else if (FaceCam.CenterDone != 0) txt.Text = "Move your head slowly up, right, down and left";
    }
  }
}
