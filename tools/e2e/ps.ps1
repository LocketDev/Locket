# The test's Locket processes that are running: for every line in, one line of JSON out. See kit.js.
[Console]::Out.WriteLine('"ready"')
while ($null -ne [Console]::In.ReadLine()) {
    $all = foreach ($w in Get-CimInstance Win32_Process -Filter "name='locket-test.exe'" -ErrorAction SilentlyContinue) {
        $p = Get-Process -Id $w.ProcessId -ErrorAction SilentlyContinue
        if (-not $p) { continue }   # it closed in between
        @{ id = $w.ProcessId; mode = "$($w.CommandLine)".Split(' ')[-1]; cpu = $p.CPU; mb = [math]::Round($p.PrivateMemorySize64 / 1MB, 1); ws = [math]::Round($p.WorkingSet64 / 1MB, 1); threads = $p.Threads.Count } | ConvertTo-Json -Compress
    }
    [Console]::Out.WriteLine('[' + ($all -join ',') + ']')
}
