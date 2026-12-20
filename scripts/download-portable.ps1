param([switch] $Rebuild)

$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath (Join-Path $PSScriptRoot '..')
$repository = 'Tevkanbot/Typee'
Write-Host 'Designated ITex contributions: read LICENSE.MD and LICENSE_SCOPE.md before using them. The original Sotto MIT rights remain available in LICENSE.'

function Invoke-Checked([string] $Program, [string[]] $Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$Program failed with exit code $LASTEXITCODE"
    }
}

$branch = Invoke-Checked git @('branch', '--show-current')
if ($branch -ne 'main' -and $branch -notlike 'portable/*') { throw 'Switch to main or a portable/* branch first.' }
$remoteUrl = Invoke-Checked git @('remote', 'get-url', '--push', 'origin')
if ($remoteUrl -ne "https://github.com/$repository.git") { throw 'Unexpected origin.' }
$changes = Invoke-Checked git @('status', '--porcelain', '--untracked-files=no')
if ($changes) { throw 'Commit the tracked source changes before building.' }
$untracked = Invoke-Checked git @('ls-files', '--others', '--exclude-standard')
if ($untracked) { Write-Warning 'Untracked files are excluded from the build. Only committed files are sent.' }
$sha = Invoke-Checked git @('rev-parse', 'HEAD')
$visibility = Invoke-Checked gh @('api', "repos/$repository", '--jq', '.visibility')
if ($visibility -ne 'public') { throw 'The free hosted build requires a public repository.' }

Invoke-Checked git @('-c', 'credential.helper=', '-c', 'credential.helper=!gh auth git-credential', 'push', 'origin', "HEAD:refs/heads/$branch")

function Find-Run {
    $runs = Invoke-Checked gh @('run', 'list', '-R', $repository, '--branch', $branch, '--commit', $sha,
        '--limit', '30', '--json', 'databaseId,attempt,headSha,workflowName,event,status,conclusion,url') | ConvertFrom-Json
    $runs | Where-Object {
        $_.workflowName -eq 'Windows portable' -and $_.headSha -eq $sha -and $_.event -eq 'push'
    } | Select-Object -First 1
}

$deadline = (Get-Date).AddMinutes(5)
do {
    $run = Find-Run
    if ($run) { break }
    if ((Get-Date) -ge $deadline) { throw 'No build appeared. Check the Typee Actions tab.' }
    Start-Sleep -Seconds 5
} while ($true)

$runId = [string] $run.databaseId
function Read-Run {
    Invoke-Checked gh @('run', 'view', $runId, '-R', $repository,
        '--json', 'attempt,status,conclusion,headSha,url') | ConvertFrom-Json
}

function Get-Artifact {
    $artifactName = "portable-$sha-$($run.attempt)"
    Invoke-Checked gh @('api', "repos/$repository/actions/runs/$runId/artifacts?per_page=100") |
        ConvertFrom-Json | Select-Object -ExpandProperty artifacts | Where-Object {
            $_.name -eq $artifactName -and -not $_.expired
        } | Select-Object -First 1
}

if ($run.status -eq 'completed' -and ($Rebuild -or $run.conclusion -ne 'success' -or -not (Get-Artifact))) {
    $previousAttempt = $run.attempt
    Invoke-Checked gh @('run', 'rerun', $runId, '-R', $repository)
    $deadline = (Get-Date).AddMinutes(2)
    do {
        Start-Sleep -Seconds 3
        $run = Read-Run
        if ($run.attempt -gt $previousAttempt) { break }
        if ((Get-Date) -ge $deadline) { throw 'The requested rebuild has not started yet.' }
    } while ($true)
}

Write-Host "Commit: $sha"
Write-Host "Build: $($run.url)"
Invoke-Checked gh @('run', 'watch', $runId, '-R', $repository, '--exit-status', '--interval', '15')
$run = Read-Run
if ($run.headSha -ne $sha -or $run.conclusion -ne 'success') { throw 'The requested build did not succeed.' }
$artifact = Get-Artifact
if (-not $artifact) { throw 'The portable artifact is unavailable.' }

# Keep each download isolated so previously extracted profiles remain intact.
$root = Join-Path (Get-Location).Path "tools\portable\$sha-$runId-$($run.attempt)"
$download = Join-Path $root ([guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $download -Force | Out-Null
Invoke-Checked gh @('run', 'download', $runId, '-R', $repository, '--name', $artifact.name, '--dir', $download)
$zip = Join-Path $download 'Sotto-portable.zip'
$digestFile = Join-Path $download 'Sotto-portable.sha256'
$expected = (Get-Content -LiteralPath $digestFile -Raw).Trim()
if ($expected -notmatch '^([a-fA-F0-9]{64})\s+Sotto-portable\.zip$') { throw 'Invalid checksum file.' }
if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne $Matches[1]) { throw 'Portable ZIP checksum mismatch.' }
$app = Join-Path $download 'app'
Expand-Archive -LiteralPath $zip -DestinationPath $app
foreach ($file in @('Sotto.exe', 'portable.flag', 'bin/sotto.exe', 'onnxruntime.dll', 'onnxruntime_providers_shared.dll', 'sherpa-onnx-c-api.dll', 'sherpa-onnx-cxx-api.dll', 'sotto-gigaam-runtime.dll')) {
    if (-not (Test-Path -LiteralPath (Join-Path $app $file) -PathType Leaf)) { throw "Missing portable file: $file" }
}
& (Join-Path $PSScriptRoot 'check-portable-licenses.ps1') -AppDirectory $app -ExpectedCommit $sha
Invoke-Checked (Join-Path $app 'bin/sotto.exe') @('--version')
Write-Host "ZIP: $zip"
Write-Host "Application: $(Join-Path $app 'Sotto.exe')"
