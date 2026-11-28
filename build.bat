@echo off
setlocal
cd /d "%~dp0"

echo [1/3] Building release...
cargo build --release --manifest-path "src-tauri\Cargo.toml"
if errorlevel 1 (
  echo Build failed.
  exit /b 1
)

echo [2/3] Preparing dist...
if exist dist rmdir /s /q dist
mkdir dist

copy /y "src-tauri\target\release\PromptAssistant.exe" "dist\PromptAssistant.exe" >nul
if errorlevel 1 exit /b 1
xcopy /e /i /y "templates" "dist\templates" >nul
if errorlevel 1 exit /b 1
copy /y "README.md" "dist\README.md" >nul

echo [3/3] Done. Output: %~dp0dist
echo Included: PromptAssistant.exe, templates\, README.md
endlocal
