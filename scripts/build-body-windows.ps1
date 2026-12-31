# Builds his body for Windows, on Windows with Rust and Visual Studio's build tools: body/bin/pixi-windows.exe, one file for x64
# that needs nothing installed (Windows on ARM runs it emulated), and its SHA-256 beside it.
#
#   powershell -File scripts/build-body-windows.ps1
$ErrorActionPreference = 'Stop'
$name = 'pixi-windows.exe'
Push-Location (Join-Path $PSScriptRoot '../body')
try {
	cargo build --release --locked --target x86_64-pc-windows-msvc
	if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
	New-Item -ItemType Directory -Force bin | Out-Null
	Copy-Item -Force target/x86_64-pc-windows-msvc/release/desktop-creature.exe "bin/$name"
	$hash = (Get-FileHash -Algorithm SHA256 "bin/$name").Hash.ToLower()
	[IO.File]::WriteAllText((Join-Path $PWD "bin/$name.sha256"), "$hash  $name`n")
	"$hash  $name"
} finally {
	Pop-Location
}
