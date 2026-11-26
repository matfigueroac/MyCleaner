[CmdletBinding()]
param(
    [string]$MakeNSIS,
    [string]$Repo = 'matfigueroac/MyCleaner',
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    if (!$SkipBuild) {
        if (Get-Command rtk -ErrorAction SilentlyContinue) { rtk cargo build --release --locked --bins }
        else { cargo build --release --locked --bins }
        if ($LASTEXITCODE -ne 0) { throw 'Fallo al compilar MyCleaner.' }
    }

    $release = Join-Path $PSScriptRoot 'target\release'
    $rustcInfo = (& rustc -vV) -join "`n"
    $isGnuLlvm = $rustcInfo -match 'host:\s+.*gnullvm'
    $nsisExtra = @()
    $portableFiles = @(
        (Join-Path $release 'mycleaner.exe'),
        (Join-Path $release 'mycleaner-cli.exe'),
        (Join-Path $PSScriptRoot 'assets\mycleaner.ico')
    )
    if (Test-Path (Join-Path $PSScriptRoot 'LICENSE')) {
        $portableFiles += (Join-Path $PSScriptRoot 'LICENSE')
    }
    if (Test-Path (Join-Path $PSScriptRoot 'README.md')) {
        $portableFiles += (Join-Path $PSScriptRoot 'README.md')
    }

    # MSVC statically links WebView2LoaderStatic.lib; GNU/MinGW requires WebView2Loader.dll
    $loader = Get-ChildItem -Path "$release\build\webview2-com-sys-*\out\x64\WebView2Loader.dll" -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if ($loader) {
        $loaderDest = Join-Path $release 'WebView2Loader.dll'
        Copy-Item -LiteralPath $loader.FullName -Destination $loaderDest -Force
        $nsisExtra += '/DINCLUDE_WEBVIEW2_LOADER=1'
        $portableFiles += $loaderDest
    } elseif ($isGnuLlvm) {
        throw 'Falta WebView2Loader.dll x64 para el toolchain LLVM-MinGW.'
    }

    if ($isGnuLlvm) {
        $unwind = Get-Command libunwind.dll -ErrorAction SilentlyContinue | Select-Object -First 1
        if (!$unwind) { throw 'Falta libunwind.dll del toolchain x64 LLVM-MinGW.' }
        $unwindDest = Join-Path $release 'libunwind.dll'
        Copy-Item -LiteralPath $unwind.Source -Destination $unwindDest -Force
        $nsisExtra += '/DINCLUDE_LIBUNWIND=1'
        $portableFiles += $unwindDest
    }

    $version = (Get-Item -LiteralPath (Join-Path $release 'mycleaner.exe')).VersionInfo.ProductVersion
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw "Version de Windows inesperada: $version" }

    if (!$MakeNSIS) {
        $tool = Get-Command makensis.exe -ErrorAction SilentlyContinue
        if ($tool) { $MakeNSIS = $tool.Source }
        else {
            $candidates = @(
                'C:\Program Files (x86)\NSIS\makensis.exe',
                'C:\Program Files\NSIS\makensis.exe'
            )
            $MakeNSIS = $candidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
            if (!$MakeNSIS) {
                $cache = Join-Path $env:LOCALAPPDATA 'electron-builder\Cache\nsis'
                $MakeNSIS = (Get-ChildItem -Path "$cache\nsis-*\makensis.exe" -ErrorAction SilentlyContinue |
                    Sort-Object LastWriteTime -Descending | Select-Object -First 1).FullName
            }
        }
    }
    if (!$MakeNSIS -or !(Test-Path -LiteralPath $MakeNSIS)) { throw 'Indica la ruta de makensis.exe con -MakeNSIS.' }

    $publish = Join-Path $PSScriptRoot 'dist'
    [IO.Directory]::CreateDirectory($publish) | Out-Null

    $setupName = "MyCleaner-$version-Setup-x64.exe"
    $setupPath = Join-Path $publish $setupName
    $nsisArgs = @('/V2', '/INPUTCHARSET', 'UTF8', "/DVERSION=$version", "/DRELEASE=$release", "/DOUTPUT=$setupPath") + $nsisExtra + @(Join-Path $PSScriptRoot 'packaging\windows.nsi')
    & $MakeNSIS @nsisArgs
    if ($LASTEXITCODE -ne 0) { throw 'Fallo al empaquetar el instalador NSIS.' }

    $portableName = "MyCleaner-$version-Portable-x64.zip"
    $portablePath = Join-Path $publish $portableName
    if (Test-Path -LiteralPath $portablePath) { Remove-Item -LiteralPath $portablePath -Force }
    Compress-Archive -LiteralPath $portableFiles -DestinationPath $portablePath -CompressionLevel Optimal

    $setupHash = (Get-FileHash -LiteralPath $setupPath -Algorithm SHA256).Hash.ToLowerInvariant()
    $portableHash = (Get-FileHash -LiteralPath $portablePath -Algorithm SHA256).Hash.ToLowerInvariant()

    $sumsPath = Join-Path $publish 'SHA256SUMS.txt'
    $sumsContent = @(
        "$setupHash  $setupName"
        "$portableHash  $portableName"
    ) -join "`n"
    [IO.File]::WriteAllText($sumsPath, "$sumsContent`n", [Text.UTF8Encoding]::new($false))

    $tag = "v$version"
    $manifest = [ordered]@{
        version        = $version
        tag            = $tag
        installer_name = $setupName
        installer_url  = "https://github.com/$Repo/releases/download/$tag/$setupName"
        sha256         = $setupHash
        portable_name  = $portableName
        portable_url   = "https://github.com/$Repo/releases/download/$tag/$portableName"
        portable_sha256 = $portableHash
        notes_url      = "https://github.com/$Repo/releases/tag/$tag"
        published_at   = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    }
    $manifestPath = Join-Path $publish 'latest.json'
    [IO.File]::WriteAllText($manifestPath, ($manifest | ConvertTo-Json -Depth 4) + "`n", [Text.UTF8Encoding]::new($false))

    Write-Output "Artefactos generados en ${publish}:"
    Write-Output "  - $setupName (SHA-256: $setupHash)"
    Write-Output "  - $portableName (SHA-256: $portableHash)"
    Write-Output "  - SHA256SUMS.txt"
    Write-Output "  - latest.json"
} finally { Pop-Location }
