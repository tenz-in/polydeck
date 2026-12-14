plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

val releaseKeystore = providers.environmentVariable("POLYDECK_ANDROID_RELEASE_KEYSTORE").orNull
val releaseStorePassword = providers.environmentVariable("POLYDECK_ANDROID_RELEASE_STORE_PASSWORD").orNull
val releaseKeyPassword = providers.environmentVariable("POLYDECK_ANDROID_RELEASE_KEY_PASSWORD").orNull

android {
    namespace = "com.polydeck.plus"
    compileSdk = 37

    defaultConfig {
        applicationId = "com.polydeck.plus"
        minSdk = 24
        targetSdk = 36
        versionCode = 10
        versionName = "0.1.6"
    }

    signingConfigs {
        if (!releaseKeystore.isNullOrBlank() && !releaseStorePassword.isNullOrBlank() && !releaseKeyPassword.isNullOrBlank()) {
            create("localRelease") {
                storeFile = file(releaseKeystore)
                storePassword = releaseStorePassword
                keyAlias = "polydeck-plus-android-release"
                keyPassword = releaseKeyPassword
            }
        }
    }

    buildTypes {
        release {
            if (!releaseKeystore.isNullOrBlank() && !releaseStorePassword.isNullOrBlank() && !releaseKeyPassword.isNullOrBlank()) {
                signingConfig = signingConfigs.getByName("localRelease")
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

val sdkPath = providers.environmentVariable("ANDROID_HOME")
    .orElse(providers.environmentVariable("ANDROID_SDK_ROOT"))
val nativeDir = rootProject.layout.projectDirectory.dir("native-filter")
val nativeTargetDir = layout.buildDirectory.dir("rust-target")
val generatedJniLibs = layout.buildDirectory.dir("generated/jniLibs")
android.sourceSets.getByName("main").jniLibs.srcDir(generatedJniLibs.get().asFile)

fun registerRustFilterBuild(taskName: String, target: String, triplePrefix: String) =
    tasks.register<Exec>(taskName) {
        val output = nativeTargetDir.get().file("$target/release/libpolydeck_filter.so")
        inputs.dir(nativeDir)
        inputs.files(
            rootProject.file("../resources/filter_lists/easylist.txt"),
            rootProject.file("../resources/filter_lists/easyprivacy.txt"),
            rootProject.file("../resources/reddit_app_promo.css"),
        )
        outputs.file(output)
        val sdk = sdkPath.get()
        val ndkRoot = file("$sdk/ndk").listFiles()?.filter { it.isDirectory }?.maxByOrNull { it.name }
            ?: error("Android NDK not found under $sdk/ndk")
        val clang = file("${ndkRoot.absolutePath}/toolchains/llvm/prebuilt/windows-x86_64/bin/${triplePrefix}35-clang.cmd")
        environment("CARGO_TARGET_DIR", nativeTargetDir.get().asFile.absolutePath)
        environment("CARGO_TARGET_${target.uppercase().replace('-', '_')}_LINKER", clang.absolutePath)
        workingDir(rootProject.layout.projectDirectory)
        commandLine("cargo", "build", "--manifest-path", nativeDir.file("Cargo.toml").asFile.absolutePath, "--target", target, "--release")
    }

val buildRustFilterX64 = registerRustFilterBuild("buildRustFilterX64", "x86_64-linux-android", "x86_64-linux-android")
val buildRustFilterArm64 = registerRustFilterBuild("buildRustFilterArm64", "aarch64-linux-android", "aarch64-linux-android")
fun registerRustFilterPackage(taskName: String, buildTask: TaskProvider<Exec>, target: String, abi: String) =
    tasks.register<Copy>(taskName) {
        dependsOn(buildTask)
        from(nativeTargetDir.map { it.file("$target/release/libpolydeck_filter.so") })
        into(generatedJniLibs.map { it.dir(abi) })
    }
val packageRustFilterX64 = registerRustFilterPackage("packageRustFilterX64", buildRustFilterX64, "x86_64-linux-android", "x86_64")
val packageRustFilterArm64 = registerRustFilterPackage("packageRustFilterArm64", buildRustFilterArm64, "aarch64-linux-android", "arm64-v8a")
tasks.named("preBuild").configure { dependsOn(packageRustFilterX64, packageRustFilterArm64) }

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

dependencies {
    implementation("androidx.webkit:webkit:1.17.1")
}

val verifyLocalReleaseSigning = tasks.register("verifyLocalReleaseSigning") {
    doLast {
        if (releaseKeystore.isNullOrBlank() || releaseStorePassword.isNullOrBlank() || releaseKeyPassword.isNullOrBlank()) {
            throw GradleException("Release signing is not configured. Run scripts/android/build-android-release.ps1 to use the local project signing identity.")
        }
        if (!file(releaseKeystore).isFile) {
            throw GradleException("The configured local release keystore does not exist.")
        }
    }
}

tasks.configureEach {
    if (name == "preReleaseBuild") {
        dependsOn(verifyLocalReleaseSigning)
    }
}
