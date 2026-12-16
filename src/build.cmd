@echo off
setlocal
cd /d "%~dp0"
set "CSC=%WINDIR%\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
set "OUT=%TEMP%\NYOR-review-%RANDOM%.dll"
"%CSC%" /nologo /codepage:65001 /target:library /optimize+ /resource:nyor.ico /r:System.Windows.Forms.dll /r:System.Drawing.dll /out:"%OUT%" App.cs Design.cs Engine.cs Studio.cs Browser.cs Updates.cs Pro.cs Reports.cs Next.cs Telemetry.cs DashboardArt.cs Tests.cs UiTests.cs || exit /b 1
del "%OUT%"
