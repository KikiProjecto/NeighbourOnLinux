# Windows development

Linux Cargo and Flatpak builds retain their existing workflow. On Windows, a normal MSVC Rust installation needs Visual C++ Build Tools available in its environment. The alternative used for this integration pass is Rust's GNU host toolchain with portable LLVM-MinGW; no global compiler or PATH change is required.

Install the Rust host tools once:

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal --component rustfmt,clippy
```

Download and extract the **MSVCRT x86_64** Windows archive from the official [LLVM-MinGW releases](https://github.com/mstorsjo/llvm-mingw/releases). `run-windows.ps1` defaults to `llvm-mingw-20261202-msvcrt-x86_64\bin` under `%LOCALAPPDATA%\NeighbourOnLinuxTools`; it checks that the compiler exists, but does not download or checksum-verify the distribution. Other locations can be passed explicitly:

```powershell
.\run-windows.ps1 -ToolchainBin 'C:\tools\llvm-mingw\bin'
.\run-windows.ps1 -GameArgs '--low-graphics'
```

The script selects the GNU host, points C and Rust linking at LLVM-MinGW, and enables Rust's bundled CRT/runtime libraries with `-Clink-self-contained=yes`. This last flag supplies the GCC unwind libraries expected by the GNU Rust distribution. It restores the caller's environment when the game exits. The project does not download compilers or assets when the game launches.

For direct checks in a PowerShell session, set the same environment before invoking Cargo:

```powershell
$env:PATH = 'C:\tools\llvm-mingw\bin;' + $env:PATH
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = 'x86_64-w64-mingw32-clang'
$env:CC_x86_64_pc_windows_gnu = 'x86_64-w64-mingw32-clang'
$env:AR_x86_64_pc_windows_gnu = 'llvm-ar'
$env:RUSTFLAGS = '-Clink-self-contained=yes'
cargo +stable-x86_64-pc-windows-gnu test --manifest-path app/Cargo.toml --locked
cargo +stable-x86_64-pc-windows-gnu clippy --manifest-path app/Cargo.toml --locked --all-targets -- -D warnings
cargo +stable-x86_64-pc-windows-gnu build --manifest-path app/Cargo.toml --locked
```

These instructions describe the build setup. The dated integration record in [POLISH_CHECKS.md](POLISH_CHECKS.md) distinguishes checks actually completed from remaining Linux packaging and visual/performance validation.

On December 3, 2026, this Windows GNU setup passed formatting, Clippy with
`--all-targets -- -D warnings`, all 258 tests in 7.05 seconds, the locked build
and self-test (4,960 pieces, 974 colliders, 43 room volumes). All 25 normal-preset
1280×720 PNG captures and a 120-frame quiet native smoke run exited successfully
on Intel UHD Vulkan, driver 101.7040. A low-preset storm capture and 120-frame quiet
smoke run also passed. See the [capture gallery](screenshots/README.md) and
[INTERACTIONS.md](INTERACTIONS.md) for the known Equipment inspection visibility
issue; capture completion does not establish visible tool geometry. Subjective
audio/motion review, a complete manual playthrough, current performance and
Linux/Flatpak validation remain unchecked. Original game assets are not bundled.
