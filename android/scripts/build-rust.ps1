param(
    [string]$Profile = "debug",
    [string[]]$Targets = @("aarch64-linux-android", "x86_64-linux-android"),
    [int]$MinSdk = 26
)

$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$AndroidRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path

# Locate Android NDK
$NdkHome = $env:ANDROID_NDK_HOME
if (-not $NdkHome -or -not (Test-Path $NdkHome)) {
    $SdkRoot = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } elseif ($env:ANDROID_SDK_ROOT) { $env:ANDROID_SDK_ROOT } else { "C:\Android\Sdk" }
    $NdkDir = Join-Path $SdkRoot "ndk"
    if (Test-Path $NdkDir) {
        $LatestNdk = Get-ChildItem $NdkDir -Directory | Sort-Object Name -Descending | Select-Object -First 1
        if ($LatestNdk) { $NdkHome = $LatestNdk.FullName }
    }
}
if (-not $NdkHome -or -not (Test-Path $NdkHome)) {
    throw "Android NDK not found. Set ANDROID_NDK_HOME or ANDROID_HOME."
}

$ToolchainBin = Join-Path $NdkHome "toolchains\llvm\prebuilt\windows-x86_64\bin"
if (-not (Test-Path $ToolchainBin)) {
    throw "NDK LLVM toolchain bin not found at $ToolchainBin"
}

Write-Host "Using Android NDK: $NdkHome" -ForegroundColor Cyan

# Ensure MSVC tools are in PATH for host proc-macros / uniffi-bindgen
$VcVars = @(
    "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat",
    "C:\Program Files\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat",
    "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
) | Where-Object { Test-Path $_ } | Select-Object -First 1

$CargoProfileFlag = if ($Profile -eq "release") { "--release" } else { "" }
$ProfileDir = if ($Profile -eq "release") { "release" } else { "debug" }

$TargetAbiMap = @{
    "aarch64-linux-android" = @{ Abi = "arm64-v8a"; ClangPrefix = "aarch64-linux-android$MinSdk"; CargoEnv = "AARCH64_LINUX_ANDROID"; CcEnv = "aarch64_linux_android" }
    "x86_64-linux-android"  = @{ Abi = "x86_64";    ClangPrefix = "x86_64-linux-android$MinSdk";  CargoEnv = "X86_64_LINUX_ANDROID";  CcEnv = "x86_64_linux_android" }
}

$JniLibsRoot = Join-Path $AndroidRoot "app\src\main\jniLibs"
$BindingsOut = Join-Path $AndroidRoot "app\src\main\java"
New-Item -ItemType Directory -Force -Path $JniLibsRoot | Out-Null
New-Item -ItemType Directory -Force -Path $BindingsOut | Out-Null

$FirstSoPath = $null

Push-Location $RepoRoot
try {
    foreach ($Target in $Targets) {
        $Info = $TargetAbiMap[$Target]
        if (-not $Info) { throw "Unsupported target: $Target" }

        $ClangCmd = Join-Path $ToolchainBin "$($Info.ClangPrefix)-clang.cmd"
        $ArExe = Join-Path $ToolchainBin "llvm-ar.exe"
        if (-not (Test-Path $ClangCmd)) { throw "Clang wrapper not found: $ClangCmd" }

        Write-Host "`nBuilding yt-core-ffi for $Target ($($Info.Abi))..." -ForegroundColor Green

        $EnvCmd = @(
            "set `"CARGO_TARGET_$($Info.CargoEnv)_LINKER=$ClangCmd`"",
            "set `"CC_$($Info.CcEnv)=$ClangCmd`"",
            "set `"AR_$($Info.CcEnv)=$ArExe`"",
            "set `"RANLIB_$($Info.CcEnv)=$(Join-Path $ToolchainBin 'llvm-ranlib.exe')`"",
            "set `"TARGET_CC=$ClangCmd`"",
            "set `"TARGET_AR=$ArExe`"",
            "set `"BINDGEN_EXTRA_CLANG_ARGS=--sysroot=$(Join-Path $NdkHome 'toolchains\llvm\prebuilt\windows-x86_64\sysroot')`""
        ) -join " && "

        $BuildCmd = if ($VcVars) {
            "call `"$VcVars`" >NUL && $EnvCmd && cargo build -p yt-core-ffi --lib --target $Target $CargoProfileFlag"
        } else {
            "$EnvCmd && cargo build -p yt-core-ffi --lib --target $Target $CargoProfileFlag"
        }

        cmd /c $BuildCmd
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed for $Target" }

        $SoSrc = Join-Path $RepoRoot "target\$Target\$ProfileDir\libyt_core_ffi.so"
        $AbiDir = Join-Path $JniLibsRoot $Info.Abi
        New-Item -ItemType Directory -Force -Path $AbiDir | Out-Null
        Copy-Item -Force $SoSrc (Join-Path $AbiDir "libyt_core_ffi.so")
        Write-Host "Copied -> $AbiDir\libyt_core_ffi.so" -ForegroundColor Gray

        if (-not $FirstSoPath) { $FirstSoPath = $SoSrc }
    }

    Write-Host "`nGenerating Kotlin UniFFI bindings..." -ForegroundColor Green
    $BindgenLib = $FirstSoPath
    if ($Profile -eq "release") {
        # Release builds enable `strip = true`, which removes `.symtab` metadata needed by uniffi-bindgen.
        $HostLibCmd = if ($VcVars) {
            "call `"$VcVars`" >NUL && cargo build -p yt-core-ffi --lib --locked"
        } else {
            "cargo build -p yt-core-ffi --lib --locked"
        }
        cmd /c $HostLibCmd
        if ($LASTEXITCODE -ne 0) { throw "host yt-core-ffi debug build failed" }
        $BindgenLib = Join-Path $RepoRoot "target\debug\yt_core_ffi.dll"
    }

    $BindgenCmd = if ($VcVars) {
        "call `"$VcVars`" >NUL && cargo run -p yt-core-ffi --bin uniffi-bindgen --locked -- generate --library `"$BindgenLib`" --language kotlin --out-dir `"$BindingsOut`""
    } else {
        "cargo run -p yt-core-ffi --bin uniffi-bindgen --locked -- generate --library `"$BindgenLib`" --language kotlin --out-dir `"$BindingsOut`""
    }

    cmd /c $BindgenCmd
    if ($LASTEXITCODE -ne 0) { throw "uniffi-bindgen failed" }
    if (-not (Test-Path (Join-Path $BindingsOut "uniffi\yt_core_ffi\yt_core_ffi.kt"))) {
        throw "uniffi-bindgen did not emit yt_core_ffi.kt"
    }

    Write-Host "`nRust Android build & Kotlin bindings complete!" -ForegroundColor Cyan
} finally {
    Pop-Location
}
