$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$cargoManifest = Join-Path $repoRoot 'src-tauri/Cargo.toml'
$sidecar = Join-Path $repoRoot 'src-tauri/target/release/cupbox-mcp.exe'

foreach ($tool in @('cargo', 'rustc', 'npm')) {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) {
        throw "Required release tool '$tool' was not found in PATH. See README.md release prerequisites."
    }
}

$rustInfo = & rustc -vV
$hostLine = $rustInfo | Where-Object { $_ -match '^host: ' } | Select-Object -First 1
if (-not $hostLine -or $hostLine -notmatch 'x86_64-pc-windows-msvc') {
    throw 'This release script builds the x64 Windows MSVC installers. Use an x64 Windows MSVC Rust toolchain.'
}

Push-Location $repoRoot
try {
    Write-Host 'Building the Cupbox MCP stdio companion...'
    & cargo build --manifest-path $cargoManifest --release --bin cupbox-mcp
    if ($LASTEXITCODE -ne 0) { throw 'Building cupbox-mcp failed.' }
    if (-not (Test-Path -LiteralPath $sidecar -PathType Leaf)) {
        throw "Cargo did not produce the bundled MCP executable: $sidecar"
    }

    Write-Host 'Building MSI and NSIS installers...'
    & npm run tauri:build
    if ($LASTEXITCODE -ne 0) { throw 'Tauri installer build failed.' }

    $bundleRoot = Join-Path $repoRoot 'src-tauri/target/release/bundle'
    $artifacts = Get-ChildItem -LiteralPath $bundleRoot -Recurse -File |
        Where-Object { $_.Extension -in @('.msi', '.exe') }
    if (-not ($artifacts | Where-Object { $_.Extension -eq '.msi' })) {
        throw "MSI installer was not produced under $bundleRoot"
    }
    if (-not ($artifacts | Where-Object { $_.Extension -eq '.exe' -and $_.FullName -match '[\\/]nsis[\\/]' })) {
        throw "NSIS installer was not produced under $bundleRoot"
    }
    $wixManifest = Join-Path $repoRoot 'src-tauri/target/release/wix/x64/main.wxs'
    $nsisManifest = Join-Path $repoRoot 'src-tauri/target/release/nsis/x64/installer.nsi'
    foreach ($manifest in @($wixManifest, $nsisManifest)) {
        if (-not (Test-Path -LiteralPath $manifest) -or
            -not (Select-String -LiteralPath $manifest -SimpleMatch 'cupbox-mcp.exe' -Quiet)) {
            throw "Installer manifest does not include the MCP companion: $manifest"
        }
    }

    $sha256 = [System.Security.Cryptography.SHA256]::Create()
    try {
        $checksumLines = $artifacts | Sort-Object FullName | ForEach-Object {
            $stream = [System.IO.File]::OpenRead($_.FullName)
            try {
                $hash = [BitConverter]::ToString($sha256.ComputeHash($stream)).Replace('-', '')
                "{0}  {1}" -f $hash, $_.Name
            }
            finally {
                $stream.Dispose()
            }
        }
    }
    finally {
        $sha256.Dispose()
    }
    Set-Content -LiteralPath (Join-Path $bundleRoot 'SHA256SUMS.txt') -Value $checksumLines -Encoding utf8

    Write-Host ''
    Write-Host 'Release installers:'
    $artifacts | Sort-Object FullName | ForEach-Object {
        Write-Host (" - {0} ({1:N1} MB)" -f $_.FullName, ($_.Length / 1MB))
    }
    Write-Host 'Signing: not configured; installers are unsigned.'
}
finally {
    Pop-Location
}
