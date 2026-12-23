@echo off
chcp 65001 >nul
title Build Bli.exe

where cargo >nul 2>nul
if errorlevel 1 (
  echo [!] cargo tidak ditemukan.
  echo.
  echo     Pasang Rust dulu dari https://rustup.rs (pilih default),
  echo     buka jendela Command Prompt BARU, lalu jalankan file ini lagi.
  echo.
  pause
  exit /b 1
)

echo [*] Membangun Bli.exe (mode release)...
echo     (build pertama memakan waktu beberapa menit)
echo.
cargo build --release
if errorlevel 1 (
  echo.
  echo [!] Gagal membangun. Pastikan "Desktop development with C++"
  echo     dari Visual Studio Build Tools sudah terpasang.
  pause
  exit /b 1
)

echo.
echo [OK] Selesai!
echo      Hasil: target\release\Bli.exe
echo.
echo      Catatan: build MSVC tidak butuh WebView2Loader.dll
echo      (loader sudah tertanam di dalam exe).
echo.
pause
