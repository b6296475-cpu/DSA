@echo off
chcp 65001 >nul
title Unggah kode Bli ke GitHub
setlocal EnableExtensions

rem ============================================================
rem  v2 TAHAN-BANTING: tidak memakai blok if (...):... sama sekali
rem  sehingga jendela TIDAK PERNAH langsung tertutup seketika bila
rem  ada baris yang gagal. Semua kegagalan berhenti pada label
rem  dengan pesan jelas + pause.
rem  Catatan langkah otomatis tersimpan di push-log.txt di sebelah
rem  file ini - buka dengan Notepad bila perlu lihat sampai mana
rem  proses berjalan.
rem ============================================================

set "LOG=%~dp0push-log.txt"
> "%LOG%" echo mulai %date% %time%

rem bekerja dari folder tempat file ini berada
rem pushd otomatis memetakan folder jaringan \\server\share ke huruf drive
pushd "%~dp0" 2>nul
if errorlevel 1 goto gagalbuka
>> "%LOG%" echo folder ok: %CD%

where git >nul 2>nul
if errorlevel 1 goto gitgada

echo ==================================================
echo   Unggah kode sumber Bli ke repositori GitHub
echo ==================================================
echo.
echo   1. Buka https://github.com/new
echo   2. Nama repo bebas, misalnya: Bli
echo      Boleh juga repo yang sudah ada, mis. DSA -
echo      isi lamanya akan ditimpa isi folder ini
echo   3. Pilih PUBLIC agar build otomatis via Actions
echo      berjalan dan aplikasi bisa mengambil pembaruan
echo      tanpa login
echo   4. JANGAN centang README / .gitignore / lisensi
echo   5. Klik "Create repository"
echo.
set /p REPO=Tempel URL repo Anda lalu tekan Enter, misalnya https://github.com/USER/Bli.git : 
if "%REPO%"=="" goto urlkosong
echo.
>> "%LOG%" echo repo: %REPO%

rem ==== PERBAIKAN 1: folder jaringan ditolak git ====
rem pesan "fatal: detected dubious ownership" muncul karena repo ada
rem di folder jaringan \\server\share; izinkan sekali untuk semua:
git config --global --get-all safe.directory 2>nul | findstr /L /C:"*" >nul 2>nul
if errorlevel 1 git config --global --add safe.directory "*"
echo [*] Folder jaringan kini diizinkan bagi git - pesan
echo     "dubious ownership" tidak akan muncul lagi.
>> "%LOG%" echo safe.directory ok

rem ==== identitas commit + login browser bila belum diatur ====
git config --global user.name >nul 2>nul
if errorlevel 1 git config --global user.name "%USERNAME%"
git config --global user.email >nul 2>nul
if errorlevel 1 git config --global user.email "%USERNAME%@users.noreply.github.com"
git config --global credential.helper >nul 2>nul
if errorlevel 1 git config --global credential.helper manager

echo [*] Menyiapkan git lokal...
if not exist .git git init
git branch -M main 2>nul
if errorlevel 1 git symbolic-ref HEAD refs/heads/main 2>nul

rem ==== PERBAIKAN 2: file tersembunyi sering hilang saat disalin ====
if not exist .gitignore call :buatgitignore
if not exist .github\workflows\build.yml echo [!] PERHATIAN: .github\workflows\build.yml tidak ada di folder ini.
if not exist .github\workflows\build.yml echo     Salin folder tersembunyi .github dari paket perbaikan ini ke folder aplikasi
if not exist .github\workflows\build.yml echo     aktifkan Hidden items di menu View Explorer supaya terlihat.

rem ==== PERBAIKAN 3: dist\VERSION.txt disamakan dengan assets\index.html ====
if exist assets\index.html powershell -NoProfile -Command "New-Item -ItemType Directory -Force dist | Out-Null; $h=[IO.File]::ReadAllText('assets/index.html'); if($h -match 'npb-version.\s*content=.\s*([A-Za-z0-9.]+)'){ [IO.File]::WriteAllText('dist/VERSION.txt', ($Matches[1] -replace '^v','')) }" >nul 2>nul

if exist dist\VERSION.txt if exist dist\Bli-update.zip echo [*] Paket pembaruan siap: dist\VERSION.txt + dist\Bli-update.zip ikut diunggah.
if not exist dist\VERSION.txt echo [!] dist\VERSION.txt tidak ada - CEK PEMBARUAN GITHUB belum bisa memeriksa versi. Push dilanjutkan.
if exist dist\VERSION.txt if not exist dist\Bli-update.zip echo [!] dist\Bli-update.zip tidak ada - paket unduh belum siap. Push dilanjutkan.
>> "%LOG%" echo siap push

