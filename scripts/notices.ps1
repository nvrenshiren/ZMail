param([Parameter(Mandatory)][string]$OutputPath)
$ErrorActionPreference = 'Stop'
$packages = cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Cannot resolve Rust licenses' }
$frontend = pnpm licenses list --prod --json | ConvertFrom-Json -AsHashtable
if ($LASTEXITCODE) { throw 'Cannot resolve frontend licenses' }
$items = @{}
function Add-Notice([string]$Id, [string]$License, [string]$Source, [string]$Folder) {
    $texts = @(Get-ChildItem -LiteralPath $Folder -File | Where-Object Name -Match '^(LICENSE|COPYING|UNLICENSE|LICENCE|NOTICE)([-._ ].*)?$')
    if (Test-Path -LiteralPath (Join-Path $Folder 'LICENSES') -PathType Container) {
        $texts += Get-ChildItem -LiteralPath (Join-Path $Folder 'LICENSES') -File -Filter '*.txt'
    }
    if (!$texts.Count) {
        # Some packaged crates omit their workspace-level license files.
        $fallback = switch -Regex ($Id) {
            '^webview2-com' { 'docs/licenses/webview2-com.txt' }
            '^alloc-stdlib@' { 'docs/licenses/alloc-stdlib.txt' }
            '^imap-proto@' { 'docs/licenses/imap-proto.txt' }
            '^tauri-plugin@' { 'docs/licenses/tauri-plugin.txt' }
            '^selectors@' { $script:mpl }
            '^@napi-rs/canvas-' { $script:canvas }
            default { throw "No license file found for $Id" }
        }
        $texts = @(Get-Item -LiteralPath $fallback)
    }
    $content = foreach ($text in $texts | Sort-Object Name) { [IO.File]::ReadAllText($text.FullName).Trim() }
    $items[$Id] = @($Id, $License, $Source) + $content
}
$mpl = $packages.packages | Where-Object license -eq 'MPL-2.0' | ForEach-Object {
    Get-ChildItem -LiteralPath (Split-Path $_.manifest_path) -File -Filter 'LICENSE*' | Where-Object Length -gt 12000
} | Select-Object -First 1 -ExpandProperty FullName
foreach ($p in $packages.packages | Where-Object source) {
    Add-Notice "$($p.name)@$($p.version)" $p.license "https://crates.io/api/v1/crates/$($p.name)/$($p.version)/download" (Split-Path $p.manifest_path)
}
$canvasDir = ($frontend['MIT'] | Where-Object name -eq '@napi-rs/canvas').paths[0]
$canvas = Get-ChildItem -LiteralPath $canvasDir -File -Filter 'LICENSE*' | Select-Object -First 1 -ExpandProperty FullName
foreach ($group in $frontend.Values) {
    foreach ($p in $group) {
        foreach ($dir in $p.paths) {
            $v = (Get-Content -Raw -LiteralPath (Join-Path $dir 'package.json') | ConvertFrom-Json -AsHashtable).version
            Add-Notice "$($p.name)@$v" $p.license "https://www.npmjs.com/package/$($p.name)/v/$v" $dir
        }
    }
}
$notices = @('Third-party notices for ZMail (includes build dependencies).', 'Original sources for unmodified MPL components are available at the corresponding crate download links.')
foreach ($id in ($items.Keys | Sort-Object)) { $notices += @('', '----------------------------------------') + $items[$id] }
$notices | Set-Content -LiteralPath $OutputPath -Encoding utf8NoBOM
Write-Host "Notices for $($items.Count) dependency versions"
