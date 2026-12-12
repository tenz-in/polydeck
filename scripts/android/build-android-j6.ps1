$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$androidRoot = Join-Path $repoRoot 'android'
$targetRoot = Join-Path $repoRoot 'target\android_0_1_5'
$localGradleHome = Join-Path $repoRoot '.android-local\gradle-home'
$signingRoot = Join-Path $env:USERPROFILE '.android\polydeck-plus-signing'
$keystore = Join-Path $signingRoot 'polydeck-plus-release.p12'
$secretFile = Join-Path $signingRoot 'signing-secrets.dpapi'
$alias = 'polydeck-plus-android-release'
$entropy = [Text.Encoding]::UTF8.GetBytes('PolydeckPlus Android release signing v1')

. (Join-Path $PSScriptRoot 'enter-android-dev.ps1')
New-Item -ItemType Directory -Path $targetRoot -Force | Out-Null

Add-Type -AssemblyName System.Security.Cryptography.ProtectedData
$hasKey = Test-Path -LiteralPath $keystore -PathType Leaf
$hasSecret = Test-Path -LiteralPath $secretFile -PathType Leaf
if ($hasKey -xor $hasSecret) {
    throw 'A release key or its DPAPI-protected signing secret is missing. The existing identity was not replaced; restore both files before building updates.'
}

if (-not $hasKey) {
    New-Item -ItemType Directory -Path $signingRoot -Force | Out-Null
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $acl = [Security.AccessControl.DirectorySecurity]::new()
    $acl.SetOwner($identity.User)
    $acl.SetAccessRuleProtection($true, $false)
    $inheritance = [Security.AccessControl.InheritanceFlags]::ContainerInherit -bor [Security.AccessControl.InheritanceFlags]::ObjectInherit
    foreach ($sid in @(
        $identity.User,
        [Security.Principal.SecurityIdentifier]::new('S-1-5-18'),
        [Security.Principal.SecurityIdentifier]::new('S-1-5-32-544')
    )) {
        $rule = [Security.AccessControl.FileSystemAccessRule]::new(
            $sid,
            [Security.AccessControl.FileSystemRights]::FullControl,
            $inheritance,
            [Security.AccessControl.PropagationFlags]::None,
            [Security.AccessControl.AccessControlType]::Allow
        )
        $acl.AddAccessRule($rule)
    }
    Set-Acl -LiteralPath $signingRoot -AclObject $acl

    $password = [Convert]::ToBase64String([Security.Cryptography.RandomNumberGenerator]::GetBytes(32))
    $env:POLYDECK_ANDROID_RELEASE_STORE_PASSWORD = $password
    $env:POLYDECK_ANDROID_RELEASE_KEY_PASSWORD = $password
    $keytool = Join-Path $env:JAVA_HOME 'bin\keytool.exe'
    & $keytool -genkeypair -alias $alias -keystore $keystore -storetype PKCS12 -dname 'CN=Polydeck Plus Android Release, O=Polydeck Plus, C=CH' -keyalg RSA -keysize 3072 -sigalg SHA256withRSA -validity 10000 '-storepass:env' POLYDECK_ANDROID_RELEASE_STORE_PASSWORD '-keypass:env' POLYDECK_ANDROID_RELEASE_KEY_PASSWORD
    if ($LASTEXITCODE -ne 0) { throw "Android release signing identity creation failed with exit code $LASTEXITCODE" }

    $secretJson = @{ StorePassword = $password; KeyPassword = $password } | ConvertTo-Json -Compress
    $protectedSecret = [Security.Cryptography.ProtectedData]::Protect(
        [Text.Encoding]::UTF8.GetBytes($secretJson),
        $entropy,
        [Security.Cryptography.DataProtectionScope]::CurrentUser
    )
    [IO.File]::WriteAllBytes($secretFile, $protectedSecret)
    $password = $null
    $secretJson = $null
    $protectedSecret = $null
} else {
    $protectedSecret = [IO.File]::ReadAllBytes($secretFile)
    $secretJson = [Text.Encoding]::UTF8.GetString([Security.Cryptography.ProtectedData]::Unprotect(
        $protectedSecret,
        $entropy,
        [Security.Cryptography.DataProtectionScope]::CurrentUser
    ))
    $secret = ConvertFrom-Json -InputObject $secretJson
    $env:POLYDECK_ANDROID_RELEASE_STORE_PASSWORD = $secret.StorePassword
    $env:POLYDECK_ANDROID_RELEASE_KEY_PASSWORD = $secret.KeyPassword
    $secret = $null
    $secretJson = $null
    $protectedSecret = $null
}

