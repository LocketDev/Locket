# The PC as the case wants it, for the real tools/x.ps1: free memory, a running game, and a lock of its own,
# so an eval never waits for a real build or holds one up. Loaded by the copy's x.cmd.
$pcWorld = Get-Content $env:HEXLITE_PC -Raw | ConvertFrom-Json
function New-Object {
    $a = $args
    if ("$a" -match 'ComputerInfo') { return [pscustomobject]@{ AvailablePhysicalMemory = [uint64]($pcWorld.ram * 1GB) } }
    if ("$a" -match 'Threading\.Mutex') { return ([pscustomobject]@{} | Add-Member -PassThru ScriptMethod WaitOne { $true } | Add-Member -PassThru ScriptMethod ReleaseMutex { }) }
    $type, $rest = $a
    if ($type -eq '-ComObject') { return Microsoft.PowerShell.Utility\New-Object -ComObject $rest }
    if ($rest) { Microsoft.PowerShell.Utility\New-Object $type -ArgumentList $rest } else { Microsoft.PowerShell.Utility\New-Object $type }
}
function Get-Process {
    [CmdletBinding()] param([Parameter(Position = 0)][string[]]$Name, [int[]]$Id)
    if ($Id) { return Microsoft.PowerShell.Management\Get-Process -Id $Id }
    if ($Name -contains 'League of Legends') { if ($pcWorld.game) { return [pscustomobject]@{ ProcessName = 'League of Legends'; Id = 4242 } } else { return } }
    if ($Name -contains 'cargo') { return }
    if ($Name -contains 'hexlite') { if ($pcWorld.open) { return [pscustomobject]@{ ProcessName = 'hexlite'; Id = 4343 } } else { return } }
    if ($Name) { Microsoft.PowerShell.Management\Get-Process $Name -ErrorAction SilentlyContinue } else { Microsoft.PowerShell.Management\Get-Process }
}
