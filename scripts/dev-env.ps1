# Optional session-local toolchain setup. No machine-wide environment changes.
$clipflowRoot = Split-Path -Parent $PSScriptRoot
$clipflowTools = Join-Path $clipflowRoot '.tools'
if (Test-Path -LiteralPath (Join-Path $clipflowTools 'strawberry\perl\bin\perl.exe')) {
    $env:PATH = "$clipflowTools\strawberry\perl\bin;$env:PATH"
    $env:PERL = Join-Path $clipflowTools 'strawberry\perl\bin\perl.exe'
}
if (Test-Path -LiteralPath (Join-Path $clipflowTools 'cargo\bin\cargo.exe')) {
    $env:CARGO_HOME = Join-Path $clipflowTools 'cargo'
    $env:RUSTUP_HOME = Join-Path $clipflowTools 'rustup'
    $env:PATH = "$env:CARGO_HOME\bin;$env:PATH"
}
$clipflowVswhere = 'C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe'
if (Test-Path -LiteralPath $clipflowVswhere) {
    $clipflowVs = & $clipflowVswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if ($clipflowVs) {
        $clipflowVc = Get-ChildItem -LiteralPath (Join-Path $clipflowVs 'VC\Tools\MSVC') -Directory | Sort-Object Name -Descending | Select-Object -First 1
        if ($clipflowVc) {
            $env:VCINSTALLDIR = "$clipflowVs\VC\"
            $env:VCToolsInstallDir = "$($clipflowVc.FullName)\"
            $env:VSCMD_ARG_TGT_ARCH = 'x64'
            $env:VSCMD_ARG_HOST_ARCH = 'x64'
            $env:PATH = "$($clipflowVc.FullName)\bin\Hostx64\x64;$env:PATH"
            $env:LIB = "$($clipflowVc.FullName)\lib\x64;$env:LIB"
            $env:INCLUDE = "$($clipflowVc.FullName)\include;$env:INCLUDE"
        }
    }
}
$clipflowSdk = Join-Path $clipflowTools 'microsoft.windows.sdk.cpp\c'
$clipflowSdkLib = Join-Path $clipflowTools 'microsoft.windows.sdk.cpp.x64\c'
if (Test-Path -LiteralPath $clipflowSdk) {
    $clipflowSdkVersion = Get-ChildItem -LiteralPath (Join-Path $clipflowSdk 'Include') -Directory | Sort-Object Name -Descending | Select-Object -First 1
    $env:PATH = "$clipflowSdk\bin\$($clipflowSdkVersion.Name)\x64;$env:PATH"
    $env:LIB = "$clipflowSdkLib\um\x64;$clipflowSdkLib\ucrt\x64;$env:LIB"
    $env:INCLUDE = "$($clipflowSdkVersion.FullName)\ucrt;$($clipflowSdkVersion.FullName)\shared;$($clipflowSdkVersion.FullName)\um;$($clipflowSdkVersion.FullName)\winrt;$env:INCLUDE"
    $env:WindowsSdkDir = "$clipflowSdk\"
    $env:WindowsSDKVersion = "$($clipflowSdkVersion.Name)\"
    $env:UCRTVersion = $clipflowSdkVersion.Name
    $env:UniversalCRTSdkDir = "$clipflowSdk\"
}
