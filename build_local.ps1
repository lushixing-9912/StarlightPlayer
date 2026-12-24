# 本机一键构建：自动选择 MinGW 工具链，在纯 ASCII 目录中编译，成功后回填 dist\win 与 libmpv
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$cargoBin = 'C:\Users\10290\.cargo\bin'
$cargo = Join-Path $cargoBin 'cargo.exe'
if (-not (Test-Path -LiteralPath $cargo)) { throw "未找到 Cargo：$cargo" }

$mingw = 'C:\Users\10290\AppData\Local\fftools\winlibs\mingw64\bin'
if (-not (Test-Path -LiteralPath (Join-Path $mingw 'gcc.exe'))) {
    throw "未找到可用的 gcc.exe：$mingw"
}
$env:Path = "$mingw;$cargoBin;$env:Path"

$buildDir = Join-Path $env:LOCALAPPDATA 'slbuild\StarlightPlayerRS'
New-Item -ItemType Directory -Force -Path $buildDir | Out-Null
& robocopy $root $buildDir /MIR /XD target .toolchain dist runtime installer\output /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
if ($LASTEXITCODE -ge 8) { throw "镜像源码到构建目录失败：$LASTEXITCODE" }

$mpvDll = 'C:\Users\10290\AppData\Local\starlight-tools\mpv\libmpv-2.dll'
if (-not (Test-Path -LiteralPath $mpvDll)) { throw "未找到 libmpv-2.dll：$mpvDll" }

Push-Location $buildDir
try {
    if ($args.Count -gt 0) {
        & $cargo @args
    } else {
        & $cargo build --release
    }
    $code = $LASTEXITCODE
    if ($code -ne 0) { throw "cargo 执行失败：$code" }
    $exe = Join-Path $buildDir 'target\release\StarlightPlayer.exe'
    if (Test-Path -LiteralPath $exe) {
        $dist = Join-Path $root 'dist\win'
        $components = Join-Path $dist 'components'
        $resources = Join-Path $dist 'resources'
        $docs = Join-Path $dist 'docs'
        New-Item -ItemType Directory -Force -Path $components, $resources, $docs | Out-Null
        Copy-Item -LiteralPath $exe -Destination (Join-Path $dist 'StarlightPlayer.exe') -Force
        Copy-Item -LiteralPath $mpvDll -Destination (Join-Path $components 'libmpv-2.dll') -Force
        $legacyDll = Join-Path $dist 'libmpv-2.dll'
        if (Test-Path -LiteralPath $legacyDll) { Remove-Item -LiteralPath $legacyDll -Force }
        Copy-Item -LiteralPath (Join-Path $root 'assets\app.ico') -Destination (Join-Path $resources 'app.ico') -Force
        Copy-Item -LiteralPath (Join-Path $root 'assets\app.png') -Destination (Join-Path $resources 'app.png') -Force
        Copy-Item -LiteralPath (Join-Path $root 'installer\使用说明.txt') -Destination (Join-Path $docs '使用说明.txt') -Force
        Copy-Item -LiteralPath (Join-Path $root 'licenses\LICENSE.txt') -Destination (Join-Path $docs '许可协议.txt') -Force
        Copy-Item -LiteralPath (Join-Path $root 'licenses\THIRD-PARTY.txt') -Destination (Join-Path $docs '第三方组件许可.txt') -Force
        $relComponents = Join-Path $buildDir 'target\release\components'
        New-Item -ItemType Directory -Force -Path $relComponents | Out-Null
        Copy-Item -LiteralPath $mpvDll -Destination (Join-Path $relComponents 'libmpv-2.dll') -Force
        $relLegacy = Join-Path $buildDir 'target\release\libmpv-2.dll'
        if (Test-Path -LiteralPath $relLegacy) { Remove-Item -LiteralPath $relLegacy -Force }
        Write-Output "已回填：$(Join-Path $dist 'StarlightPlayer.exe')"
        Write-Output "组件目录：$components；资源目录：$resources；文档目录：$docs"
    }
    exit 0
} finally {
    Pop-Location
}