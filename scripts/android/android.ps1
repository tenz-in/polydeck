param(
    [Parameter(Mandatory)]
    [ValidateSet('Phone', 'Tablet', 'Devices', 'Stop')]
    [string]$Action
)

. (Join-Path $PSScriptRoot 'enter-android-dev.ps1')

$sdk = $env:ANDROID_HOME
if (-not $sdk) { $sdk = $env:ANDROID_SDK_ROOT }
if (-not $sdk) { $sdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk' }

$emulator = Join-Path $sdk 'emulator\emulator.exe'
$adb = Join-Path $sdk 'platform-tools\adb.exe'

switch ($Action) {
    'Phone' {
        if (-not (Test-Path -LiteralPath $emulator)) { throw "Android Emulator not found under $sdk" }
        Start-Process -FilePath $emulator -ArgumentList @('-avd', 'Polydeck_Phone', '-gpu', 'auto')
    }
    'Tablet' {
        if (-not (Test-Path -LiteralPath $emulator)) { throw "Android Emulator not found under $sdk" }
        Start-Process -FilePath $emulator -ArgumentList @('-avd', 'Polydeck_Tablet', '-gpu', 'auto')
    }
    'Devices' {
        if (-not (Test-Path -LiteralPath $adb)) { throw "ADB not found under $sdk" }
        & $adb devices -l
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    'Stop' {
        if (-not (Test-Path -LiteralPath $adb)) { throw "ADB not found under $sdk" }
        $serials = & $adb devices | ForEach-Object {
            if ($_ -match '^(emulator-\d+)\s+device$') { $Matches[1] }
        }
        foreach ($serial in $serials) { & $adb -s $serial emu kill }
    }
}
