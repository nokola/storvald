# Keep rules every app that uses this library gets.

# TurboDot makes the part by its class name (PlatformServices.part) and
# Rust calls its methods by name over JNI. R8 sees no Java caller and would
# strip or rename them.
-keep class com.nokola.turbodot.ads.** { *; }

# The ads SDK brings WorkManager, and with it Room, which makes each
# `<name>_Impl` database class by reflection. AGP 9.4's R8 strips them,
# and an app with ads then closes at start, with no window (androidx.startup).
-keep class * extends androidx.room.RoomDatabase { <init>(); }
