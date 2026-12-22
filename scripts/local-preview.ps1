# Run from the workspace root with PowerShell 7. No credential or signing operations.
$ErrorActionPreference = "Stop"
Set-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
function Invoke-CheckedBuild([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program failed with exit code $LASTEXITCODE" }
}
Invoke-CheckedBuild pnpm @("install","--frozen-lockfile")
Invoke-CheckedBuild pnpm @("lint")
Invoke-CheckedBuild pnpm @("test")
Invoke-CheckedBuild node @("--test","scripts/publish-beta.test.mjs")
Invoke-CheckedBuild pnpm @("build:prod")
Invoke-CheckedBuild cargo @("fmt","--all","--","--check")
Invoke-CheckedBuild cargo @("clippy","--locked","--workspace","--all-targets","--","-D","warnings")
Invoke-CheckedBuild cargo @("clippy","--locked","-p","zmail-core","--tests","--features","live-self-check","--","-D","warnings")
Invoke-CheckedBuild cargo @("test","--locked","--workspace")
Invoke-CheckedBuild cargo @("check","--locked","--workspace")
$metadata = cargo metadata --no-deps --locked --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw "Cannot read Cargo metadata" }
$version = ($metadata.packages | Where-Object name -eq "zmail").version
if (!$version -or ($metadata.packages | Where-Object version -ne $version) -or
    (Get-Content -LiteralPath src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).version -ne $version -or
    (Get-Content -LiteralPath package.json -Raw | ConvertFrom-Json).version -ne $version) { throw "Inconsistent versions" }
$release = Join-Path $metadata.target_directory "release"
$build = cargo build --workspace --exclude zmail-verify --locked --features custom-protocol --release --message-format json-render-diagnostics
if ($LASTEXITCODE -ne 0) { throw "Release build failed" }
$bins = $build | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object { $_.reason -eq "compiler-artifact" -and $_.executable -and $_.target.name -in @("zmail","zmail-mcp") }
if (@($bins).Count -ne 2) { throw "Missing application or MCP server" }
$checks = foreach ($bin in $bins) {
    $name = $bin.target.name
    $original = [IO.Path]::GetFullPath($bin.executable)
    if ($original -ne [IO.Path]::GetFullPath((Join-Path $release "$name.exe"))) { throw "Unexpected target $name" }
    $stream = [IO.File]::OpenRead($original)
    try {
        $pe = [IO.BinaryReader]::new($stream)
        $stream.Position = 60
        $stream.Position = $pe.ReadInt32()
        if ($pe.ReadUInt32() -ne 0x4550 -or $pe.ReadUInt16() -ne 0x8664) { throw "Expected x64 PE" }
    } finally { $stream.Dispose() }
    $info = (Get-Item -LiteralPath $original).VersionInfo
    $product = if ($name -eq "zmail") { "ZMail" } else { "ZMail MCP" }
    if ($info.ProductName -cne $product -or $info.ProductVersion -cne $version -or $info.FileVersion -cne $version) {
        throw "Unexpected PE name or version for $name"
    }
    $digest = (Get-FileHash -LiteralPath $original -Algorithm SHA256).Hash
    $copy = Join-Path $release "$name-v$version.exe"
    if (Test-Path -LiteralPath $copy) {
        if ((Get-FileHash -LiteralPath $copy).Hash -ne $digest) { throw "Existing preview differs. Preserve it and use a new version." }
    } else { Copy-Item -LiteralPath $original -Destination $copy }
    if ((Get-FileHash -LiteralPath $copy -Algorithm SHA256).Hash -ne $digest) { throw "Hash mismatch" }
    $status = (Get-AuthenticodeSignature -FilePath $copy).Status
    if ($status -notin @("NotSigned","Valid")) { throw "Unexpected publisher signature state $status" }
    Write-Host "Windows x64 local preview $copy - Authenticode $status"
    "$digest  $name-v$version.exe"
}
$manifest = Join-Path $release "zmail-v$version.sha256"
if ((Test-Path -LiteralPath $manifest) -and (Compare-Object (Get-Content -LiteralPath $manifest) $checks)) { throw "Existing checksum manifest differs" }
$checks | Set-Content -LiteralPath $manifest -Encoding utf8NoBOM
Invoke-CheckedBuild cargo @("test","--locked","-p","zmail-mcp","--test","stdio","versioned_windows_preview","--","--exact","--ignored")
$checks
