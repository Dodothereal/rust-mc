# Execute ONLY on a real Windows x64 test machine. This is intentionally not
# shipped inside the game ZIP. The operator must supply a trusted receipt hash.
# .\windows-smoke.ps1 -Zip .\Rust-MC-...-Windows-x64.zip -SHA256 <exact hash>
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)] [string] $Zip,
    [Parameter(Mandatory=$true)] [ValidatePattern('^[0-9a-fA-F]{64}$')] [string] $SHA256,
    [switch] $TestAudio
)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT' -or -not [Environment]::Is64BitProcess -or
    $env:PROCESSOR_ARCHITECTURE -ne 'AMD64' -or
    [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString() -ne 'X64') {
    throw 'Use an AMD64 OS and x64 PowerShell, not emulation or ARM64.'
}
$path = (Resolve-Path -LiteralPath $Zip).Path
if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $SHA256) {
    throw 'ZIP checksum mismatch.'
}
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [System.IO.Compression.ZipFile]::OpenRead($path)
try {
    if ($archive.Entries.Count -ne 2) { throw 'Unexpected file count.' }
    $folder = $archive.Entries[0].FullName.Split('/')[0]
    if ($folder -cnotmatch '^Rust-MC-v\d+\.\d+\.\d+-playtest\.\d+(\.\d+)?-Windows-x64$' -or
        $archive.Entries[0].FullName -cne "$folder/Rust MC.exe" -or
        $archive.Entries[1].FullName -cne "$folder/Notices.txt") { throw 'Unexpected member names.' }
} finally { $archive.Dispose() }
$dir = Join-Path ([System.IO.Path]::GetTempPath()) ('Rust MC smoke ' + [guid]::NewGuid().ToString('N'))
[void](New-Item -ItemType Directory -Path $dir)
Expand-Archive -LiteralPath $path -DestinationPath $dir
$binary = Join-Path (Join-Path $dir $folder) 'Rust MC.exe'
$bytes = [IO.File]::ReadAllBytes($binary)
$pe = [BitConverter]::ToInt32($bytes, 60)
if ([BitConverter]::ToUInt32($bytes, $pe) -ne 0x4550 -or
    [BitConverter]::ToUInt16($bytes, $pe+4) -ne 0x8664 -or
    [BitConverter]::ToUInt16($bytes, $pe+24) -ne 0x20B) { throw 'Not an AMD64 PE32+ executable.' }
$prior = $env:CAIRNCURRENT_PARENT
$results = @()
try {
    $env:CAIRNCURRENT_PARENT = Join-Path $dir 'Test shelves'
    $checks = @('--help','--window-smoke','--present-smoke')
    if ($TestAudio) { $checks += '--audio-smoke' }
    foreach ($arg in $checks) {
        $stdout = Join-Path $dir "$arg.out"
        $stderr = Join-Path $dir "$arg.err"
        $p = Start-Process -FilePath $binary -ArgumentList $arg -PassThru -WorkingDirectory $dir -RedirectStandardOutput $stdout -RedirectStandardError $stderr
        if (-not $p.WaitForExit(90000)) {
            $p.Kill()
            throw "Timed out: $arg (logs in $dir)"
        }
        $p.WaitForExit()
        $results += [PSCustomObject]@{ test = $arg; exit = $p.ExitCode }
        if ($p.ExitCode -ne 0) { throw "$arg failed: $($p.ExitCode); logs in $dir" }
    }
} finally { $env:CAIRNCURRENT_PARENT = $prior }
[PSCustomObject]@{
    OS = [Environment]::OSVersion.VersionString
    arch = $env:PROCESSOR_ARCHITECTURE
    zip_sha256 = $SHA256
    exe_sha256 = (Get-FileHash -LiteralPath $binary -Algorithm SHA256).Hash
    checks = $results
    scope = 'Windows startup / window probes; not manual gameplay or audited audio fidelity.'
} | ConvertTo-Json -Depth 4 | Tee-Object -FilePath (Join-Path $dir 'windows-smoke.json')
Write-Host "Evidence left in $dir"
