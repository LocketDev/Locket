# Processor time from counted cycles: a process id a line in, seconds out. Windows' own number counts whole ticks of
# 15.6 ms, and a program that works in short bursts gets up to twice what it used.
Add-Type -Namespace K -Name C -MemberDefinition @'
[DllImport("kernel32.dll")] public static extern IntPtr OpenProcess(uint access, bool inherit, uint id);
[DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr h);
[DllImport("kernel32.dll")] public static extern bool QueryProcessCycleTime(IntPtr h, out ulong cycles);
[DllImport("kernel32.dll")] public static extern bool QueryThreadCycleTime(IntPtr h, out ulong cycles);
[DllImport("kernel32.dll")] public static extern IntPtr GetCurrentThread();
public static ulong Of(uint id) { ulong c = 0; IntPtr h = OpenProcess(0x1000, false, id); if (h != IntPtr.Zero) { QueryProcessCycleTime(h, out c); CloseHandle(h); } return c; }
static double Spin() { ulong a, b; QueryThreadCycleTime(GetCurrentThread(), out a); var w = System.Diagnostics.Stopwatch.StartNew(); while (w.ElapsedMilliseconds < 50) { } QueryThreadCycleTime(GetCurrentThread(), out b); return (b - a) / w.Elapsed.TotalSeconds; }
public static double Rate() { double best = 0; for (int i = 0; i < 10; i++) best = Math.Max(best, Spin()); return best; }
'@
$rate = [K.C]::Rate()
[Console]::Out.WriteLine('ready')
while ($null -ne ($id = [Console]::In.ReadLine())) { [Console]::Out.WriteLine(([K.C]::Of([uint32]$id) / $rate).ToString([Globalization.CultureInfo]::InvariantCulture)) }
