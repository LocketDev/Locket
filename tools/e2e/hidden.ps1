# Runs a command on a desktop of its own that nobody sees: no window pops up, nothing takes the keyboard.
# Everything it starts ends with it. powershell -File hidden.ps1 node tools\e2e\run.js <exe>
# After five minutes it's stopped, or after LOCKET_HIDDEN_MS.
$ms = 300000
if ($env:LOCKET_HIDDEN_MS) { if ($env:LOCKET_HIDDEN_MS -notmatch '^\d{4,7}$' -or [int]$env:LOCKET_HIDDEN_MS -gt 7200000) { Write-Output 'LOCKET_HIDDEN_MS goes from 1000 to 7200000'; exit 2 }; $ms = [int]$env:LOCKET_HIDDEN_MS }
$line = ($args | ForEach-Object { if ($_ -match '\s') { "`"$_`"" } else { $_ } }) -join ' '
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public class Hidden {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Start { public int cb; public string r, desktop, title; public int x, y, w, h, cx, cy, fill, flags; public short show, r2; public IntPtr r3, stdin, stdout, stderr; }
  [StructLayout(LayoutKind.Sequential)] struct Info { public IntPtr process, thread; public int pid, tid; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateDesktopW(string name, IntPtr a, IntPtr b, int flags, uint access, IntPtr s);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateProcessW(string app, System.Text.StringBuilder line, IntPtr a, IntPtr b, bool inherit, uint flags, IntPtr env, string dir, ref Start s, out Info i);
  [DllImport("kernel32.dll")] static extern IntPtr CreateJobObjectW(IntPtr a, IntPtr n);
  [DllImport("kernel32.dll")] static extern bool SetInformationJobObject(IntPtr job, int kind, byte[] info, int size);
  [DllImport("kernel32.dll")] static extern bool AssignProcessToJobObject(IntPtr job, IntPtr process);
  [DllImport("kernel32.dll")] static extern uint ResumeThread(IntPtr t);
  [DllImport("kernel32.dll")] static extern uint WaitForSingleObject(IntPtr h, uint ms);
  [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr h, out int code);
  [DllImport("kernel32.dll")] static extern bool TerminateJobObject(IntPtr job, uint code);
  [DllImport("kernel32.dll")] static extern IntPtr GetStdHandle(int n);
  [DllImport("kernel32.dll")] static extern bool SetHandleInformation(IntPtr h, int mask, int flags);
  public static int Run(string line, string dir, uint ms) {
    if (CreateDesktopW("locket-test", IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero) == IntPtr.Zero) return 90;
    var job = CreateJobObjectW(IntPtr.Zero, IntPtr.Zero); var limits = new byte[IntPtr.Size == 8 ? 144 : 112];
    BitConverter.GetBytes(0x2000).CopyTo(limits, 16); // End with the job.
    if (!SetInformationJobObject(job, 9, limits, limits.Length)) return 91;
    var s = new Start { desktop = "winsta0\\locket-test", flags = 0x100, stdin = GetStdHandle(-10), stdout = GetStdHandle(-11), stderr = GetStdHandle(-12) };
    s.cb = Marshal.SizeOf(s); foreach (var h in new[] { s.stdin, s.stdout, s.stderr }) SetHandleInformation(h, 1, 1);
    Info i; if (!CreateProcessW(null, new System.Text.StringBuilder(line), IntPtr.Zero, IntPtr.Zero, true, 0x08000004, IntPtr.Zero, dir, ref s, out i)) return 92;
    if (!AssignProcessToJobObject(job, i.process)) { TerminateJobObject(job, 1); return 93; }
    ResumeThread(i.thread); int code = 94;
    if (WaitForSingleObject(i.process, ms) == 0) GetExitCodeProcess(i.process, out code);
    TerminateJobObject(job, 1); return code;
  }
}
'@
exit [Hidden]::Run($line, (Get-Location).Path, $ms)
