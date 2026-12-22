# Run only inside a clean Actions checkout. Never create a version-bump commit.
param([Parameter(Mandatory)][ValidateRange(1, 2147483647)][int]$Number)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_REPOSITORY_ID -ne '1507590309' -or $env:GITHUB_REF -cne 'refs/heads/main' -or
    $env:GITHUB_EVENT_NAME -cne 'push' -or $env:GITHUB_RUN_NUMBER -ne "$Number") {
    throw 'Only a push to the upstream main branch can prepare a beta.'
}
if ($env:ZMAIL_SIGNPATH_STATE -cnotin 'preparing','pending') { throw 'Pre-release exception inactive.' }
$pin = (Get-FileHash -LiteralPath 'docs/zmail.pub').Hash
if ($pin -ne $env:ZMAIL_PUBLIC_KEY_SHA256) { throw 'Untrusted public key.' }
$base = (Get-Content -LiteralPath package.json -Raw | ConvertFrom-Json).version
if ($base -cnotmatch '^0\.2\.(0|[1-9][0-9]*)-beta\.1$' -or [int]$Matches[1] -lt 4) {
    throw 'Only 0.2.x beta versions starting from 0.2.4-beta.1 are authorized.'
}
$version = $base -replace '\.1$', ".$Number"
foreach ($file in 'package.json','src-tauri/tauri.conf.json','Cargo.toml','Cargo.lock') {
    $original = [IO.File]::ReadAllText((Resolve-Path $file))
    $field = if ($file -like '*.json') { '"version"\s*:\s*' } else { 'version\s*=\s*' }
    if ($file -eq 'Cargo.lock') {
        $field = 'name = "zmail(?:-core|-mcp|-verify)?"\r?\n' + $field
    }
    $pattern = '(?m)^([ \t]*' + $field + '")' + [regex]::Escape($base) + '"'
    $required = if ($file -eq 'Cargo.lock') { 4 } else { 1 }
    if ([regex]::Matches($original, $pattern).Count -ne $required) { throw "Version mismatch in $file" }
    $updated = [regex]::Replace($original, $pattern, { param($m) $m.Groups[1].Value + $version + '"' })
    [IO.File]::WriteAllText((Resolve-Path $file), $updated)
}
"version=$version" >> $env:GITHUB_OUTPUT
Write-Host "Preparing ZMail v$version for $env:GITHUB_SHA"
