[CmdletBinding()]
param([string]$PayloadDir, [switch]$Uninstall)

$ErrorActionPreference = 'Stop'
$installDir = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Programs\MyCleaner'
$reg = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\MyCleaner'
$gui = Join-Path $installDir 'mycleaner.exe'
$cli = Join-Path $installDir 'mycleaner-cli.exe'
$uninstallScript = Join-Path $installDir 'uninstall.ps1'
$links = @('Programs', 'DesktopDirectory') | ForEach-Object {
    $directory = [Environment]::GetFolderPath($_)
    if ($directory -and [IO.Directory]::Exists($directory)) { Join-Path $directory 'MyCleaner.lnk' }
}
$owned = @('mycleaner.exe','mycleaner-cli.exe','mycleaner.ico','WebView2Loader.dll','uninstall.ps1')
$optional = @('libunwind.dll')
$wsh = New-Object -ComObject WScript.Shell

function Assert-OrdinaryPath([string]$path) {
    for ($current = $path; $current; $current = [IO.Path]::GetDirectoryName($current)) {
        if ([IO.File]::Exists($current) -or [IO.Directory]::Exists($current)) {
            if (([IO.File]::GetAttributes($current) -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
                throw "La ruta contiene un enlace o punto de reanalisis: $current"
            }
        }
    }
}

function Set-UserPath([bool]$add) {
    $old = [Environment]::GetEnvironmentVariable('Path', 'User')
    $segments = @($old -split ';' | Where-Object { $_ })
    $other = @($segments | Where-Object { $_.TrimEnd('\') -ine $installDir.TrimEnd('\') })
    if ($add -and $segments.Count -eq $other.Count) {
        [Environment]::SetEnvironmentVariable('Path', ((@($segments) + $installDir) -join ';'), 'User')
    } elseif (!$add -and $other.Count -ne $segments.Count) {
        [Environment]::SetEnvironmentVariable('Path', ($other -join ';'), 'User')
    }
}

Assert-OrdinaryPath $installDir
foreach ($name in $owned) { Assert-OrdinaryPath (Join-Path $installDir $name) }
$active = Get-Process -Name mycleaner,mycleaner-cli -ErrorAction SilentlyContinue |
    Where-Object { $_.Path -ieq $gui -or $_.Path -ieq $cli }
if ($active) { throw 'Cierra MyCleaner y espera a que termine cualquier limpieza antes de continuar.' }

if ($Uninstall -or ($PSCommandPath -ieq $uninstallScript)) {
    foreach ($link in $links) {
        if ((Test-Path -LiteralPath $link) -and $wsh.CreateShortcut($link).TargetPath -ieq $gui) {
            Remove-Item -LiteralPath $link
        }
    }
    Set-UserPath $false
    foreach ($name in ($owned + $optional)) {
        $file = Join-Path $installDir $name
        if ([IO.File]::Exists($file)) { [IO.File]::Delete($file) }
    }
    if (Test-Path -LiteralPath $reg) { Remove-Item -LiteralPath $reg }
    if ([IO.Directory]::Exists($installDir) -and !(Get-ChildItem -LiteralPath $installDir -Force)) {
        [IO.Directory]::Delete($installDir)
    }
    return
}

if (!$PayloadDir) { $PayloadDir = Join-Path $PSScriptRoot 'target\release' }
$payload = [ordered]@{}
foreach ($name in $owned) {
    $source = Join-Path $PayloadDir $name
    if ($name -eq 'mycleaner.ico' -and ![IO.File]::Exists($source)) { $source = Join-Path $PSScriptRoot 'assets\mycleaner.ico' }
    if ($name -eq 'uninstall.ps1') { $source = $PSCommandPath }
    if (![IO.File]::Exists($source)) { throw "Falta un archivo de la entrega: $name" }
    $payload[$name] = $source
}
foreach ($name in $optional) {
    $source = Join-Path $PayloadDir $name
    if ([IO.File]::Exists($source)) {
        Assert-OrdinaryPath (Join-Path $installDir $name)
        $payload[$name] = $source
        $owned += $name
    }
}
$version = (Get-Item -LiteralPath $payload['mycleaner.exe']).VersionInfo.ProductVersion
if (!$version -or $version -ne (Get-Item -LiteralPath $payload['mycleaner-cli.exe']).VersionInfo.ProductVersion) {
    throw 'Las versiones de los dos ejecutables no coinciden.'
}
$reported = & $payload['mycleaner-cli.exe'] --version
if ($LASTEXITCODE -ne 0 -or $reported -ne "mycleaner-cli $version") { throw 'No se pudo validar el ejecutable de consola.' }

[IO.Directory]::CreateDirectory($installDir) | Out-Null
$work = Join-Path $installDir ([Guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($work) | Out-Null
$installed = @()
$complete = $false
try {
    foreach ($name in $owned) {
        $stage = Join-Path $work $name
        [IO.File]::Copy($payload[$name], $stage)
        $dest = Join-Path $installDir $name
        if ([IO.File]::Exists($dest)) { [IO.File]::Replace($stage, $dest, "$stage.previous") }
        else { [IO.File]::Move($stage, $dest) }
        $installed += $name
    }
    foreach ($link in $links) {
        $shortcut = $wsh.CreateShortcut($link)
        $shortcut.TargetPath = $gui
        $shortcut.WorkingDirectory = $installDir
        $shortcut.IconLocation = "$gui,0"
        $shortcut.Description = 'MyCleaner para Windows'
        $shortcut.Save()
    }
    New-Item -Path $reg -Force | Out-Null
    $settings = @{
        DisplayName = 'MyCleaner'; Publisher = 'MyCleaner'; InstallLocation = $installDir
        DisplayIcon = "$gui,0"; UninstallString = ('powershell.exe -NoProfile -ExecutionPolicy Bypass -File "{0}" -Uninstall' -f $uninstallScript)
    }
    foreach ($key in $settings.Keys) { Set-ItemProperty -LiteralPath $reg -Name $key -Value $settings[$key] }
    $size = ($owned | ForEach-Object { (Get-Item -LiteralPath (Join-Path $installDir $_)).Length } | Measure-Object -Sum).Sum
    foreach ($entry in @{EstimatedSize = [int][math]::Ceiling($size / 1KB); NoModify = 1; NoRepair = 1}.GetEnumerator()) {
        New-ItemProperty -LiteralPath $reg -Name $entry.Key -Value $entry.Value -PropertyType DWord -Force | Out-Null
    }
    Set-UserPath $true
    Set-ItemProperty -LiteralPath $reg -Name DisplayVersion -Value $version
    $complete = $true
} catch {
    foreach ($name in $installed) {
        $backup = Join-Path $work "$name.previous"
        $dest = Join-Path $installDir $name
        if ([IO.File]::Exists($backup)) { [IO.File]::Replace($backup, $dest, [NullString]::Value) }
        else { [IO.File]::Delete($dest) }
    }
    throw
} finally {
    foreach ($name in $owned) {
        $stage = Join-Path $work $name
        if ([IO.File]::Exists($stage)) { [IO.File]::Delete($stage) }
        if ($complete -and [IO.File]::Exists("$stage.previous")) { [IO.File]::Delete("$stage.previous") }
    }
    if (!(Get-ChildItem -LiteralPath $work -Force)) { [IO.Directory]::Delete($work) }
}
Write-Output "MyCleaner $version instalado en $installDir."
