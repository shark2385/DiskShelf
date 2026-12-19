# Only on a disposable Windows runner. Do not uninstall a pre-existing copy.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Artifacts)
$ErrorActionPreference = 'Stop'
if ($env:RUNNER_OS -ne 'Windows' -or $env:GITHUB_ACTIONS -ne 'true') {
    throw 'Run on an isolated GitHub-hosted Windows runner.'
}
$Artifacts = (Resolve-Path $Artifacts).Path
$Logs = (Resolve-Path 'build-logs').Path
function Get-DiskShelfLink {
    foreach ($dir in @([Environment]::GetFolderPath('Programs'),[Environment]::GetFolderPath('CommonPrograms'))) {
        Get-ChildItem -LiteralPath $dir -Filter DiskShelf.lnk -File -Recurse -ErrorAction SilentlyContinue
    }
}
function Invoke-CheckedProgram([string]$File, [string]$Arguments, [int]$Expected = 0, [int]$Seconds = 240) {
    $p = Start-Process -FilePath $File -ArgumentList $Arguments -PassThru
    if (!$p.WaitForExit(1000 * $Seconds)) {
        Stop-Process -Id $p.Id -ErrorAction SilentlyContinue
        throw "Timeout in $File"
    }
    if ($p.ExitCode -ne $Expected) { throw "$File returned $($p.ExitCode), expected $Expected" }
}
$wsh = New-Object -ComObject WScript.Shell
foreach ($kind in @('nsis','msi')) {
    if (@(Get-DiskShelfLink).Count) { throw 'A DiskShelf shortcut already exists' }
    $isMsi = $kind -eq 'msi'
    $filter = if ($isMsi) { '*.msi' } else { '*-Setup.exe' }
    $found = @(Get-ChildItem -LiteralPath $Artifacts -Filter $filter -File)
    if ($found.Count -ne 1) { throw "Expected one $filter" }
    $path = $found[0].FullName
    Write-Host "Installing $path"
    if ($isMsi) {
        Invoke-CheckedProgram msiexec.exe ('/i "{0}" /qn /norestart /L*v "{1}\install.log"' -f $path,$Logs)
    } else {
        Invoke-CheckedProgram $path '/S'
    }
    $links = @(Get-DiskShelfLink)
    if (!$links.Count) { throw 'No Start menu shortcut' }
    $target = $wsh.CreateShortcut($links[0].FullName).TargetPath
    if (!(Test-Path -LiteralPath $target -PathType Leaf) -or (Split-Path $target -Leaf) -ine 'DiskShelf.exe') {
        throw 'Invalid DiskShelf shortcut target'
    }
    # Only the React startup callback can request exit code 17.
    Invoke-CheckedProgram $target '--smoke-test' 17 90
    Write-Host "WebView and native IPC ready, isolated scan and file integrity verified for $kind"
    if ($isMsi) {
        Invoke-CheckedProgram msiexec.exe ('/x "{0}" /qn /norestart /L*v "{1}\uninstall.log"' -f $path,$Logs)
    } else {
        $uninstall = Join-Path (Split-Path $target) 'uninstall.exe'
        Invoke-CheckedProgram $uninstall '/S'
    }
    for ($n = 0; $n -lt 30; $n++) {
        if (!(Test-Path -LiteralPath $target) -and !@(Get-DiskShelfLink).Count) { break }
        Start-Sleep -Seconds 1
    }
    if ((Test-Path -LiteralPath $target) -or @(Get-DiskShelfLink).Count) { throw 'Uninstall incomplete' }
    Write-Host "Verified $kind removal"
}
