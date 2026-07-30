@echo off
setlocal
cd /d "%~dp0"

set "CARGO_EXE=cargo"
where cargo >nul 2>&1
if errorlevel 1 (
  if exist "%USERPROFILE%\.cargo\bin\cargo.exe" (
    set "CARGO_EXE=%USERPROFILE%\.cargo\bin\cargo.exe"
  ) else (
    goto rust_not_found
  )
)

"%CARGO_EXE%" build --release
if errorlevel 1 goto build_failed

if not exist "target\release\photo-location-map.exe" goto output_not_found
copy /y "target\release\photo-location-map.exe" "PhotoLocationMap.exe" >nul
if errorlevel 1 goto build_failed

echo.
echo Build completed: PhotoLocationMap.exe
pause
exit /b 0

:rust_not_found
echo.
echo ERROR: cargo was not found.
echo Install Rust with: winget install --id Rustlang.Rustup
echo Then open a new command prompt and run this file again.
goto build_failed

:output_not_found
echo.
echo ERROR: target\release\photo-location-map.exe was not found.
goto build_failed

:build_failed
echo.
echo Build failed.
pause
exit /b 1
