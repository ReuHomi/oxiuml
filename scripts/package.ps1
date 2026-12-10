$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Set-Location $root

$metadataJson = cargo metadata --locked --no-deps --format-version 1
if ($LASTEXITCODE -ne 0) { throw "cargo metadata failed (exit $LASTEXITCODE)." }
$metadata = $metadataJson | ConvertFrom-Json
$package = $metadata.packages | Where-Object { $_.name -eq 'oxiuml' } | Select-Object -First 1
$targetDirectory = $metadata.target_directory
if (-not $package) { throw 'Cargo package oxiuml was not found.' }
$version = $package.version
cargo build --locked -p oxiuml --release
if ($LASTEXITCODE -ne 0) { throw "cargo build failed (exit $LASTEXITCODE)." }

$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Path $dist -Force | Out-Null
$name = "oxiuml-$version-windows-x86_64"
$stage = Join-Path $dist $name
if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
New-Item -ItemType Directory -Path $stage | Out-Null
Copy-Item (Join-Path $targetDirectory 'release\oxiuml.exe') $stage
Copy-Item (Join-Path $root 'README.md') $stage
Copy-Item (Join-Path $root 'LICENSE') $stage
$archive = Join-Path $dist "$name.zip"
if (Test-Path -LiteralPath $archive) { Remove-Item -LiteralPath $archive -Force }
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $archive -CompressionLevel Optimal
$zipBytes = (Get-Item -LiteralPath $archive).Length
$exeBytes = (Get-Item -LiteralPath (Join-Path $stage 'oxiuml.exe')).Length
Write-Output ("ZIP: {0:N2} MiB ({1:N0} bytes)" -f ($zipBytes / 1MB), $zipBytes)
Write-Output ("EXE: {0:N2} MiB ({1:N0} bytes)" -f ($exeBytes / 1MB), $exeBytes)
Write-Output "Created $archive"
