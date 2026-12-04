# Keep rules every app that uses this library gets.

# TurboDot makes the part by its class name (PlatformServices.part) and
# Rust calls its methods by name over JNI. R8 sees no Java caller and would
# strip or rename them.
-keep class com.nokola.turbodot.billing.** { *; }
