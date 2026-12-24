#Requires -Version 5.1
<#
.SYNOPSIS
Install paloma for the current Windows user from verified GitHub release archives.
.PARAMETER Version
A stable X.Y.Z or vX.Y.Z release, or latest (the default).
.PARAMETER InstallDir
Defaults to $env:LOCALAPPDATA\paloma\bin. The installer does not edit PATH.
.PARAMETER Architecture
Defaults to the OS architecture, including ARM64 under x64 emulation.
#>
[CmdletBinding()]
param(
    [string]$Version = 'latest',
    [string]$InstallDir = '',
    [ValidateSet('x86_64', 'aarch64')][string]$Architecture
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$app = 'paloma'
$repo = 'alphnology/paloma'
if ($env:OS -ne 'Windows_NT') { throw 'Use install.sh on macOS and Linux.' }
if ([string]::IsNullOrWhiteSpace($InstallDir)) {
    if (-not $env:LOCALAPPDATA) { throw 'LOCALAPPDATA is missing; supply -InstallDir.' }
    $InstallDir = Join-Path $env:LOCALAPPDATA "$app\bin"
}
if (-not $Architecture) {
    $nativeArchitecture = $env:PROCESSOR_ARCHITEW6432
    if (-not $nativeArchitecture) { $nativeArchitecture = $env:PROCESSOR_ARCHITECTURE }
    switch ($nativeArchitecture) {
        'AMD64' { $Architecture = 'x86_64' }
        'ARM64' { $Architecture = 'aarch64' }
        default { throw "Unsupported architecture: $nativeArchitecture" }
    }
}
$previousTls = [Net.ServicePointManager]::SecurityProtocol
$tmp = $null
$staged = $null
try {
    [Net.ServicePointManager]::SecurityProtocol = $previousTls -bor [Net.SecurityProtocolType]::Tls12
    if ($Version -eq 'latest') {
        $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$repo/releases/latest" `
            -TimeoutSec 120 -Headers @{ 'User-Agent' = "$app-installer" }
        $Version = $release.tag_name
    }
    if ($Version -cnotmatch '\Av?[0-9]+\.[0-9]+\.[0-9]+\z') {
        throw 'Version must be a stable X.Y.Z or vX.Y.Z release.'
    }
    $Version = $Version -creplace '^v', ''
    $archive = "$app-v$Version-$Architecture-pc-windows-msvc.zip"
    $checksumFile = $archive -replace '\.zip$', '.sha256'
    $base = "https://github.com/$repo/releases/download/v$Version"
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName())
    [void][IO.Directory]::CreateDirectory($tmp)
    Write-Host "Downloading $app v$Version ($Architecture-pc-windows-msvc)..."
    foreach ($file in @($archive, $checksumFile)) {
        Invoke-WebRequest -UseBasicParsing -Uri "$base/$file" `
            -OutFile (Join-Path $tmp $file) -TimeoutSec 300
    }
    $checksum = [IO.File]::ReadAllText((Join-Path $tmp $checksumFile)).TrimEnd("`r", "`n")
    if ($checksum -cnotmatch '\A([0-9a-fA-F]{64})(?:[ \t]+\*?([^\r\n]+))?\z') {
        throw 'Invalid checksum file.'
    }
    $expected = $Matches[1]
    if ($Matches.ContainsKey(2) -and $Matches[2] -cne $archive) { throw 'Checksum filename mismatch.' }
    $actual = (Get-FileHash -LiteralPath (Join-Path $tmp $archive) -Algorithm SHA256).Hash
    if ($actual -ine $expected) { throw 'SHA-256 checksum mismatch; existing installation unchanged.' }
    Add-Type -AssemblyName System.IO.Compression
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::OpenRead((Join-Path $tmp $archive))
    try {
        $entries = @($zip.Entries | Where-Object { $_.FullName -ceq "$app.exe" })
        if ($entries.Count -ne 1 -or $entries[0].Length -eq 0) { throw 'Archive contains no unique executable.' }
        $binary = Join-Path $tmp "$app.exe"
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entries[0], $binary)
    } finally { $zip.Dispose() }
    $InstallDir = [IO.Path]::GetFullPath($InstallDir)
    [void][IO.Directory]::CreateDirectory($InstallDir)
    $destination = Join-Path $InstallDir "$app.exe"
    if (Test-Path -LiteralPath $destination) {
        $item = Get-Item -LiteralPath $destination -Force
        if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "Refusing to replace a directory or link: $destination"
        }
    }
    $staged = Join-Path $InstallDir ([IO.Path]::GetRandomFileName())
    [IO.File]::Copy($binary, $staged)
    if ([IO.File]::Exists($destination)) {
        [IO.File]::Replace($staged, $destination, [System.Management.Automation.Language.NullString]::Value)
    } else {
        [IO.File]::Move($staged, $destination)
    }
    $staged = $null
    Write-Host "Installed $app v$Version to $destination"
    if (($env:Path -split ';') -notcontains $InstallDir) {
        Write-Host "Add this directory to your user PATH: $InstallDir"
        Write-Host ('For this session: $env:Path = "{0};$env:Path"' -f $InstallDir)
    }
    Write-Host "Run: $app --version"
} finally {
    [Net.ServicePointManager]::SecurityProtocol = $previousTls
    if ($staged -and [IO.File]::Exists($staged)) { [IO.File]::Delete($staged) }
    if ($tmp -and [IO.Directory]::Exists($tmp)) { [IO.Directory]::Delete($tmp, $true) }
}
