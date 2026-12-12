# R8 rules for release builds (debug builds are not minified).

# JNI: native/core/src/android.rs exports Java_app_v2open_core_V2Core_init / _call, so the class
# and its native methods must keep their names.
-keep class app.v2open.core.V2Core { *; }

# sing-box (libbox.aar) ships its own rules (go.**, io.nekohasekai.**); its Go side calls our
# PlatformInterface implementations through JNI by the interface's method names, which R8 keeps
# because the interfaces are kept.

# Crash reports stay readable with the mapping file (app/build/outputs/mapping/release).
-keepattributes SourceFile,LineNumberTable
-renamesourcefileattribute SourceFile
