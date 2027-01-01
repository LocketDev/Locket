# The only way to build or test Locket on this PC: one heavy job at a time, at low priority,
# and only when there is room for it. See AGENTS.md.
#   ./x.cmd status | test [filter] | snap [scene] [WxH] | demo | game | release | e2e | live | use <cmd> [args...]
param([Parameter(Position = 0)][string]$Task = 'status', [Parameter(Position = 1)][string]$Arg = '', [Parameter(Position = 2)][string]$Size = '', [Parameter(ValueFromRemainingArguments = $true)][string[]]$Rest = @())

$root = Split-Path $PSScriptRoot
$out = Join-Path $root 'target\x'
$jobs = 6          # of 16 threads, so the PC stays usable
# GB free needed to start: what it uses and $stopRam. Measured in use: after an edit up to 0.8 (release 1.8), from nothing 2.0 with one job (release 4.1 with six).
$release = $Task -eq 'release'
# Where cargo has kept what it built since Rust 1.101. What older ones left in `deps` is of no use to it.
$rune = 'build\rune\*\out\librune-*.rlib'
$warm = Test-Path (Join-Path $root "target\$(if ($release) { 'release' } else { 'debug' })\$rune")
# A new worktree takes Rune, already built, from another one with the same libraries and flags: seconds instead of 13 minutes.
$debug = Join-Path $root 'target\debug'
function Get-Libraries([string]$r) { ('Cargo.lock', 'Cargo.toml', 'tools\light.toml' | ForEach-Object { (Get-FileHash (Join-Path $r $_) -ErrorAction SilentlyContinue).Hash }) -join ' ' }
$donor = if (-not $warm -and $Task -in 'test', 'snap', 'demo', 'game', 'e2e', 'live', 'use') {
    $same = Get-Libraries $root
    git -C $root worktree list --porcelain | Where-Object { $_ -like 'worktree *' } | ForEach-Object { $_.Substring(9).Replace('/', '\') } |
        Where-Object { (Test-Path (Join-Path $_ "target\debug\$rune")) -and (Get-Libraries $_) -eq $same } | Select-Object -First 1
}
function Copy-Rune([string]$from) {
    $seed = Join-Path $root 'target\seed'
    if (Test-Path $seed) { Remove-Item $seed -Recurse -Force }
    # Cargo goes by the files' times, so they stay. Locket itself is built here.
    $built = "$from\target\debug\build"
    robocopy $built "$seed\build" /E /COPY:DAT /DCOPY:DAT /XF *.rlib *.rmeta /XD locket /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "robocopy $LASTEXITCODE" }
    # One file on disk for all worktrees: these are never changed in place, only replaced or deleted.
    foreach ($f in Get-ChildItem $built -Recurse -File -Include *.rlib, *.rmeta | Where-Object FullName -notlike "$built\locket\*") { $null = New-Item -ItemType HardLink -Path "$seed\build$($f.FullName.Substring($built.Length))" -Target $f.FullName -ErrorAction Stop }
    # What was here is a build that never got as far as Rune.
    if (Test-Path $debug) { Remove-Item $debug -Recurse -Force -ErrorAction Stop }
    Move-Item $seed $debug -ErrorAction Stop
}
if ($donor) { $warm = $true }
$minRam = if ($warm) { if ($release) { 3.2 } else { 1.4 } } else { if ($release) { 5 } else { 2.7 } }
$stopRam = 0.6     # GB free at which a running job is stopped
$minDisk = if ($warm) { 5 } else { 15 }      # GB free needed to start: after an edit a build writes under 1
$waitSec = 90      # how long to queue behind another agent

function Get-FreeRam { [math]::Round((New-Object Microsoft.VisualBasic.Devices.ComputerInfo).AvailablePhysicalMemory / 1GB, 1) }
Add-Type -AssemblyName Microsoft.VisualBasic
function Stop-Here([int]$code, [string]$why) { Write-Output "x: $why"; exit $code }

$ram = Get-FreeRam
$disk = [math]::Round((Get-PSDrive C).Free / 1GB)
$game = Get-Process 'League of Legends' -ErrorAction SilentlyContinue
$cargo = Get-Process cargo, rustc -ErrorAction SilentlyContinue
$app = Get-Process locket -ErrorAction SilentlyContinue
$ownerFile = Join-Path $out 'running.txt'

if ($Task -eq 'status') {
    Write-Output "RAM free: $ram GB (needs $minRam)   Disk free: $disk GB (needs $minDisk)"
    Write-Output "Game running: $([bool]$game)   Build running: $([bool]$cargo)   Locket open: $([bool]$app)"
    foreach ($d in 'debug', 'release') {
        $p = Join-Path $root "target\$d"
        if (Test-Path $p) { Write-Output "target\${d}: $([math]::Round((Get-ChildItem $p -Recurse -File -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum / 1GB, 1)) GB" }
    }
    exit 0
}

$useArgs = @()
if ($Arg) { $useArgs += $Arg }
if ($Size) { $useArgs += $Size }
if ($Rest) { $useArgs += $Rest }

# Interactive `use` calls talk to an already-running session without touching the build mutex.
if ($Task -eq 'use') {
    $sub = if ($useArgs.Count) { $useArgs[0] } else { 'help' }
    $debugExe = Get-Item (Join-Path $root 'target\debug\locket.exe') -ErrorAction SilentlyContinue
    $newestSrc = (Get-ChildItem (Join-Path $root 'src'), (Join-Path $root 'assets') -Recurse -File | Sort-Object LastWriteTime | Select-Object -Last 1).LastWriteTime
    $forceBuild = $useArgs -contains '--build'
    $opens = $sub -in 'start', 'sweep', 'film', 'chaos-sweep'
    if ($game -and $opens) { Stop-Here 75 'a League game is running. Do not start Locket now; carry on with work that needs no window' }
    # It waits for its turn like e2e: Windows knows all Lockets for tests by one name, so only one can be open.
    $needsBuild = $sub -eq 'chaos-sweep' -or ($opens -and ($forceBuild -or -not $debugExe -or $debugExe.LastWriteTime -lt $newestSrc))
    if (-not $needsBuild) {
        $fwd = @($useArgs | Where-Object { $_ -ne '--build' })
        & node (Join-Path $root 'tools\use\cli.ts') @fwd
        exit $LASTEXITCODE
    }
    $warm = Test-Path (Join-Path $root "target\debug\$rune")
    if (-not $warm -and $donor) { $warm = $true }
}

# Every debug build uses the same flags. Different ones make cargo keep another full copy of Rune.
# One job, so Rune's big crates never compile side by side: from nothing that's 13 minutes, so with room to spare it gets all six. After an edit six save 1 s.
if (-not $release -and ($warm -or $ram -lt 6)) { $jobs = 1 }
$dev = "--config tools/light.toml --offline --locked --features dev -j $jobs"
# Rust's own linker: Microsoft's needs half a GB more. Always set for debug builds: without it cargo builds Rune again.
if ($Task -ne 'release') { $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = 'rust-lld' }
$hidden = 'powershell -NoProfile -ExecutionPolicy Bypass -File tools\e2e\hidden.ps1'
# The real exe when it's up to date, else a quick build of the code as it is now.
$newest = (Get-ChildItem (Join-Path $root 'src'), (Join-Path $root 'assets') -Recurse -File | Sort-Object LastWriteTime | Select-Object -Last 1).LastWriteTime
$real = Get-Item (Join-Path $root 'target\release\locket.exe') -ErrorAction SilentlyContinue
$kind = if ($real -and $real.LastWriteTime -gt $newest) { 'release' } else { 'debug' }
$build = if ($kind -eq 'debug') { "cargo build $dev && " } else { '' }
$cmd = switch ($Task) {
    'test' { "cargo test $dev $Arg" }
    'snap' {
        if (-not $Arg) { $Arg = 'build' }
        if ($Arg -notmatch '^[a-z0-9-]+$') { Stop-Here 2 'a scene name has only letters, digits and dashes' }
        # The @() goes around all of it: PowerShell makes a list of one into plain text on its way out of an `if`.
        $sizes = @(if ($Size) { $Size -split '[\s+,]+' | Where-Object { $_ } })
        foreach ($s in $sizes) { if ($s -notmatch '^\d{3,4}x\d{3,4}$') { Stop-Here 2 'a size looks like 960x1000' } }
        if ($sizes.Count -le 1) {
            $one = if ($sizes.Count) { $sizes[0] } else { '' }
            $name = if ($one) { "$Arg-$one" } else { $Arg }
            "cargo run $dev -- --snap target\x\$name.png --scene $Arg --settle$(if ($one) { " --size $one" })"
        } else {
            $name = @($sizes | ForEach-Object { "$Arg-$_" })
            $runs = $sizes | ForEach-Object { "target\debug\locket.exe --snap target\x\$Arg-$_.png --scene $Arg --settle --size $_" }
            "cargo build $dev && " + ($runs -join ' && ')
        }
    }
    'demo' { "cargo build $dev" }   # then started by itself, below
    'live' { "cargo test $dev live -- --ignored --nocapture" }
    'release' { "cargo build --release --offline --locked -j $jobs" }
    'use' { "cargo build $dev" }
    # On a hidden desktop with a copy of the exe: nothing pops up, and an open Locket isn't touched.
    { $_ -in 'e2e', 'game' } { "$build$hidden node tools\e2e\$(if ($Task -eq 'game') { 'game' } else { 'run' }).ts target\$kind\locket.exe" }
    default { Stop-Here 2 "unknown task '$Task'. Use status, test, snap, demo, game, release, e2e, live or use" }
}
if ($Task -ne 'use' -and $Arg -and $Arg -notmatch '^[\w:-]+$') { Stop-Here 2 'that filter has characters that are not allowed' }

if ($game) { Stop-Here 75 'a League game is running. Do not build now; carry on with work that needs no build. If the user asked for this build, leave a background watcher that runs it when the game ends; do not ask them to say go' }
if ($app -and $Task -eq 'release') { Stop-Here 75 'Locket is open and this would replace it. If the user asked for this build, quit it through the event Local\locket-quit (rule 4 in AGENTS.md); never kill it' }

$mutex = New-Object System.Threading.Mutex($false, 'Local\locket-build')
try { $mine = $mutex.WaitOne($waitSec * 1000) } catch [System.Threading.AbandonedMutexException] { $mine = $true }
if (-not $mine) { Stop-Here 75 "busy: $(Get-Content $ownerFile -ErrorAction SilentlyContinue). Do something else and try again later" }
try {
    if (Get-Process cargo, rustc -ErrorAction SilentlyContinue) { Stop-Here 75 'a cargo build is already running outside x.cmd. Wait for it' }
    # The mutex wait can take 90 s: re-sample what could have started meanwhile, like $ram below.
    $game = Get-Process 'League of Legends' -ErrorAction SilentlyContinue
    if ($game) { Stop-Here 75 'a League game started while this waited for the build queue. Do not build now; carry on with work that needs no build. If the user asked for this build, leave a background watcher that runs it when the game ends; do not ask them to say go' }
    $app = Get-Process locket -ErrorAction SilentlyContinue
    if ($app -and $Task -eq 'release') { Stop-Here 75 'Locket opened while this waited and this would replace it. If the user asked for this build, quit it through the event Local\locket-quit (rule 4 in AGENTS.md); never kill it' }
    $ram = Get-FreeRam
    if ($ram -lt $minRam) { Stop-Here 75 "only $ram GB RAM free, needs $minRam. Do not retry in a loop" }
    if ($disk -lt $minDisk) {
        # Compiler caches no build has used for three days. The next one there compiles Locket again, not Rune.
        foreach ($w in git -C $root worktree list --porcelain | Where-Object { $_ -like 'worktree *' }) {
            $old = Join-Path $w.Substring(9) 'target\debug\incremental'
            if (-not (Test-Path $old) -or (Get-ChildItem $old -Recurse -Depth 1 | Where-Object LastWriteTime -gt (Get-Date).AddDays(-3))) { continue }
            Remove-Item -LiteralPath $old -Recurse -Force -ErrorAction SilentlyContinue; Write-Output "x: cleared $old"
        }
        $disk = [math]::Round((Get-PSDrive C).Free / 1GB)
    }
    if ($disk -lt $minDisk) { Stop-Here 75 "only $disk GB disk free, needs $minDisk. Tell the user" }

    New-Item -ItemType Directory -Force $out | Out-Null
    if ($donor) {
        try { Copy-Rune $donor; Write-Output "x: took Rune from $donor" }
        catch {
            Write-Output "x: could not take Rune from ${donor}: $_"
            if ($ram -lt 2.7) { Stop-Here 75 "only $ram GB RAM free, needs 2.7 to build it here. Do not retry in a loop" }
        }
    }
    Set-Content $ownerFile "$Task since $(Get-Date -Format HH:mm:ss)"
    $log = Join-Path $out "$Task.log"
    (Get-Process -Id $PID).PriorityClass = 'BelowNormal'   # cargo and rustc inherit it
    # They inherit this too: when memory gets tight, Windows takes it from the build before the user's apps. Not in e2e, which measures the app.
    if ($Task -ne 'e2e') {
        Add-Type -Namespace X -Name Mem -MemberDefinition '[DllImport("kernel32.dll")] public static extern bool SetProcessInformation(IntPtr h, int c, ref uint v, int n);'
        $level = [uint32]2; $null = [X.Mem]::SetProcessInformation((Get-Process -Id $PID).Handle, 0, [ref]$level, 4)
    }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process cmd.exe -ArgumentList "/d /c $cmd > `"$log`" 2>&1" -WorkingDirectory $root -NoNewWindow -PassThru
    $null = $p.Handle   # keeps ExitCode readable
    $low = $ram
    while (-not $p.WaitForExit(1000)) {
        $now = Get-FreeRam
        if ($now -lt $low) { $low = $now }
        if ($now -lt $stopRam) {
            taskkill /T /F /PID $p.Id | Out-Null
            Stop-Here 76 "stopped: only $now GB RAM was left. Tell the user; do not retry"
        }
    }
    $code = $p.ExitCode
    Get-Content $log | Where-Object { $_ -match '^(error|warning)|^\s+-->|panicked|FAILED|test result|^PASS|^FAIL|ALL PASS|^picture|cpu s|cpu seconds' } | Select-Object -First 60
    if ($code -ne 0) {
        Write-Output '--- end of log'; Get-Content $log -Tail 15
        $full = Get-Content $log -Raw -ErrorAction SilentlyContinue
        if ($Task -eq 'test' -and $full -match 'error\[E\d+\]|error: could not compile') { Write-Output "x: test did not compile. If the error is in a file you didn't change, leave it alone and report it; do not retry or sleep." }
    }
    if ($Task -eq 'snap' -and $code -eq 0) { foreach ($n in @($name)) { Write-Output "image: $out\$n.png" } }
    if ($Task -eq 'demo' -and $code -eq 0) { Start-Process (Join-Path $root 'target\debug\locket.exe') -ArgumentList '--demo' }
    if ($Task -eq 'use' -and $code -eq 0) {
        $fwd = @($useArgs | Where-Object { $_ -ne '--build' })
        & node (Join-Path $root 'tools\use\cli.ts') @fwd
        exit $LASTEXITCODE
    }
    Write-Output "x: $Task $(if ($code) { 'FAILED' } else { 'ok' }) in $([int]$clock.Elapsed.TotalSeconds) s, lowest free RAM $low GB, log target\x\$Task.log"
    exit $code
}
finally {
    Remove-Item $ownerFile -ErrorAction SilentlyContinue
    $mutex.ReleaseMutex()
}
