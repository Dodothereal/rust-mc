# Execute ONLY on a real Windows x64 test machine. This is intentionally not
# shipped inside the game ZIP. The operator must supply a trusted receipt hash.
# .\windows-smoke.ps1 -Zip .\Rust-MC-...-Windows-x64.zip -SHA256 <exact hash>
[CmdletBinding(DefaultParameterSetName='Launch')]
param(
    [Parameter(Mandatory=$true,ParameterSetName='Launch')] [string] $Zip,
    [Parameter(Mandatory=$true,ParameterSetName='Launch')] [ValidatePattern('^[0-9a-fA-F]{64}$')] [string] $SHA256,
    [Parameter(ParameterSetName='Launch')] [switch] $TestAudio,
    [Parameter(Mandatory=$true,ParameterSetName='Parser')] [switch] $ReceiptSelfTest
)
$ErrorActionPreference = 'Stop'

# A clean exit alone means only the input walk finished. Some backends never
# acquire a surface, so the app may instead have rendered all eight offscreen.
function Read-SurfaceResult {
    param(
        [ValidateSet('--window-smoke','--present-smoke')] [string] $Probe,
        [AllowEmptyString()] [string] $Log
    )
    $candidate = @($Log -split '\r?\n' | Where-Object { $_ -match 'Native window check' })
    $pattern = '^Native window check: ([0-8])/8 presented; ([0-8]) offscreen fallback\. No user save or pointer capture\.$'
    if ($candidate.Count -ne 1) {
        throw "Expected exactly one complete surface receipt from $Probe"
    }
    $status = [regex]::Match($candidate[0], $pattern)
    if (-not $status.Success) { throw "Malformed window result from $Probe" }
    $submitted = [int] $status.Groups[1].Value
    $fallback = [int] $status.Groups[2].Value
    if ($submitted + $fallback -ne 8) {
        throw "Inconsistent surface totals from $Probe"
    }
    $visible = $Probe -ceq '--present-smoke'
    if ($visible -and $submitted -ne 8) {
        throw "Only $submitted/8 presented; $fallback offscreen fallback. Presentation not verified."
    }
    [PSCustomObject]@{
        requested_visible = $visible
        presented = $submitted
        offscreen = $fallback
        coverage = $(if ($visible) { 'presentation queue' } else { 'hidden render only' })
    }
}

if ($ReceiptSelfTest) {
    # Exercise the same decision as the launcher without executing a binary.
    $message = 'Native window check: {0}/8 presented; {1} offscreen fallback. No user save or pointer capture.'
    $good = $message -f 8,0
    $cases = 0
    foreach ($probe in @('--window-smoke','--present-smoke')) {
        $visible = $probe -ceq '--present-smoke'
        foreach ($n in 0..8) {
            $log = @('Renderer initialized', ($message -f $n,(8-$n)), 'Completed') -join [Environment]::NewLine
            $actual = $null
            try { $actual = Read-SurfaceResult -Probe $probe -Log $log } catch {
                if (-not $visible -or $n -eq 8) { throw }
            }
            if ($visible -and $n -ne 8) {
                if ($null -ne $actual) { throw "Accepted incomplete presentation: $n" }
            } elseif ($null -eq $actual -or $actual.presented -ne $n -or
                $actual.offscreen -ne (8-$n) -or $actual.requested_visible -ne $visible) {
                throw "Wrong receipt for $probe at $n"
            }
            $cases++
        }
        foreach ($bad in @('', 'Renderer initialized', ($message -f 7,0), ($message -f 8,1),
                 ($message -f 9,0), ($message -f -1,9), ('prefix' + $good), ($good + ' extra'),
                 ($good -replace '/8','/7'), ($good + [Environment]::NewLine + $good),
                 ($good + [Environment]::NewLine + 'Native window check: missing'))) {
            $rejected = $false
            try { $null = Read-SurfaceResult -Probe $probe -Log $bad } catch { $rejected = $true }
            if (-not $rejected) { throw "Malformed receipt accepted for $probe" }
            $cases++
        }
    }
    Write-Output "$cases parser checks passed. No game or display tested."
    return
}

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
        if ($p.ExitCode -ne 0) { throw "$arg failed: $($p.ExitCode); logs in $dir" }
        $surface = $null
        if ($arg -in @('--window-smoke','--present-smoke')) {
            try {
                $surface = Read-SurfaceResult -Probe $arg -Log ([IO.File]::ReadAllText($stdout))
            } catch {
                throw "$($_.Exception.Message) Logs in $dir"
            }
        }
        $results += [PSCustomObject]@{
            test = $arg
            exit = $p.ExitCode
            surface = $surface
            stdout_sha256 = (Get-FileHash -LiteralPath $stdout -Algorithm SHA256).Hash
            stderr_sha256 = (Get-FileHash -LiteralPath $stderr -Algorithm SHA256).Hash
        }
    }
} finally { $env:CAIRNCURRENT_PARENT = $prior }
[PSCustomObject]@{
    OS = [Environment]::OSVersion.VersionString
    arch = $env:PROCESSOR_ARCHITECTURE
    zip_sha256 = $SHA256
    exe_sha256 = (Get-FileHash -LiteralPath $binary -Algorithm SHA256).Hash
    checks = $results
    scope = 'Windows startup and presentation queue; not a monitor check, FPS or audio fidelity.'
} | ConvertTo-Json -Depth 4 | Tee-Object -FilePath (Join-Path $dir 'windows-smoke.json')
Write-Host "Evidence left in $dir"
