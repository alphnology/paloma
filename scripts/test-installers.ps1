#Requires -Version 5.1
# No Pester dependency: fixture transports exercise the real installer and filesystem.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$app = 'paloma'
$installer = Join-Path $PSScriptRoot 'install.ps1'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName())
[void][IO.Directory]::CreateDirectory($root)
$oldEnv = @{}
foreach ($name in @('OS', 'LOCALAPPDATA', 'PROCESSOR_ARCHITEW6432', 'PROCESSOR_ARCHITECTURE')) {
    $oldEnv[$name] = [Environment]::GetEnvironmentVariable($name)
}
$beforePath = $env:Path
$beforeTls = [Net.ServicePointManager]::SecurityProtocol
$global:InstallerTestState = @{ Requests = @(); LatestTag = 'v1.2.3'; FailDownload = $false }
function Invoke-RestMethod {
    param($Uri, $TimeoutSec, $Headers)
    if ($Uri -cne "https://api.github.com/repos/alphnology/$app/releases/latest") { throw "Unexpected API URL: $Uri" }
    $global:InstallerTestState.Requests += $Uri
    if ($global:InstallerTestState.FailDownload) { throw 'Fixture HTTP error' }
    return @{ tag_name = $global:InstallerTestState.LatestTag }
}
function Invoke-WebRequest {
    param([switch]$UseBasicParsing, $Uri, $OutFile, $TimeoutSec)
    $global:InstallerTestState.Requests += $Uri
    if ($global:InstallerTestState.FailDownload) { throw 'Fixture HTTP error' }
    $prefix = "https://github.com/alphnology/$app/releases/download/v1.2.3/"
    if (-not $Uri.StartsWith($prefix, [StringComparison]::Ordinal)) { throw "Unexpected download URL: $Uri" }
    [IO.File]::Copy((Join-Path $root $Uri.Substring($prefix.Length)), $OutFile)
}
function Assert-True($Condition, $Message) {
    if (-not $Condition) { throw "Assertion failed: $Message" }
}
function New-Archive($Architecture = 'x86_64', $Member = "$app.exe") {
    $name = "$app-v1.2.3-$Architecture-pc-windows-msvc.zip"
    $path = Join-Path $root $name
    if ([IO.File]::Exists($path)) { [IO.File]::Delete($path) }
    $zip = [IO.Compression.ZipFile]::Open($path, [IO.Compression.ZipArchiveMode]::Create)
    try {
        $entry = $zip.CreateEntry($Member)
        $writer = [IO.StreamWriter]::new($entry.Open())
        try { $writer.Write('fixture binary; never execute') } finally { $writer.Dispose() }
        # Other entries must never be extracted.
        [void]$zip.CreateEntry('unwanted/README.md')
    } finally { $zip.Dispose() }
    $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash
    [IO.File]::WriteAllText(($path -replace '\.zip$', '.sha256'), "$hash  $name`n")
    return $path
}
$script:caseNumber = 0
function Run-Install($Arguments = @{}, [switch]$ExpectFailure, [switch]$Existing) {
    $script:caseNumber++
    $dir = Join-Path $root "install with spaces $script:caseNumber"
    $destination = Join-Path $dir "$app.exe"
    if ($Existing) {
        [void][IO.Directory]::CreateDirectory($dir)
        [IO.File]::WriteAllText($destination, 'previous installation')
    }
    $failed = $false
    try { & $installer -InstallDir $dir @Arguments } catch { $failed = $true; if (-not $ExpectFailure) { Write-Host $_ } }
    Assert-True ($failed -eq [bool]$ExpectFailure) "case $script:caseNumber expected failure=$ExpectFailure, got $failed"
    if ($ExpectFailure) {
        if ($Existing) { Assert-True ([IO.File]::ReadAllText($destination) -eq 'previous installation') 'existing binary preserved' }
        else { Assert-True (-not [IO.File]::Exists($destination)) 'failure installs nothing' }
    } else {
        Assert-True ([IO.File]::ReadAllText($destination) -eq 'fixture binary; never execute') 'expected binary content'
        Assert-True (@(Get-ChildItem -LiteralPath $dir -Force).Count -eq 1) 'only binary installed; no staging files left'
    }
    Assert-True ($env:Path -ceq $beforePath) 'installer must not edit PATH'
    Assert-True ([Net.ServicePointManager]::SecurityProtocol -eq $beforeTls) 'TLS settings restored'
}
try {
    $env:OS = 'Windows_NT'
    $env:LOCALAPPDATA = Join-Path $root 'local app data'
    $env:PROCESSOR_ARCHITEW6432 = ''
    foreach ($pair in @(@('AMD64', 'x86_64'), @('ARM64', 'aarch64'))) {
        $env:PROCESSOR_ARCHITECTURE = $pair[0]
        $path = New-Archive $pair[1]
        Run-Install
    }
    $env:PROCESSOR_ARCHITECTURE = 'x86'
    $env:PROCESSOR_ARCHITEW6432 = 'ARM64'
    Run-Install @{ Version = 'v1.2.3' } # native architecture under emulation
    $env:PROCESSOR_ARCHITEW6432 = ''
    $env:PROCESSOR_ARCHITECTURE = 'AMD64'
    $path = New-Archive
    $global:InstallerTestState.Requests = @()
    Run-Install @{ Version = '1.2.3'; Architecture = 'x86_64' } -Existing
    Assert-True (-not ($global:InstallerTestState.Requests -match '/releases/latest')) 'pinned version skips latest API'
    $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash
    [IO.File]::WriteAllText(($path -replace '\.zip$', '.sha256'), $hash)
    Run-Install @{ Version = '1.2.3' }
    foreach ($bad in @('invalid', "$hash  wrong.zip", "$hash`n$hash")) {
        [IO.File]::WriteAllText(($path -replace '\.zip$', '.sha256'), $bad)
        Run-Install @{ Version = '1.2.3' } -ExpectFailure -Existing
    }
    $path = New-Archive
    [IO.File]::WriteAllText($path, 'corrupt')
    Run-Install @{ Version = '1.2.3' } -ExpectFailure -Existing
    $path = New-Archive
    [IO.File]::Delete(($path -replace '\.zip$', '.sha256'))
    Run-Install @{ Version = '1.2.3' } -ExpectFailure -Existing
    $path = New-Archive -Member 'other.exe'
    Run-Install @{ Version = '1.2.3' } -ExpectFailure -Existing
    $global:InstallerTestState.FailDownload = $true
    Run-Install -ExpectFailure -Existing
    $global:InstallerTestState.FailDownload = $false
    foreach ($bad in @('../x', 'v1.2.3-rc1', 'V1.2.3', "1.2.3`nmalformed")) {
        Run-Install @{ Version = $bad } -ExpectFailure
    }
    $global:InstallerTestState.LatestTag = 'v1.2.3-rc1'
    Run-Install -ExpectFailure
    $env:PROCESSOR_ARCHITECTURE = 'x86'
    Run-Install -ExpectFailure
    $env:PROCESSOR_ARCHITECTURE = 'AMD64'
    $env:OS = 'Linux'
    Run-Install -ExpectFailure
    $env:OS = 'Windows_NT'
    $global:InstallerTestState.LatestTag = 'v1.2.3'
    $path = New-Archive
    & $installer -Version '1.2.3' # default per-user destination
    $defaultDir = Join-Path $env:LOCALAPPDATA "$app\bin"
    Assert-True ([IO.File]::Exists((Join-Path $defaultDir "$app.exe"))) 'default user install directory'
    Write-Host "Passed $script:caseNumber installer cases plus default-directory check."
} finally {
    foreach ($name in $oldEnv.Keys) { [Environment]::SetEnvironmentVariable($name, $oldEnv[$name]) }
    [IO.Directory]::Delete($root, $true)
    Remove-Variable InstallerTestState -Scope Global
}
