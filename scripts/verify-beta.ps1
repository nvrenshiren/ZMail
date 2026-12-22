# Always run from an independently trusted source checkout, never from the downloaded ZIP.
param(
    [Parameter(Mandatory)][string]$Directory,
    [Parameter(Mandatory)][ValidatePattern('^0\.2\.[0-9]+-beta\.[1-9][0-9]*$')][string]$Version
)
$ErrorActionPreference = 'Stop'
$Directory = (Resolve-Path -LiteralPath $Directory).Path
$stem = "ZMail-v$Version-windows-x64"
$archive = Join-Path $Directory "$stem.zip"
$manifest = Join-Path $Directory "$stem.sha256"
$files = @("zmail-v$Version.exe","zmail-mcp-v$Version.exe")
function Confirm-ZMailSignature([string]$Path) {
    & cargo run --locked --quiet -p zmail-verify -- $Path "$Path.sig" $Version
    if ($LASTEXITCODE) { throw 'Invalid signature, name or version' }
}
Confirm-ZMailSignature $archive
$folder = [IO.Directory]::CreateTempSubdirectory('ZMail-verify-')
try {
    $zip = [IO.Compression.ZipFile]::OpenRead($archive)
    try {
        $expected = $files + @("$($files[0]).sig","$($files[1]).sig",'LICENSE.txt','THIRD-PARTY.txt','shadcn-LICENSE.txt')
        if (Compare-Object $expected @($zip.Entries.FullName) -CaseSensitive) { throw 'Unexpected archive entries' }
        foreach ($entry in $zip.Entries) {
            if ($entry.Length -le 0) { throw 'Empty file in archive' }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,(Join-Path $folder.FullName $entry.FullName))
        }
    } finally { $zip.Dispose() }
    $checks = @()
    foreach ($name in $files) {
        $path = Join-Path $folder.FullName $name
        Confirm-ZMailSignature $path
        $info = (Get-Item -LiteralPath $path).VersionInfo
        # The first published beta predates the shared SignPath product name.
        $product = if ($Version -ceq '0.2.4-beta.1' -and $name -eq $files[1]) { 'ZMail MCP' } else { 'ZMail' }
        if ($info.ProductName -cne $product -or $info.ProductVersion -cne $Version -or
            $info.FileVersion -cne $Version -or (Get-AuthenticodeSignature -LiteralPath $path).Status -ne 'NotSigned') {
            throw "Unexpected beta metadata or publisher signature on $name"
        }
        $hash = (Get-FileHash -LiteralPath $path).Hash
        $source = Join-Path $Directory $name
        if ((Test-Path -LiteralPath $source) -and (Get-FileHash -LiteralPath $source).Hash -ne $hash) {
            throw "Archive member differs from build output: $name"
        }
        $checks += "$hash  $name"
    }
    $checks += "$((Get-FileHash -LiteralPath $archive).Hash)  $stem.zip"
    if (Compare-Object (Get-Content -LiteralPath $manifest) $checks -CaseSensitive) { throw 'Manifest mismatch' }
    $checks
} finally {
    # Only files from the exact allowlist can enter this unique temporary folder.
    if ($folder.Parent.FullName -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath()) -and
        $folder.Name.StartsWith('ZMail-verify-')) {
        foreach ($file in $folder.GetFiles()) { $file.Delete() }
        $folder.Delete()
    }
}
