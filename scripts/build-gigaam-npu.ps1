param(
    [string] $CacheDirectory = (Join-Path $PSScriptRoot '../cache')
)

$ErrorActionPreference = 'Stop'
$cache = (Resolve-Path -LiteralPath $CacheDirectory).Path
$sdk = Join-Path $cache 'xrt-sdk/extracted/xrt_sdk/xrt'
$ortInclude = Join-Path $cache 'ort-native/include'
$ort = Join-Path $cache 'asr-venv/Lib/site-packages/onnxruntime'
$ortDll = Join-Path $ort 'capi/onnxruntime.dll'
$expected = 'e9feebaed867b76f741c14ae64e056a3da64a153a61994f1fb48eadc7f9b3ba8'
if ((Get-FileHash -LiteralPath $ortDll -Algorithm SHA256).Hash.ToLowerInvariant() -ne $expected) {
    throw 'Unexpected ONNX Runtime 1.32.0 DLL checksum'
}
# Run from a native x64 MSVC environment. The compiler stays outside the package.
$compiler = (Get-Command cl.exe -ErrorAction Stop).Source
$librarian = Join-Path (Split-Path $compiler -Parent) 'lib.exe'
$source = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../desktop/src-tauri/native/gigaam-npu/host.cc')).Path
$output = Join-Path $cache 'gigaam-v4/runtime'
New-Item -ItemType Directory -Force $output | Out-Null
$definition = Join-Path $cache 'ort-native/onnxruntime.def'
$import = Join-Path $cache 'ort-native/onnxruntime.lib'
@"
LIBRARY onnxruntime.dll
EXPORTS
    OrtGetApiBase
"@ | Set-Content -LiteralPath $definition -Encoding ascii
& $librarian /nologo /machine:x64 "/def:$definition" "/out:$import"
if ($LASTEXITCODE) { throw 'ONNX Runtime import library creation failed' }

Push-Location -LiteralPath $output
try {
    & $compiler /nologo /std:c++20 /Zc:__cplusplus /EHsc /O2 /MD /utf-8 /W3 `
        "/I$ortInclude" "/I$sdk/include" $source /Fe:typee-gigaam-npu.exe /link `
        "$sdk/lib/xrt_coreutil.lib" $import
    if ($LASTEXITCODE) { throw 'GigaAM NPU host compilation failed' }
} finally {
    Pop-Location
}

Copy-Item -LiteralPath $ortDll -Destination $output -Force
Copy-Item -LiteralPath (Join-Path $ort 'LICENSE') -Destination (Join-Path $output 'ONNXRUNTIME-LICENSE.txt') -Force
Copy-Item -LiteralPath (Join-Path $ort 'ThirdPartyNotices.txt') -Destination (Join-Path $output 'ONNXRUNTIME-THIRD-PARTY-NOTICES.txt') -Force
Write-Output (Join-Path $output 'typee-gigaam-npu.exe')
