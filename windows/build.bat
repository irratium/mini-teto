@echo off
setlocal
cd /d "%~dp0.."

if /i not "%MSYSTEM%"=="MINGW64" (
    echo Run this from an MSYS2 MINGW64 shell with the GTK3 and Rust packages installed.
    exit /b 1
)

bash windows/build.sh || goto :err

if /i "%~1"=="exe" goto :done
where iscc >nul 2>nul
if errorlevel 1 goto :done
iscc windows\mini-teto.iss || goto :err

:done
echo Built dist\mini-teto.exe
exit /b 0

:err
echo BUILD FAILED
exit /b 1
