# Deploy script cho ChinHuei Composite Workflow Backend (Cô lập hoàn toàn với cloudflare/ License API)
param(
    [switch]$LocalOnly
)

$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

Write-Host "=== 1. Chay unit tests Rust cho chinhuei_workflow_server ===" -ForegroundColor Cyan
cargo test --workspace
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "=== 2. Build Cloudflare Worker WASM (worker-build --release) ===" -ForegroundColor Cyan
Push-Location "crates\chinhuei_workflow_server"
worker-build --release
$wbCode = $LASTEXITCODE
Pop-Location
if ($wbCode -ne 0) { exit $wbCode }

if ($LocalOnly) {
    Write-Host "Build local OK. Dung lai theo co -LocalOnly." -ForegroundColor Green
    exit 0
}

Write-Host "=== 3. Ap dung D1 migrations remote ===" -ForegroundColor Cyan
npx wrangler d1 migrations apply chinhuei-workflow-db --remote
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "=== 4. Deploy Worker chinhuei-workflow-api ===" -ForegroundColor Cyan
npx wrangler deploy
