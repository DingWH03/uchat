plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

android {
    namespace = "com.uchat.uchat_app"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        // TODO: Specify your own unique Application ID (https://developer.android.com/studio/build/application-id.html).
        val appId = "com.uchat.uchat_app"
        applicationId = appId
        // You can update the following values to match your application needs.
        // For more information, see: https://flutter.dev/to/review-gradle-config.
        minSdk = flutter.minSdkVersion
        targetSdk = flutter.targetSdkVersion
        versionCode = flutter.versionCode
        versionName = flutter.versionName

        // JPush 原生配置：构建时通过 -PJPUSH_APPKEY=... / 环境变量或默认值注入
        val jpushAppKey =
            (project.findProperty("JPUSH_APPKEY") as String?)
                ?: System.getenv("JPUSH_APPKEY")
                ?: ""
        val jpushChannel =
            (project.findProperty("JPUSH_CHANNEL") as String?)
                ?: System.getenv("JPUSH_CHANNEL")
                ?: "developer-default"
        manifestPlaceholders["JPUSH_PKGNAME"] = appId
        manifestPlaceholders["JPUSH_APPKEY"] = jpushAppKey
        manifestPlaceholders["JPUSH_CHANNEL"] = jpushChannel
    }

    val releaseKeystore = System.getenv("UCHAT_ANDROID_KEYSTORE")?.takeIf { it.isNotBlank() }
    val releaseStorePassword = System.getenv("UCHAT_ANDROID_STORE_PASSWORD")?.takeIf { it.isNotBlank() }
    val releaseKeyAlias = System.getenv("UCHAT_ANDROID_KEY_ALIAS")?.takeIf { it.isNotBlank() }
    val releaseKeyPassword = System.getenv("UCHAT_ANDROID_KEY_PASSWORD")?.takeIf { it.isNotBlank() }
    val hasReleaseSigning = releaseKeystore != null &&
        releaseStorePassword != null &&
        releaseKeyAlias != null &&
        releaseKeyPassword != null
    val wantsReleaseBuild = gradle.startParameter.taskNames.any {
        Regex(
            "^(assemble|bundle|package|install|connected).*Release",
            RegexOption.IGNORE_CASE,
        ).matches(it)
    }
    if (wantsReleaseBuild && !hasReleaseSigning) {
        throw GradleException(
            "Android release signing is not configured. Set UCHAT_ANDROID_KEYSTORE, " +
                "UCHAT_ANDROID_STORE_PASSWORD, UCHAT_ANDROID_KEY_ALIAS and " +
                "UCHAT_ANDROID_KEY_PASSWORD."
        )
    }
    signingConfigs {
        if (hasReleaseSigning) {
            create("release") {
                storeFile = file(releaseKeystore!!)
                storePassword = releaseStorePassword
                keyAlias = releaseKeyAlias
                keyPassword = releaseKeyPassword
            }
        }
    }

    buildTypes {
        getByName("release") {
            if (hasReleaseSigning) {
                signingConfig = signingConfigs.getByName("release")
            }
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}
