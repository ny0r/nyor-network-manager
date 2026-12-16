@echo off
setlocal
cd /d "%~dp0"
set "CSC=%WINDIR%\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
"%CSC%" /nologo /codepage:65001 /target:winexe /optimize+ /win32icon:nyor.ico /resource:nyor.ico /r:System.Windows.Forms.dll /r:System.Drawing.dll /out:NYOR.exe App.cs Design.cs Engine.cs Studio.cs Browser.cs Updates.cs Pro.cs Reports.cs Next.cs Telemetry.cs || exit /b 1
"%CSC%" /nologo /codepage:65001 /r:NYOR.exe Tests.cs || exit /b 1
Tests.exe || exit /b 1
"%CSC%" /nologo /codepage:65001 /main:UiTests /resource:nyor.ico /r:System.Windows.Forms.dll /r:System.Drawing.dll UiTests.cs App.cs Design.cs Engine.cs Studio.cs Browser.cs Updates.cs Pro.cs Reports.cs Next.cs Telemetry.cs || exit /b 1
UiTests.exe
