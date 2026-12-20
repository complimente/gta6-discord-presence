$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }

    $dll = Join-Path $root 'target/release/gta6_discord_presence.dll'
    $asi = Join-Path $root 'target/release/gta6_discord_presence.asi'
    $repoAsi = Join-Path $root 'gta6_discord_presence.asi'
    if (-not (Test-Path -LiteralPath $dll)) { throw "Expected build output not found: $dll" }
    Copy-Item -LiteralPath $dll -Destination $asi -Force
    Copy-Item -LiteralPath $asi -Destination $repoAsi -Force
    Write-Host "Built: $asi"
    Write-Host "Repository binary copy: $repoAsi"
}
finally {
    Pop-Location
}
