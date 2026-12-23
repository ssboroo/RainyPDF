param([switch]$SkipTest)
$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot/../.."
$nsis = 'C:/Program Files (x86)/NSIS/makensis.exe'
if (!(Test-Path $nsis)) { $nsis = (Get-Command makensis.exe).Source }
$exe = 'target/release/rainypdf.exe'
if (!(Test-Path $exe)) { throw "Missing desktop binary $exe" }
New-Item -ItemType Directory -Force dist-windows | Out-Null
$runtime = 'target/WebView2.exe'
Invoke-WebRequest 'https://go.microsoft.com/fwlink/?linkid=2124701' -OutFile $runtime
$signature = Get-AuthenticodeSignature $runtime
if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'CN=Microsoft Corporation,' -or (Get-Item $runtime).Length -lt 40MB) {
    throw 'Expected the signed Microsoft WebView2 standalone installer'
}
& $nsis /INPUTCHARSET UTF8 packaging/windows/setup.nsi
if ($LASTEXITCODE) { throw "NSIS failed" }
$setup = Get-Item 'dist-windows/RAINY-PDF-Setup-x64.exe'
if (!$SkipTest) {
    if (!$env:GITHUB_ACTIONS) { throw 'Use -SkipTest outside a disposable runner' }
    $dir = "$env:LOCALAPPDATA\Programs\RainyPDF"
    if (Test-Path $dir) { throw 'Test requires a clean machine' }
    $install = Start-Process $setup.FullName -ArgumentList '/S' -PassThru -Wait
    if ($install.ExitCode -or !(Test-Path "$dir\rainypdf.exe")) { throw 'Install failed' }
    if ((Get-FileHash $exe).Hash -ne (Get-FileHash "$dir\rainypdf.exe").Hash) { throw 'Binary mismatch' }
    $app = Start-Process "$dir\rainypdf.exe" -PassThru
    try {
        for ($i=0; $i -lt 45; $i++) {
            Start-Sleep 1
            $app.Refresh()
            if ($app.HasExited) { throw 'Application exited' }
            if ($app.MainWindowHandle -ne 0 -and $app.Responding -and $app.MainWindowTitle -eq 'RAINY PDF · MN') { break }
        }
        if ($app.MainWindowHandle -eq 0 -or !$app.Responding -or $app.MainWindowTitle -ne 'RAINY PDF · MN') { throw 'Mongolian home page did not mount' }
        Start-Sleep 5
        if ($app.HasExited) { throw 'Application crashed' }
        if (!$app.CloseMainWindow() -or !$app.WaitForExit(15000)) { throw 'Close left a background process' }
        if ($app.ExitCode -ne 0) { throw 'Unexpected exit code' }
    } finally {
        if (!$app.HasExited) { Stop-Process -Id $app.Id -Force; $app.WaitForExit() }
    }
    Start-Sleep 2
    $un = Start-Process "$dir\Uninstall.exe" -ArgumentList '/S' -Wait -PassThru
    if ($un.ExitCode -or (Test-Path "$dir\rainypdf.exe")) { throw 'Uninstall failed' }
}
$hash = (Get-FileHash $setup.FullName -Algorithm SHA256).Hash
"$hash  $($setup.Name)" | Set-Content "$($setup.FullName).sha256" -Encoding ascii
