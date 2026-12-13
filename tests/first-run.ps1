# Run the GUI-subsystem executable with explicit UTF-8 pipes.
param([Parameter(Mandatory = $true)][string]$Binary)
$ErrorActionPreference = 'Stop'
$env:GLINT_CONFIG_DIR = Join-Path $env:RUNNER_TEMP 'offline-test'
$env:GLINT_SETUP_DEBUG = '1'
function Invoke-Glint([string[]]$Arguments, [string]$InputText = '') {
    $info = [System.Diagnostics.ProcessStartInfo]::new($Binary)
    $info.UseShellExecute = $false
    $info.RedirectStandardInput = $true
    $info.RedirectStandardOutput = $true
    $info.StandardInputEncoding = [System.Text.UTF8Encoding]::new($false)
    $info.StandardOutputEncoding = [System.Text.UTF8Encoding]::new($false)
    foreach ($arg in $Arguments) { $info.ArgumentList.Add($arg) }
    $process = [System.Diagnostics.Process]::Start($info)
    $process.StandardInput.Write($InputText)
    $process.StandardInput.Close()
    $result = $process.StandardOutput.ReadToEnd()
    $process.WaitForExit()
    if ($process.ExitCode -ne 0) { throw "Glint failed on $Arguments ($($process.ExitCode))" }
    Write-Host $result
    return $result
}
Invoke-Glint @('--install-ocr')
$image = (Resolve-Path tests/ocr-bilingual.png).Path
$ocr = Invoke-Glint @('--ocr-file', $image)
if ($ocr -notmatch 'Glint OCR 2026' -or $ocr -notmatch '你好') { throw 'OCR mismatch' }
Invoke-Glint @('--install-translation')
$zh = Invoke-Glint @('--translate') 'This is a useful tool.'
$en = Invoke-Glint @('--translate') '你好，世界！'
if ($zh -notmatch '工具' -or $en -notmatch 'world') { throw 'Translation mismatch' }