$env:POLYDECK_ANDROID_RELEASE_KEYSTORE = $keystore
$env:GRADLE_USER_HOME = $localGradleHome
$gradle = Join-Path $androidRoot 'gradlew.bat'
& $gradle -p $androidRoot --no-daemon --no-configuration-cache :app:clean :app:assembleRelease
if ($LASTEXITCODE -ne 0) { throw "Android release build failed with exit code $LASTEXITCODE" }

$builtApk = Join-Path $androidRoot 'app\build\outputs\apk\release\app-release.apk'
if (-not (Test-Path -LiteralPath $builtApk -PathType Leaf)) { throw "Release APK was not produced: $builtApk" }
$apk = Join-Path $targetRoot 'PolydeckPlus-0.1.5-android-arm64.apk'
Copy-Item -LiteralPath $builtApk -Destination $apk -Force

$buildTools = Get-ChildItem (Join-Path $env:ANDROID_HOME 'build-tools') -Directory |
    Sort-Object { [version]$_.Name } -Descending |
    Select-Object -First 1
if (-not $buildTools) { throw 'Android SDK Build-Tools were not found.' }
$apksigner = Join-Path $buildTools.FullName 'apksigner.bat'
$zipalign = Join-Path $buildTools.FullName 'zipalign.exe'
$aapt = Join-Path $buildTools.FullName 'aapt.exe'

& $apksigner verify --verbose --print-certs $apk
if ($LASTEXITCODE -ne 0) { throw 'Android APK signature verification failed.' }
& $zipalign -c -v 4 $apk
if ($LASTEXITCODE -ne 0) { throw 'Android APK alignment verification failed.' }

$badging = & $aapt dump badging $apk
if ($LASTEXITCODE -ne 0) { throw 'Could not inspect the packaged APK metadata.' }
if (-not ($badging | Select-String -SimpleMatch "package: name='com.polydeck.plus' versionCode='9' versionName='0.1.5'")) {
    throw 'Packaged application ID or version does not match Android 0.1.5 (version code 9).'
}
if (-not ($badging | Select-String -SimpleMatch "application-label:'Polydeck+'")) {
    throw 'Packaged application name does not match Polydeck+.'
}
$apkEntries = & $aapt list $apk
if (-not ($apkEntries -contains 'lib/arm64-v8a/libpolydeck_filter.so')) { throw 'ARM64 Rust filter library is missing from the APK.' }
if (-not ($apkEntries -contains 'lib/x86_64/libpolydeck_filter.so')) { throw 'x86_64 emulator filter library is missing from the APK.' }
$permissions = & $aapt dump permissions $apk
$unexpectedPermissions = @($permissions | Where-Object { $_ -match 'uses-permission:' -and $_ -notmatch 'android.permission.INTERNET' })
if ($unexpectedPermissions.Count -gt 0) { throw "Unexpected permissions in release APK: $($unexpectedPermissions -join ', ')" }

$hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $apk).Hash.ToLowerInvariant()
Set-Content -LiteralPath (Join-Path $targetRoot 'SHA256SUMS.txt') -Value "$hash  $([IO.Path]::GetFileName($apk))" -Encoding ascii
Write-Host "Signed release APK: $apk"
Write-Host "Application ID: com.polydeck.plus"
Write-Host 'Version: 0.1.5 (code 9); ARM64 and x86_64 native libraries included.'
$certificateFingerprint = '22626514f9a647455277ce33721c2babb6397d82ee8b1b83fcc3ea22d7241dd2'
$signatureOutput = & $apksigner verify --verbose --print-certs $apk
if ($LASTEXITCODE -ne 0 -or -not ($signatureOutput | Select-String -SimpleMatch $certificateFingerprint)) { throw 'The stable release signing certificate differs from the established release identity.' }
Write-Host 'Signing certificate SHA-256 continuity: verified.'
Write-Host "Signing identity retained locally at: $keystore"
Write-Host 'Signing password is protected by Windows DPAPI for the current Windows user and was not printed.'
Write-Host "SHA-256: $hash"
