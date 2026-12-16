param(
    [Parameter(Mandatory = $true)]
    [string]$DesktopVersion,
    [string]$AndroidVersion = "",
    [switch]$SkipCargoCheck
)

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$Today = (Get-Date).ToUniversalTime().ToString("yyyy-MM-dd")

function Update-PackageTomlVersion {
    param([string]$RelPath, [string]$NewVer)
    $FullPath = Join-Path $RepoRoot $RelPath
    $Raw = [System.IO.File]::ReadAllText($FullPath)
    $Updated = [regex]::Replace(
        $Raw,
        '(?ms)(^\[package\].*?^version\s*=\s*")[^"]+(")',
        ('${1}' + $NewVer + '${2}'),
        1
    )
    if ($Updated -eq $Raw) {
        Write-Warning "No version change in $RelPath"
    } else {
        [System.IO.File]::WriteAllText($FullPath, $Updated)
        Write-Host "Updated $RelPath -> $NewVer" -ForegroundColor Green
    }
}

Update-PackageTomlVersion "Cargo.toml" $DesktopVersion
Update-PackageTomlVersion "crates\yt-core\Cargo.toml" $DesktopVersion
Update-PackageTomlVersion "crates\yt-core-ffi\Cargo.toml" $DesktopVersion

# AppImage metainfo
$AppDataPath = Join-Path $RepoRoot "appimage\metainfo\yt-rust.appdata.xml"
$AppData = [System.IO.File]::ReadAllText($AppDataPath)
if ($AppData -notmatch "version=`"$([regex]::Escape($DesktopVersion))`"") {
    $Entry = "    <release version=`"$DesktopVersion`" date=`"$Today`"/>"
    $AppData = $AppData -replace '(<releases>\r?\n)', "`$1$Entry`r`n"
    [System.IO.File]::WriteAllText($AppDataPath, $AppData)
    Write-Host "Updated appimage/metainfo/yt-rust.appdata.xml -> $DesktopVersion" -ForegroundColor Green
}

# Landing page static fallbacks
$DocsPath = Join-Path $RepoRoot "docs\index.html"
$Docs = [System.IO.File]::ReadAllText($DocsPath)
$DocsUpdated = [regex]::Replace(
    $Docs,
    '(data-version[^>]*>)v[0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?(<)',
    "`${1}v$DesktopVersion`${2}"
)
if ($DocsUpdated -ne $Docs) {
    [System.IO.File]::WriteAllText($DocsPath, $DocsUpdated)
    Write-Host "Updated docs/index.html fallback spans -> v$DesktopVersion" -ForegroundColor Green
}

# Optional Android versionName
if (-not [string]::IsNullOrWhiteSpace($AndroidVersion)) {
    $GradlePath = Join-Path $RepoRoot "android\app\build.gradle.kts"
    $Gradle = [System.IO.File]::ReadAllText($GradlePath)
    $GradleUpdated = [regex]::Replace(
        $Gradle,
        '(versionName\s*=\s*")[^"]+(")',
        "`${1}$AndroidVersion`${2}",
        1
    )
    if ($GradleUpdated -ne $Gradle) {
        [System.IO.File]::WriteAllText($GradlePath, $GradleUpdated)
        Write-Host "Updated android/app/build.gradle.kts -> $AndroidVersion" -ForegroundColor Green
    }
}

if (-not $SkipCargoCheck) {
    Push-Location $RepoRoot
    try {
        cargo check --workspace
        if ($LASTEXITCODE -ne 0) { throw "cargo check --workspace failed" }
    } finally {
        Pop-Location
    }
}

Write-Host "`nDone! Remember to add ## v$DesktopVersion to RELEASE_NOTES.md before tagging." -ForegroundColor Cyan
