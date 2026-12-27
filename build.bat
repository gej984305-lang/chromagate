@echo off
cargo build --release || exit /b 1
copy /y target\release\chromagate.exe .
