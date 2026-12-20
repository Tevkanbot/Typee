param(
    [Parameter(Mandatory = $true)][string] $BinaryDirectory,
    [Parameter(Mandatory = $true)][string] $OutputPath,
    [string] $NoticeDirectory = ''
)
$ErrorActionPreference = 'Stop'
$binaryRoot = (Resolve-Path -LiteralPath $BinaryDirectory).Path
$executable = Join-Path $binaryRoot 'Sotto.exe'
if (-not (Test-Path -LiteralPath $executable)) { throw "Sotto.exe not found in $binaryRoot" }
# The GigaAM adapter is built by Cargo alongside the Sherpa runtime.
$runtimeNames = @('onnxruntime.dll', 'onnxruntime_providers_shared.dll', 'sherpa-onnx-c-api.dll', 'sherpa-onnx-cxx-api.dll', 'sotto-gigaam-runtime.dll')
foreach ($name in $runtimeNames) {
    if (-not (Test-Path -LiteralPath (Join-Path $binaryRoot $name))) { throw "Missing runtime: $name" }
}
$unexpected = Get-ChildItem -LiteralPath $binaryRoot -Filter '*.dll' -File | Where-Object Name -NotIn $runtimeNames
if ($unexpected) { throw "Unreviewed portable DLLs: $($unexpected.Name -join ', ')" }
$staging = Join-Path ([IO.Path]::GetTempPath()) ('sotto-portable-' + [guid]::NewGuid().ToString('N'))
# Only remove the unique directory created by this invocation.
$tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\', '/')
$staging = [IO.Path]::GetFullPath($staging)
if ([IO.Path]::GetDirectoryName($staging) -ne $tempRoot) {
    throw "Portable staging directory is outside the temporary root"
}
New-Item -ItemType Directory -Path $staging | Out-Null
try {
    Copy-Item -LiteralPath $executable -Destination $staging
    $bin = New-Item -ItemType Directory -Path (Join-Path $staging 'bin')
    Copy-Item -LiteralPath (Join-Path $binaryRoot 'bin/sotto.exe') -Destination $bin.FullName
    foreach ($name in $runtimeNames) { Copy-Item -LiteralPath (Join-Path $binaryRoot $name) -Destination $staging }
    $repo = Join-Path $PSScriptRoot '..'
    Copy-Item -LiteralPath (Join-Path $repo 'docs/licenses/SOTTO-MIT.txt') -Destination (Join-Path $staging 'LICENSE')
    foreach ($name in @('LICENSE.MD', 'LICENSE.MD.sha256', 'LICENSE_SCOPE.md')) {
        Copy-Item -LiteralPath (Join-Path $repo $name) -Destination $staging
    }
    Copy-Item -LiteralPath (Join-Path $repo 'desktop/src/overlay/voice-glow/LICENSE') -Destination (Join-Path $staging 'VOICE-GLOW-LICENSE.txt')
    Copy-Item -LiteralPath (Join-Path $binaryRoot 'GIGAAM-RUNTIME-LICENSE.txt') -Destination $staging
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot '../desktop/src-tauri/resources/spelling/README_ru_RU.txt') -Destination (Join-Path $staging 'RUSSIAN-DICTIONARY-LICENSE.txt')
    $notices = Join-Path $staging 'licenses'
    if ($NoticeDirectory) {
        Copy-Item -LiteralPath (Resolve-Path -LiteralPath $NoticeDirectory).Path -Destination $notices -Recurse
    } else {
        & node (Join-Path $PSScriptRoot 'generate-portable-notices.mjs') $notices
        if ($LASTEXITCODE -ne 0) { throw 'Portable license generation failed' }
    }
    $commit = (& git -C $repo rev-parse HEAD).Trim()
    if ($LASTEXITCODE -ne 0) { throw 'Cannot determine portable source commit' }
    $check = Join-Path $PSScriptRoot 'check-portable-licenses.ps1'
    & $check -AppDirectory $staging -ExpectedCommit $commit
    New-Item -ItemType File -Path (Join-Path $staging 'portable.flag') | Out-Null
    Copy-Item -LiteralPath (Join-Path $repo 'docs/portable-readme.txt') -Destination (Join-Path $staging 'README.txt')
    $archive = [IO.Path]::GetFullPath($OutputPath)
    New-Item -ItemType Directory -Force -Path ([IO.Path]::GetDirectoryName($archive)) | Out-Null
    Compress-Archive -Path (Join-Path $staging '*') -DestinationPath $archive -Force
    # Verify the actual extracted artifact, not only the staging tree.
    $verification = Join-Path $staging 'verification'
    Expand-Archive -LiteralPath $archive -DestinationPath $verification
    & $check -AppDirectory $verification -ExpectedCommit $commit
    Write-Output $archive
} finally {
    Remove-Item -LiteralPath $staging -Recurse -Force
}
