# One command for each job. Usage: ./dev.ps1 build | test | check | release | notices | install | enable | uninstall
param([ValidateSet('build', 'test', 'check', 'release', 'notices', 'install', 'enable', 'uninstall')][string]$Job = 'test')
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

# language : class id : profile id. Must match crates/keyboard/src/lib.rs (a test checks this).
$Tip = '0845:{3C27F1DC-4B61-4026-A548-39035208596E}{7F5A8D06-9974-4867-BB32-197D20E9545F}'
$Dll = "$PSScriptRoot\target\release\bangla_tsf.dll"
$Settings = "$PSScriptRoot\target\release\shobdo-settings.exe"
$Setup = "$PSScriptRoot\target\release\shobdo-setup.exe"

# This PC has Rust inside .tools and no Visual C++. Elsewhere plain cargo is used.
if (Test-Path .tools\cargo\bin\cargo.exe) {
    $t = "$PSScriptRoot\.tools"
    $gnu = "$t\rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained"
    $env:RUSTUP_HOME = "$t\rustup"; $env:CARGO_HOME = "$t\cargo"
    $env:PATH = "$t\dlltool-shim;$t\cargo\bin;$gnu;$env:PATH"
    $env:CARGO_ENCODED_RUSTFLAGS = "-Clinker=$($t -replace '\\', '/')/linker-shim/linker.exe", '-Clinker-flavor=ld', '-Clink-self-contained=yes' -join [char]0x1f
}

function Invoke-Cargo {
    cargo @args
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}

# Files for other people must not name folders of the PC they were built on.
function Hide-Folders {
    $flags = @($env:CARGO_ENCODED_RUSTFLAGS -split [char]0x1f | Where-Object { $_ })
    $cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$HOME\.cargo" }
    foreach ($folder in "$cargo=cargo", "$PSScriptRoot=shobdo") {
        $flag = "--remap-path-prefix=$folder"
        if ($flags -notcontains $flag) { $flags += $flag }
    }
    # Microsoft's linker can add one more protection, and must not leave us needing its runtime files.
    if ((rustc -vV) -match '^host: .*-msvc$') { $flags += '-Ccontrol-flow-guard', '-Ctarget-feature=+crt-static' }
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
}

# "--crate-type cdylib" matters: with the test library included, Rust skips whole-program
# optimisation and the DLL keeps unused code, networking included.
function Build-All {
    Hide-Folders
    Invoke-Cargo rustc --locked --release -p bangla_tsf --crate-type cdylib
    Invoke-Cargo build --locked --release -p settings --bin shobdo-settings
    # The installer carries the two files above, the licences, and itself without files to remove Shobdo later.
    Invoke-Cargo build --locked --release -p setup
    $env:SHOBDO_PAYLOAD = "$PSScriptRoot\target\payload" -replace '\\', '/'
    $null = New-Item -ItemType Directory -Force $env:SHOBDO_PAYLOAD
    Copy-Item $Dll, $Settings, $Setup $env:SHOBDO_PAYLOAD -Force
    $text = foreach ($name in 'LICENSE', 'THIRD-PARTY-NOTICES.txt') { [IO.File]::ReadAllText("$PSScriptRoot\$name") }
    [IO.File]::WriteAllText("$env:SHOBDO_PAYLOAD/Licences.txt", ($text -join "`r`n`r`n"), (New-Object Text.UTF8Encoding $true))
    Invoke-Cargo build --locked --release -p setup --features payload
}

function Test-Limits([string[]]$Names) {
    Invoke-Cargo test --locked --release -p bangla_tsf --test limits '--' --ignored --nocapture --test-threads 1 @Names
}

# Adds the keyboard to (or removes it from) the signed-in user's list. Needs no admin rights.
function Set-UserKeyboard([uint32]$Flags) {
    $input_dll = Add-Type -PassThru -Namespace Bangla -Name Input -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("input.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)]
public static extern bool InstallLayoutOrTip(string profile, uint flags);
'@
    $input_dll::InstallLayoutOrTip($Tip, $Flags)
}

# The installer is a window program, so PowerShell would not wait for it by itself.
function Invoke-Setup([string[]]$How) {
    $p = Start-Process $Setup -ArgumentList $How -Wait -PassThru
    if ($p.ExitCode) { throw "Setup failed with code $($p.ExitCode)." }
}

switch ($Job) {
    'build' { Build-All; Get-Item $Dll, $Settings, $Setup | Select-Object FullName, Length }
    'test' { Invoke-Cargo test --locked --workspace }
    'check' {
        Invoke-Cargo test --locked --workspace
        Build-All
        Test-Limits
    }
    # For GitHub: its PCs are too uneven to measure speed.
    'release' {
        Build-All
        Test-Limits 'the_file_is_small', 'windows_can_load_it'
        Get-Item $Setup | Get-FileHash | Select-Object Hash, Path
    }
    'notices' { foreach ($for in 'windows', 'mac') { python -X utf8 tools/notices.py $for; if ($LASTEXITCODE) { exit $LASTEXITCODE } } }
    'install' {
        if (-not (Test-Path $Setup)) { throw 'Run ./dev.ps1 build first.' }
        Invoke-Setup '--quiet'
        'Installed. Press Win+Space and choose "Shobdo". Restart apps that were already open.'
    }
    # Only the last step of install: puts Shobdo in the signed-in user's keyboard list.
    'enable' {
        if (-not (Set-UserKeyboard 0)) { throw 'Windows did not add it to your keyboards.' }
        'Added. Press Win+Space and choose "Shobdo".'
    }
    'uninstall' {
        Invoke-Setup '--uninstall', '--quiet'
        'Uninstalled.'
    }
}
