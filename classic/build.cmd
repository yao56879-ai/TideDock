@echo off
setlocal
pushd "%~dp0" || exit /b 1
set "CSC=%SystemRoot%\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
if not exist "%CSC%" (
    echo Install the 64-bit .NET Framework 4.8 developer tools first.
    goto fail
)
if not exist "..\Dock" mkdir "..\Dock" || goto fail
"%CSC%" /nologo /target:winexe /platform:x64 /optimize+ /codepage:65001 /win32icon:Tide.ico /win32manifest:dock.manifest /resource:Portrait.png,Tide.Portrait /reference:System.dll,System.Core.dll,System.Drawing.dll,System.Windows.Forms.dll,System.Web.Extensions.dll,System.Net.Http.dll,Microsoft.CSharp.dll /out:..\Dock\TideDock.exe *.cs || goto fail
echo Built Dock\TideDock.exe (classic)
popd
exit /b 0
:fail
popd
exit /b 1
