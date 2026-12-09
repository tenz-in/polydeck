$sdk = $env:ANDROID_HOME
if (-not $sdk -or -not (Test-Path -LiteralPath $sdk)) {
    $sdk = [Environment]::GetEnvironmentVariable('ANDROID_HOME', 'User')
}
if (-not $sdk) { $sdk = [Environment]::GetEnvironmentVariable('ANDROID_SDK_ROOT', 'User') }
if (-not $sdk) { $sdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk' }

$javaHome = $env:JAVA_HOME
if (-not $javaHome -or -not (Test-Path -LiteralPath $javaHome)) {
    $javaHome = [Environment]::GetEnvironmentVariable('JAVA_HOME', 'User')
}
if (-not $javaHome) { $javaHome = Join-Path $env:LOCALAPPDATA 'Programs\android-studio\jbr' }
$ndkHome = $env:NDK_HOME
if (-not $ndkHome -or -not (Test-Path -LiteralPath $ndkHome)) {
    $ndkHome = [Environment]::GetEnvironmentVariable('NDK_HOME', 'User')
}

if (-not (Test-Path -LiteralPath (Join-Path $sdk 'platform-tools\adb.exe'))) {
    throw "Android SDK not found at $sdk. Complete docs/ANDROID_DEVELOPMENT_SETUP.md first."
}
if (-not (Test-Path -LiteralPath (Join-Path $javaHome 'bin\java.exe'))) {
    throw "Android Studio JBR not found at $javaHome."
}

$env:ANDROID_HOME = $sdk
$env:ANDROID_SDK_ROOT = $sdk
$env:JAVA_HOME = $javaHome
if ($ndkHome) { $env:NDK_HOME = $ndkHome }

$tools = @(
    (Join-Path $sdk 'platform-tools'),
    (Join-Path $sdk 'emulator'),
    (Join-Path $sdk 'cmdline-tools\latest\bin'),
    (Join-Path $javaHome 'bin')
)
$env:PATH = (($tools + $env:PATH) -join ';')
