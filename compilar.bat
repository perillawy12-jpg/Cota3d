@echo off
rem Compila Cota 3D en modo release
set PATH=%USERPROFILE%\.cargo\bin;%PATH%
cargo build --release -p cota-app
if errorlevel 1 (echo Error al compilar & pause & exit /b 1)
copy /Y target\release\Cota3D.exe Cota3D.exe
echo Listo: Cota3D.exe
