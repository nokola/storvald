# Asks Windows Defender whether it takes these programs for a virus. Deletes nothing.
#
#     pwsh scripts/defender-scan.ps1 storvald.exe
#
# Ends with 1 when it does, and with 2 when Defender can't be asked. For GitHub's
# machines: on a PC, Defender also tells of the file made to test it.
#
# Needed because it can take a new program for one, and then deletes it from people's
# PCs, also while it runs (docs/todo-updates.md/UP19).
param([Parameter(Mandatory, ValueFromRemainingArguments)][string[]]$Files)

$platforms = Get-ChildItem "$env:ProgramData\Microsoft\Windows Defender\Platform\*\MpCmdRun.exe" -ErrorAction SilentlyContinue
$newest = $platforms | Sort-Object LastWriteTime | Select-Object -Last 1
$scanner = if ($newest) { $newest.FullName } else { "$env:ProgramFiles\Windows Defender\MpCmdRun.exe" }

# It passes over what a PC excludes otherwise, and leaves the file where it is.
function Read-Verdict($File) {
    (& $scanner -Scan -ScanType 3 -File $File -DisableRemediation) -join "`n"
}

if ($env:GITHUB_ACTIONS) {
    # As on a person's PC, where Defender asks Microsoft's servers too.
    Set-MpPreference -MAPSReporting Advanced -SubmitSamplesConsent SendSafeSamples
}
& $scanner -SignatureUpdate | Out-Null
$status = Get-MpComputerStatus
$servers = (& $scanner -ValidateMapsConnection) -join ' '
"::notice::Defender's list $($status.AntivirusSignatureVersion), engine $($status.AMEngineVersion). Microsoft's servers: $servers"

# A Defender that finds nothing in the file made to test scanners finds nothing in ours
# either. In two parts, so that no scanner takes this script for that file.
$sample = Join-Path ([IO.Path]::GetTempPath()) 'defender-scan-sample.txt'
[IO.File]::WriteAllText($sample, 'X5O!P%@AP[4\PZX54(P^)7CC)7}$' + 'EICAR-STANDARD-ANTIVIRUS-TEST-FILE!$H+H*')
$verdict = Read-Verdict $sample
Remove-Item $sample -ErrorAction SilentlyContinue
if ($verdict -notmatch 'found \d+ threats') {
    "::error::Defender does not work here, so nobody knows what it says of these files: $($verdict -replace "`r?`n", ' ')"
    exit 2
}

$has_found = $false
foreach ($file in $Files) {
    $verdict = Read-Verdict (Resolve-Path $file).Path
    if ($verdict -match 'found no threats') {
        "Defender finds nothing in $file"
    } else {
        $has_found = $true
        $name = if ($verdict -match 'Threat\s+:\s*(\S+)') { $Matches[1] } else { $verdict -replace "`r?`n", ' ' }
        "::error::Windows Defender takes $file for ``$name``. Report it at https://www.microsoft.com/en-us/wdsi/filesubmission"
    }
}
exit [int]$has_found
