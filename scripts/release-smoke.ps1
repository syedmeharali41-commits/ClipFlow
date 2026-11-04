param([string]$Executable = '.artifacts\package-target\release\clipflow.exe', [string]$QaDirectory = '.artifacts\release-smoke')
$ErrorActionPreference = 'Stop'
$clipflowWorkspace = (Resolve-Path '.').Path
$clipflowRelease = (Resolve-Path -LiteralPath $Executable).Path
$clipflowQaRoot = [IO.Path]::GetFullPath((Join-Path $clipflowWorkspace $QaDirectory))
if (-not $clipflowQaRoot.StartsWith((Join-Path $clipflowWorkspace '.artifacts\'), [StringComparison]::OrdinalIgnoreCase)) { throw 'Release QA must stay inside .artifacts' }
New-Item -ItemType Directory -Force -Path $clipflowQaRoot | Out-Null
# The release binary intentionally ignores CLIPFLOW_DATA_DIR. Override only this
# process's inherited LOCALAPPDATA, never the user's persistent environment.
$env:LOCALAPPDATA = Join-Path $clipflowQaRoot 'localAppData'
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $clipflowQaRoot 'webview-profile'
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9229'
$env:CLIPFLOW_RELEASE_QA_ROOT = $clipflowQaRoot
$clipflowClock = [Diagnostics.Stopwatch]::StartNew()
$clipflowProcess = Start-Process -FilePath $clipflowRelease -ArgumentList '--show' -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $clipflowQaRoot 'app.log') -RedirectStandardError (Join-Path $clipflowQaRoot 'app-error.log')
while ($clipflowClock.ElapsedMilliseconds -lt 15000) {
    $clipflowProcess.Refresh()
    if ($clipflowProcess.HasExited) { throw 'Release exited during startup' }
    if ($clipflowProcess.MainWindowHandle -ne 0) { break }
    Start-Sleep -Milliseconds 10
}
$clipflowWindowMs = $clipflowClock.Elapsed.TotalMilliseconds
$clipflowInfo = @{pid=$clipflowProcess.Id; executable=$clipflowRelease; processStartedUnixMs=([DateTimeOffset]$clipflowProcess.StartTime.ToUniversalTime()).ToUnixTimeMilliseconds(); visibleWindowMs=$clipflowWindowMs; caveat='Fresh isolated WebView profile; OS caches not flushed; window visibility is not rendered UI readiness'}
$clipflowInfo | ConvertTo-Json | Set-Content (Join-Path $clipflowQaRoot 'launch.json')
node scripts/release-render-smoke.mjs
if ($LASTEXITCODE -ne 0) { throw 'Release rendered smoke failed' }
# Allow startup activity to settle without trimming any working set.
Start-Sleep -Seconds 8
$clipflowAll = Get-CimInstance Win32_Process
$clipflowIds = [Collections.Generic.HashSet[int]]::new()
[void]$clipflowIds.Add($clipflowProcess.Id)
do {
    $clipflowAdded = $false
    foreach ($clipflowChild in $clipflowAll) {
        if ($clipflowIds.Contains([int]$clipflowChild.ParentProcessId) -and $clipflowIds.Add([int]$clipflowChild.ProcessId)) { $clipflowAdded = $true }
    }
} while ($clipflowAdded)
$clipflowMemory = @(Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $clipflowIds.Contains([int]$_.IDProcess) } | ForEach-Object { @{pid=[int]$_.IDProcess; name=$_.Name; privateWorkingSetBytes=[long]$_.WorkingSetPrivate; workingSetBytes=[long]$_.WorkingSet} })
$clipflowResult = @{ launch=$clipflowInfo; memory=$clipflowMemory; totalPrivateWorkingSetBytes=($clipflowMemory | Measure-Object privateWorkingSetBytes -Sum).Sum; totalWorkingSetBytes=($clipflowMemory | Measure-Object workingSetBytes -Sum).Sum; method='All descendant processes including WebView2; untrimmed; two precreated windows; about 8 seconds idle after rendered readiness'}
$clipflowResult | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $clipflowQaRoot 'results.json')
$clipflowResult | ConvertTo-Json -Depth 5
