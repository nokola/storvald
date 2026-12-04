# Keep rules every app that uses this library gets.

# GameActivity registers its Java methods from C++ by name.
-keep class com.google.androidgamesdk.** { *; }
-keepclasseswithmembernames class * { native <methods>; }

# Rust reaches these over JNI (RegisterNatives on RustBridge, then
# name-based method lookups on PlatformServices, TouchLog's buffer, the
# idle wait); an app's activity extends TurboDotActivity. R8 sees no Java
# caller and would strip or rename them.
-keep class com.nokola.turbodot.** { *; }
