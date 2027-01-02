# Keep native/JNI entry points and plugin classes loaded by reflection.
-keepattributes *Annotation*
-keepclasseswithmembernames class * {
    native <methods>;
}
-keep class com.uchat.uchat_app.MainActivity { *; }
-keep class com.uchat.uchat_app.UchatBackgroundService { *; }
-keep class io.flutter.** { *; }
-keep class io.flutter.plugins.** { *; }
-keep class com.baseflow.** { *; }
-keep class com.jpush.** { *; }
-keep class cn.jpush.** { *; }
-keep class cn.jiguang.** { *; }
-dontwarn cn.jpush.**
-dontwarn cn.jiguang.**
-dontwarn com.google.android.play.core.**
