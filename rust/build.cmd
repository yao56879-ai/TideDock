@echo off
setlocal
pushd "%~dp0" || exit /b 1
set "CARGO_TARGET_DIR=%CD%\target"
cargo test --locked --bin TideDock || goto fail
cargo build --locked --release --bin TideDock || goto fail
if not exist "..\Dock" mkdir "..\Dock" || goto fail
copy /y "target\release\TideDock.exe" "..\Dock\TideDock.exe" >nul || goto fail
echo Built Dock\TideDock.exe (Rust)
popd
exit /b 0
:fail
popd
exit /b 1
