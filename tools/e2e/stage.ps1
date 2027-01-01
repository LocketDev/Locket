# A stand-in for League's game on the hidden desktop, and the eyes of the tests there. Reads a line at a time:
# open W H | front | title [Tab] | shot <file.png> [background.png] | click X Y | type TEXT | key CODE | order. Answers each with one line.
# Or find NAME: the middle of that button in Locket's window, where click takes it, or null while it isn't there.
# And for the installer's window: say (its title, its main button and its switch, or null) | press ID (1 is the main button, 2 closes, 3 is the switch).
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing, UIAutomationClient, UIAutomationTypes, WindowsBase -TypeDefinition @'
using System; using System.Collections.Generic; using System.Drawing; using System.Drawing.Imaging; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public class Stage {
  delegate IntPtr Proc(IntPtr h, uint m, IntPtr w, IntPtr l); delegate bool Each(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Class { public uint style; public Proc proc; public int a, b; public IntPtr inst, icon, cur, bg; public string menu, name; }
  [StructLayout(LayoutKind.Sequential)] struct Msg { public IntPtr h; public uint m; public IntPtr w, l; public uint t; public int x, y, z; }
  struct Box { public int l, t, r, b; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern ushort RegisterClassW(ref Class c);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowExW(uint ex, string c, string t, uint s, int x, int y, int w, int h, IntPtr p, IntPtr m, IntPtr i, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr DefWindowProcW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool SetWindowTextW(IntPtr h, string t);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder b, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder b, int n);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Box b);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr h, int id);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, StringBuilder l);
  [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr c);
  [DllImport("user32.dll")] static extern int PeekMessageW(out Msg m, IntPtr h, uint a, uint b, uint r);
  [DllImport("user32.dll")] static extern IntPtr DispatchMessageW(ref Msg m);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint f);
  struct Spot { public int x, y; }
  [DllImport("user32.dll")] static extern bool ScreenToClient(IntPtr h, ref Spot p);
  /// Asked of Windows, as a screen reader does.
  static string Find(string name) {
    foreach (var w in All()) if (w.Value == "RuneWindow") {
      var e = System.Windows.Automation.AutomationElement.FromHandle(w.Key).FindFirst(System.Windows.Automation.TreeScope.Descendants, new System.Windows.Automation.AndCondition(
        new System.Windows.Automation.PropertyCondition(System.Windows.Automation.AutomationElement.ControlTypeProperty, System.Windows.Automation.ControlType.Button), new System.Windows.Automation.PropertyCondition(System.Windows.Automation.AutomationElement.NameProperty, name)));
      if (e == null) return "null";
      var r = e.Current.BoundingRectangle; if (r.IsEmpty) return "null";
      var p = new Spot { x = (int)(r.X + r.Width / 2), y = (int)(r.Y + r.Height / 2) }; ScreenToClient(w.Key, ref p); return "[" + p.x + "," + p.y + "]";
    }
    return "null";
  }
  static Proc keep; static IntPtr game; static int W = 1920, H = 1080;
  static string Name(IntPtr h) { var b = new StringBuilder(99); GetClassNameW(h, b, 99); return b.ToString(); }
  /// Locket's visible windows and the stand-in, the one on top first.
  static List<KeyValuePair<IntPtr, string>> All() {
    var all = new List<KeyValuePair<IntPtr, string>>();
    EnumWindows((h, l) => { var n = Name(h); if (IsWindowVisible(h) && (h == game || n == "RuneWindow" || n.StartsWith("locket", StringComparison.OrdinalIgnoreCase))) all.Add(new KeyValuePair<IntPtr, string>(h, h == game ? "game" : n)); return true; }, IntPtr.Zero);
    return all;
  }
  static IntPtr Installer() { foreach (var w in All()) if (w.Value == "locket-installer") return w.Key; return IntPtr.Zero; }
  /// What another program's window or button is called: only the message gets that, GetWindowText doesn't.
  static string Said(IntPtr h) { var b = new StringBuilder(300); if (h != IntPtr.Zero && IsWindowVisible(h)) SendMessageW(h, 0x0D, (IntPtr)300, b); return "\"" + b + "\""; }
  /// Which pixels are in a row of `least` at least as bright as a plate, which the film on the loading screen isn't, over gaps as small as a letter's shadow.
  static bool[] Runs(byte[] a, int along, int lines, int step, int next, int least) {
    var on = new bool[a.Length];
    for (int l = 0; l < lines; l++) for (int i = 0, from = -1, last = -9; i <= along; i++) {
      bool lit = i < along && a[l * next + i * step] > 12;
      if (from >= 0 && (i == along || lit && i - last > 6)) { if (last - from + 1 >= least) for (int k = from; k <= last; k++) on[l * next + k * step] = true; from = -1; }
      if (lit) { if (from < 0) from = i; last = i; }
    }
    return on;
  }
  static string Shot(string file, string back) {
    var said = new List<string>();
    using (var all = new Bitmap(W, H)) using (var g = Graphics.FromImage(all)) {
      g.Clear(Color.FromArgb(38, 52, 44));
      if (back != null) using (var b = Image.FromFile(back)) g.DrawImage(b, 0, 0, W, H);
      var list = All(); list.Reverse();
      foreach (var w in list) {
        // What's under the game can't be seen.
        if (w.Value == "game") { g.Clear(Color.FromArgb(38, 52, 44)); if (back != null) using (var b = Image.FromFile(back)) g.DrawImage(b, 0, 0, W, H); continue; }
        Box r; GetWindowRect(w.Key, out r); int x = r.r - r.l, y = r.b - r.t; if (x < 1 || y < 1) continue;
        using (var one = new Bitmap(x, y, PixelFormat.Format32bppPArgb)) {
          using (var o = Graphics.FromImage(one)) { var dc = o.GetHdc(); PrintWindow(w.Key, dc, 2); o.ReleaseHdc(dc); }
          var bits = one.LockBits(new Rectangle(0, 0, x, y), ImageLockMode.ReadWrite, PixelFormat.Format32bppPArgb); var p = new byte[x * y * 4]; Marshal.Copy(bits.Scan0, p, 0, p.Length); int lit = 0;
          // Printed on black, so how bright it is stands in for how solid. But a plate is as dark as it's solid: anything wide and high.
          Func<int, byte> glow = i => Math.Max(p[i * 4], Math.Max(p[i * 4 + 1], p[i * 4 + 2])); var a = new byte[x * y]; for (int i = 0; i < a.Length; i++) { a[i] = glow(i); if (a[i] > 24) lit++; }
          var wide = Runs(a, x, y, 1, x, 20); var high = Runs(a, y, x, x, 1, 14);
          // A letter's stem with its shadow can fill a column of a plate: what has plate close by on both sides is plate too.
          Func<int, int, bool> plate = (i, to) => { for (int k = 0; k <= 5; k++) { int c = i % x + k * to; if (c >= 0 && c < x && wide[i + k * to] && high[i + k * to]) return true; } return false; };
          for (int i = 0; i < a.Length; i++) p[i * 4 + 3] = w.Value == "RuneWindow" || w.Value == "locket-installer" ? (byte)255 : plate(i, -1) && plate(i, 1) ? Math.Max(a[i], (byte)238) : a[i];
          Marshal.Copy(p, 0, bits.Scan0, p.Length); one.UnlockBits(bits); g.DrawImage(one, new Rectangle(r.l, r.t, x, y));
          said.Add("{\"what\":\"" + w.Value + "\",\"x\":" + r.l + ",\"y\":" + r.t + ",\"w\":" + x + ",\"h\":" + y + ",\"lit\":" + lit + "}");
        }
      }
      all.Save(file, ImageFormat.Png);
    }
    return "[" + string.Join(",", said) + "]";
  }
  static string Do(string[] c) {
    switch (c[0]) {
      case "open": W = int.Parse(c[1]); H = int.Parse(c[2]); if (game != IntPtr.Zero) { SetWindowPos(game, IntPtr.Zero, 0, 0, W, H, 0x14); return "\"ok\""; } game = CreateWindowExW(0, "RiotWindowClass", "", 0x90000000, 0, 0, W, H, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); return game != IntPtr.Zero ? "\"ok\"" : "\"failed\"";
      case "front": foreach (var after in new[] { -1, -2 }) SetWindowPos(game, (IntPtr)after, 0, 0, 0, 0, 0x13); return "\"ok\"";
      case "title": SetWindowTextW(game, c.Length > 1 ? c[1] : ""); return "\"ok\"";
      case "shot": return Shot(c[1], c.Length > 2 ? c[2] : null);
      case "order": return "[" + string.Join(",", All().ConvertAll(w => "\"" + w.Value + "\"")) + "]";
      case "find": return Find(c[1]);
      case "click": foreach (var w in All()) if (w.Value == "RuneWindow") { var at = (IntPtr)(int.Parse(c[2]) << 16 | int.Parse(c[1])); PostMessageW(w.Key, 0x200, IntPtr.Zero, at); Thread.Sleep(80); PostMessageW(w.Key, 0x201, (IntPtr)1, at); Thread.Sleep(80); PostMessageW(w.Key, 0x202, IntPtr.Zero, at); return "\"ok\""; } return "\"no window\"";
      case "type": case "key": foreach (var w in All()) if (w.Value == "RuneWindow") { if (c[0] == "key") { var k = (IntPtr)int.Parse(c[1]); PostMessageW(w.Key, 0x100, k, (IntPtr)1); PostMessageW(w.Key, 0x101, k, (IntPtr)0xC0000001L); } else foreach (var x in c[1]) PostMessageW(w.Key, 0x102, (IntPtr)x, (IntPtr)1); return "\"ok\""; } return "\"no window\"";
      case "say": { var w = Installer(); return w == IntPtr.Zero ? "null" : "[" + Said(w) + "," + Said(GetDlgItem(w, 1)) + "," + Said(GetDlgItem(w, 3)) + "]"; }
      // Up right after down: the real mouse is elsewhere, and once Windows says so in between, the button counts as left and the press is lost.
      case "press": { var b = GetDlgItem(Installer(), int.Parse(c[1])); if (b == IntPtr.Zero) return "\"no button\""; var at = (IntPtr)(8 << 16 | 8); PostMessageW(b, 0x201, (IntPtr)1, at); PostMessageW(b, 0x202, IntPtr.Zero, at); return "\"ok\""; }
      default: return "\"what?\"";
    }
  }
  public static void Run() {
    SetProcessDpiAwarenessContext((IntPtr)(-4)); keep = (h, m, w, l) => DefWindowProcW(h, m, w, l); var c = new Class { proc = keep, name = "RiotWindowClass" }; RegisterClassW(ref c);
    var lines = new Queue<string>(); var end = false;
    new Thread(() => { string s; while ((s = Console.In.ReadLine()) != null) lock (lines) lines.Enqueue(s); end = true; }) { IsBackground = true }.Start();
    Console.WriteLine("\"ready\"");
    while (!end) {
      Msg m; while (PeekMessageW(out m, IntPtr.Zero, 0, 0, 1) != 0) DispatchMessageW(ref m);
      string s = null; lock (lines) if (lines.Count > 0) s = lines.Dequeue();
      if (s == null) { Thread.Sleep(20); continue; }
      string said; try { said = Do(s.Split('|')); } catch (Exception e) { said = "{\"error\":\"" + e.Message.Replace("\\", "/").Replace("\"", "'").Replace("\r\n", " ") + "\"}"; }
      Console.WriteLine(said);
    }
  }
}
'@
[Stage]::Run()
