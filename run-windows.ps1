[CmdletBinding()]
param(
    [string]$ToolchainBin = (Join-Path $env:LOCALAPPDATA 'NeighbourOnLinuxTools\llvm-mingw-20261202-msvcrt-x86_64\bin'),
    [switch]$Release,
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$GameArgs
)

$ErrorActionPreference = 'Stop'
if (-not (Test-Path -LiteralPath (Join-Path $ToolchainBin 'x86_64-w64-mingw32-clang.exe'))) {
    throw 'LLVM-MinGW was not found. Pass -ToolchainBin with its bin directory; see docs/BUILDING_WINDOWS.md.'
}

$previousPath = $env:PATH
$previousFlags = $env:RUSTFLAGS
$previousLinker = $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER
$previousCompiler = $env:CC_x86_64_pc_windows_gnu
$previousArchiver = $env:AR_x86_64_pc_windows_gnu
try {
    $env:PATH = "$ToolchainBin;$previousPath"
    $env:RUSTFLAGS = "$previousFlags -Clink-self-contained=yes".Trim()
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = 'x86_64-w64-mingw32-clang'
    $env:CC_x86_64_pc_windows_gnu = 'x86_64-w64-mingw32-clang'
    $env:AR_x86_64_pc_windows_gnu = 'llvm-ar'
    $cargoArguments = @('+stable-x86_64-pc-windows-gnu', 'run', '--locked', '--manifest-path', (Join-Path $PSScriptRoot 'app\Cargo.toml'))
    if ($Release) { $cargoArguments += '--release' }
    if ($GameArgs.Count) { $cargoArguments += '--'; $cargoArguments += $GameArgs }
    & cargo @cargoArguments
    $result = $LASTEXITCODE
}
finally {
    $env:PATH = $previousPath
    $env:RUSTFLAGS = $previousFlags
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = $previousLinker
    $env:CC_x86_64_pc_windows_gnu = $previousCompiler
    $env:AR_x86_64_pc_windows_gnu = $previousArchiver
}
exit $result
