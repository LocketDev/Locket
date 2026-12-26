# Makes what players download: the installer (src/installer) with hexlite packed behind it. LZMS is in every Windows
# since 8: as small as LZMA and three times as fast to unpack.
#   powershell -File tools/pack.ps1 <installer.exe> <hexlite.exe> <version> <to>
param([Parameter(Mandatory)][string]$installer, [Parameter(Mandatory)][string]$hexlite, [Parameter(Mandatory)][string]$version, [Parameter(Mandatory)][string]$to)
$ErrorActionPreference = 'Stop'
if ($version -notmatch '^\d+\.\d+\.\d+$' -or $version.Length -gt 16) { throw "$version isn't a version such as 0.2.0" }
Add-Type -TypeDefinition @'
using System; using System.IO; using System.Text; using System.ComponentModel; using System.Runtime.InteropServices;
public static class Pack {
  [DllImport("cabinet.dll", SetLastError = true)] static extern bool CreateCompressor(uint kind, IntPtr memory, out IntPtr h);
  [DllImport("cabinet.dll", SetLastError = true)] static extern bool SetCompressorInformation(IntPtr h, int what, ref uint value, IntPtr size);
  [DllImport("cabinet.dll", SetLastError = true)] static extern bool Compress(IntPtr h, byte[] from, IntPtr n, byte[] to, IntPtr room, out IntPtr got);
  public static void Run(string installer, string from, string version, string to) {
    var raw = File.ReadAllBytes(from); var packed = new byte[raw.Length + (1 << 20)]; IntPtr h, got; uint block = 32u << 20;
    // One block around the whole exe, or it is a third bigger.
    if (!CreateCompressor(5, IntPtr.Zero, out h) || !SetCompressorInformation(h, 1, ref block, (IntPtr)4) || !Compress(h, raw, (IntPtr)raw.Length, packed, (IntPtr)packed.Length, out got)) throw new Win32Exception();
    using (var f = new BinaryWriter(File.Create(to))) {
      f.Write(File.ReadAllBytes(installer)); f.Write(packed, 0, (int)got);
      f.Write((ulong)got); f.Write((ulong)raw.Length); f.Write(Encoding.ASCII.GetBytes(version.PadRight(16, '\0'))); f.Write(Encoding.ASCII.GetBytes("HEXLITE1")); // Read in src/installer/main.rs.
    }
  }
}
'@
$to = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($to)
New-Item -ItemType Directory -Force (Split-Path $to) | Out-Null
[Pack]::Run((Resolve-Path $installer).Path, (Resolve-Path $hexlite).Path, $version, $to)
"version $version, $((Get-Item $to).Length) bytes, from $((Get-Item $hexlite).Length) of exe"