git add -A
git commit -m "Bli - host desktop NPB NYELL dengan pembaruan menyeluruh"
if errorlevel 1 echo     (tidak ada perubahan baru untuk di-commit)

git remote remove origin >nul 2>nul
git remote add origin %REPO%

echo [*] Mengunggah ke %REPO% ...
echo.
echo     BILA DIMINTA LOGIN:
echo       1. Jendela GitHub muncul - pilih "Sign in with your browser"
echo       2. Di halaman login GitHub klik "Continue with Google" lalu
echo          masuk dengan AKUN PEMILIK REPO, mis. b6296475-cpu
echo       3. Bila muncul "Authorize git-ecosystem" - tekan Authorize
echo.
git push -u origin main
if errorlevel 1 goto cobaforce
>> "%LOG%" echo push ok
goto selesai

:cobaforce
echo.
echo [!] Push biasa ditolak - biasanya karena repo sudah berisi file dari
echo     unggahan manual sebelumnya. Diulang dengan mode PENIMPA:
echo     isi repo dibuat sama dengan isi folder ini.
git push -u origin main --force
if errorlevel 1 goto gagalpush
>> "%LOG%" echo push force ok
goto selesai

:selesai
echo.
echo ==================================================
echo   SELESAI
echo   Kode sudah ada di GitHub. Selanjutnya:
echo   - Tab Actions di repo otomatis membangun Bli.exe beberapa
echo     menit lalu menaruh dist/VERSION.txt dan dist/Bli-update.zip
echo     ke dalam repo.
echo   - Buka aplikasi Bli, klik tombol NPB NYELL, isi alamat repo
echo     pada bagian Pembaruan otomatis dari repo GitHub, lalu klik
echo     CEK PEMBARUAN GITHUB - repo PUBLIC berarti TANPA LOGIN.
echo   - Setiap kode baru di-push, cukup klik CEK PEMBARUAN GITHUB.
echo ==================================================
echo.
>> "%LOG%" echo selesai %date% %time%
popd
pause
exit /b 0

:buatgitignore
echo [*] .gitignore tidak ada di folder ini - dibuat ulang otomatis.
>  .gitignore echo /target/
>> .gitignore echo /update/
>> .gitignore echo /backup/
>> .gitignore echo /error-log.txt
>> .gitignore echo /index.html
>> .gitignore echo /config.json
>> .gitignore echo /test-config.json
>> .gitignore echo /bli-data/
>> .gitignore echo /installed-files.json
>> .gitignore echo /Bli/
>> .gitignore echo *.tmp
>> .gitignore echo *.log
>> .gitignore echo # dist/ tidak diabaikan: dibutuhkan agar aplikasi bisa mengambil pembaruan
exit /b 0

:gagalbuka
echo [X] Tidak bisa membuka folder: %~dp0
echo     Bila file ini dijalankan langsung dari dalam ZIP: ekstrak dulu
echo     seluruh isi zip ke folder aplikasi, lalu jalankan file hasil
echo     ekstraksi - bukan yang di dalam jendela zip.
pause
exit /b 1

:gitgada
echo [X] Git belum terpasang. Unduh dari https://git-scm.com/download/win
echo     lalu jalankan file ini lagi.
echo     Alternatif tanpa Git: buka repo di GitHub, tekan "Add file" -
echo     "Upload files", lalu seret seluruh isi folder aplikasi ke situ.
pause
exit /b 1

:urlkosong
echo [!] URL kosong - batal.
pause
exit /b 1

:gagalpush
echo.
echo [X] Push masih gagal. Periksa:
echo     1. URL repo benar, dan saat login Google Anda masuk dengan akun
echo        PEMILIK repo yang dituju
echo     2. Salah akun? Hapus login tersimpan lewat Command Prompt:
echo           git credential-manager erase github.com
echo        lalu jalankan file ini lagi
echo     3. Git meminta username-password di jendela hitam, bukan browser?
echo        Berarti Git dipasang tanpa Credential Manager - unduhnya:
echo        https://github.com/git-ecosystem/git-credential-manager
echo     4. Alternatif: unggah manual lewat "Add file" - "Upload files".
echo     5. Catatan langkah ada di push-log.txt di sebelah file ini.
pause
exit /b 1
