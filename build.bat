@echo off
setlocal
if exist "%USERPROFILE%\.cargo\bin" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
if exist "C:\msys64\ucrt64\bin" set "PATH=C:\msys64\ucrt64\bin;%PATH%"
cd /d "%~dp0"

echo Building Prism (Release)...
cargo build --release
if errorlevel 1 exit /b %errorlevel%

if not exist "dist" mkdir "dist"
copy /Y "target\release\Prism.exe" "dist\Prism.exe" >nul

for /r "target\release\build\webview2-com-sys" %%F in (WebView2Loader.dll) do (
    echo %%F | findstr /I "\\x64\\" >nul && copy /Y "%%F" "dist\WebView2Loader.dll" >nul
)

echo.
echo Ready: %~dp0dist\Prism.exe
endlocal
