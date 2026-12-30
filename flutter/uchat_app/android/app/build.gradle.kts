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
    signingConfigs {
        if (releaseKeystore != null) {
            create("release") {
                storeFile = file(releaseKeystore)
                storePassword = System.getenv("UCHAT_ANDROID_STORE_PASSWORD")
                keyAlias = System.getenv("UCHAT_ANDROID_KEY_ALIAS")
                keyPassword = System.getenv("UCHAT_ANDROID_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            // CI release builds inject UCHAT_ANDROID_KEYSTORE and credentials;
            // local/PR builds fall back to debug signing when unset.
            signingConfig = if (releaseKeystore != null) {
                signingConfigs.getByName("release")
            } else {
                signingConfigs.getByName("debug")
            }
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
