# This step is restricted to the upstream main branch's protected signing job.
param(
    [Parameter(Mandatory)][string]$Directory,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$Notices
)
$ErrorActionPreference = 'Stop'
if ($env:ZMAIL_SIGNPATH_STATE -cnotin 'preparing','pending' -or
    $Version -cnotmatch '^0\.2\.([1-9][0-9]*|0)-beta\.[1-9][0-9]*$' -or [int]$Matches[1] -lt 4) {
    throw 'The Windows pre-release exception does not cover this version.'
}
if (!$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -or
    !($env:TAURI_SIGNING_PRIVATE_KEY -xor $env:TAURI_SIGNING_PRIVATE_KEY_PATH)) {
    throw 'Exactly one protected signing key and its password are required.'
}
if ((Get-FileHash -LiteralPath docs/zmail.pub).Hash -ne $env:ZMAIL_PUBLIC_KEY_SHA256) {
    throw 'Untrusted signing key pin'
}
$Directory = (Resolve-Path -LiteralPath $Directory).Path
$stem = "ZMail-v$Version-windows-x64"
$archive = Join-Path $Directory "$stem.zip"
$manifest = Join-Path $Directory "$stem.sha256"
$files = @("zmail-v$Version.exe","zmail-mcp-v$Version.exe")
$checks = foreach ($name in $files) {
    $path = Join-Path $Directory $name
    if ((Get-AuthenticodeSignature -LiteralPath $path).Status -ne 'NotSigned') {
        throw "Unexpected Windows signature state on $name"
    }
    "$( (Get-FileHash -LiteralPath $path).Hash )  $name"
}
if (Compare-Object (Get-Content -LiteralPath (Join-Path $Directory "zmail-v$Version.sha256")) $checks) {
    throw 'Preview checksums do not match the build'
}
function Invoke-ZMailSign([string]$Path) {
    if (Test-Path -LiteralPath "$Path.sig") { throw 'Refusing to replace a signature' }
    & node ./node_modules/@tauri-apps/cli/tauri.js signer sign --app-version $Version $Path *> $null
    if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath "$Path.sig" -PathType Leaf)) {
        throw 'Tauri signing failed'
    }
}
if ((Test-Path -LiteralPath $archive) -or (Test-Path -LiteralPath $manifest)) {
    throw 'Refusing to replace a release'
}
try {
    foreach ($name in $files) { Invoke-ZMailSign (Join-Path $Directory $name) }
    $zip = [IO.Compression.ZipFile]::Open($archive, 'Create')
    try {
        $members = @{
            'LICENSE.txt' = 'LICENSE'
            'THIRD-PARTY.txt' = $Notices
            'shadcn-LICENSE.txt' = 'src/shadcn/LICENSE.md'
        }
        foreach ($name in $files) {
            $members[$name] = Join-Path $Directory $name
            $members["$name.sig"] = Join-Path $Directory "$name.sig"
        }
        foreach ($item in $members.GetEnumerator()) {
            $path = (Resolve-Path -LiteralPath $item.Value).Path
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $path, $item.Key)
        }
    } finally { $zip.Dispose() }
    Invoke-ZMailSign $archive
} finally {
    $env:TAURI_SIGNING_PRIVATE_KEY = $null
    $env:TAURI_SIGNING_PRIVATE_KEY_PATH = $null
    $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = $null
}
$checks += "$((Get-FileHash -LiteralPath $archive).Hash)  $stem.zip"
$checks | Set-Content -LiteralPath $manifest -Encoding utf8NoBOM
