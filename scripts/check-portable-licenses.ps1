# SPDX-License-Identifier: LicenseRef-ITex-1.0.0
# See LICENSE_SCOPE.md for this licensing designation.
param(
    [Parameter(Mandatory = $true)][string] $AppDirectory,
    [Parameter(Mandatory = $true)][string] $ExpectedCommit
)
$ErrorActionPreference = 'Stop'
if ($ExpectedCommit -notmatch '^[a-fA-F0-9]{40}$') { throw 'Invalid expected source commit' }
$app = (Resolve-Path -LiteralPath $AppDirectory).Path
$notices = Join-Path $app 'licenses'
$noticeRoot = [IO.Path]::GetFullPath($notices).TrimEnd('\', '/') + [IO.Path]::DirectorySeparatorChar
$comparison = [StringComparison]::OrdinalIgnoreCase

function Get-NoticePath([string] $Name) {
    if (-not $Name -or [IO.Path]::IsPathRooted($Name) -or $Name.Contains(':') -or ($Name -split '[\\/]' | Where-Object { $_ -eq '..' -or $_ -eq '.' -or -not $_ })) {
        throw "Invalid notice path: $Name"
    }
    $path = [IO.Path]::GetFullPath((Join-Path $notices $Name))
    if (-not $path.StartsWith($noticeRoot, $comparison)) { throw "Notice path outside package: $Name" }
    return $path
}

foreach ($file in @('LICENSE', 'LICENSE.MD', 'LICENSE.MD.sha256', 'LICENSE_SCOPE.md', 'VOICE-GLOW-LICENSE.txt', 'GIGAAM-RUNTIME-LICENSE.txt', 'RUSSIAN-DICTIONARY-LICENSE.txt')) {
    $path = Join-Path $app $file
    if (-not (Test-Path -LiteralPath $path -PathType Leaf) -or (Get-Item -LiteralPath $path).Length -eq 0) { throw "Missing portable license: $file" }
}
$licenseDigest = (Get-Content -Raw -LiteralPath (Join-Path $app 'LICENSE.MD.sha256')).Trim()
if ($licenseDigest -notmatch '^([a-fA-F0-9]{64})\s+LICENSE\.MD$' -or (Get-FileHash -LiteralPath (Join-Path $app 'LICENSE.MD') -Algorithm SHA256).Hash -ne $Matches[1]) { throw 'ITex license checksum mismatch' }

foreach ($name in @('NOTICE-INDEX.json', 'SOURCE-ACCESS.md', 'native-components.json', 'model-license-inventory.json', 'native/Microsoft-WebView2-1.0.3800.47-LICENSE.txt', 'native/Microsoft-WebView2-1.0.3800.47-NOTICE.txt', 'sources/eigen-5.0.1.tar.gz')) {
    $path = Get-NoticePath $name
    if (-not (Test-Path -LiteralPath $path -PathType Leaf) -or (Get-Item -LiteralPath $path).Length -eq 0) { throw "Missing portable notice: $name" }
}
if (Get-ChildItem -LiteralPath $notices -Recurse -Force -Attributes ReparsePoint) { throw 'A notice must not be a reparse point' }
$index = Get-Content -LiteralPath (Join-Path $notices 'NOTICE-INDEX.json') -Raw | ConvertFrom-Json
if ($index.commit -ne $ExpectedCommit -or -not $index.rustPackages -or -not $index.npmPackages -or -not $index.files) { throw 'Incorrect source commit or incomplete portable dependency notices' }

$seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
foreach ($file in $index.files) {
    $path = Get-NoticePath $file.path
    if (-not $seen.Add($path) -or $file.sha256 -notmatch '^[a-fA-F0-9]{64}$' -or -not (Test-Path -LiteralPath $path -PathType Leaf) -or (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $file.sha256) { throw "Dependency file missing, duplicated or changed: $($file.path)" }
}
foreach ($file in Get-ChildItem -LiteralPath $notices -File -Recurse -Force) {
    if ($file.FullName -ne (Join-Path $notices 'NOTICE-INDEX.json') -and -not $seen.Contains($file.FullName)) { throw "Unindexed dependency file: $($file.FullName)" }
}
foreach ($package in @($index.rustPackages) + @($index.npmPackages)) {
    if (-not $package.notices) { throw "No notices for $($package.name)" }
    foreach ($notice in $package.notices) {
        $path = Get-NoticePath $notice
        if (-not $seen.Contains($path) -or -not (Test-Path -LiteralPath $path -PathType Leaf) -or (Get-Item -LiteralPath $path).Length -eq 0) { throw "Missing dependency notice: $notice" }
    }
    if ($package.license -like '*MPL-2.0*') {
        if (-not $package.correspondingSource) { throw "Missing MPL source: $($package.name)" }
        $path = Get-NoticePath $package.correspondingSource
        if (-not (Test-Path -LiteralPath $path -PathType Container) -or -not (Get-ChildItem -LiteralPath $path -File -Recurse -Force | Select-Object -First 1)) { throw "Missing MPL source: $($package.name)" }
    }
}
$native = Get-Content -LiteralPath (Join-Path $notices 'native-components.json') -Raw | ConvertFrom-Json
if ($native.sourceCommit -ne $ExpectedCommit -or $native.eigen.correspondingSource -ne 'sources/eigen-5.0.1.tar.gz' -or $native.eigen.sha256 -ne (Get-FileHash -LiteralPath (Get-NoticePath $native.eigen.correspondingSource) -Algorithm SHA256).Hash) { throw 'Incorrect Eigen source or native notice provenance' }
$models = Get-Content -LiteralPath (Join-Path $notices 'model-license-inventory.json') -Raw | ConvertFrom-Json
if (-not $models.artifacts -or -not $models.sources) { throw 'Missing model license provenance entries' }
Write-Host "Portable license check passed: $($index.rustPackages.Count) Rust packages, $($index.npmPackages.Count) npm packages, $($models.artifacts.Count) model artifacts, $($seen.Count) verified files."
