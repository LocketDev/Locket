# Launches hidden.ps1 cleanly detached on Windows so `./x.cmd use start` returns immediately.
$root = Split-Path (Split-Path $PSScriptRoot)
$hidden = Join-Path $root 'tools\e2e\hidden.ps1'
$psArgs = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $hidden) + $args
$p = Start-Process powershell -ArgumentList $psArgs -WorkingDirectory $root -WindowStyle Hidden -PassThru
Write-Output $p.Id
