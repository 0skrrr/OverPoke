# JNI entry points are looked up by name from Rust.
-keep class app.overpoke.core.NativeCore { native <methods>; }

# ML Kit text recognition finds its components by reflection (Firebase component registrars
# declared in the merged manifest). Shrinking/renaming them breaks OCR at runtime with an NPE
# inside the recognizer, so keep ML Kit and its internal vision packages intact.
-keep class com.google.mlkit.** { *; }
-keep class com.google.android.gms.internal.mlkit_vision_** { *; }
-keep class com.google.android.gms.internal.mlkit_common.** { *; }
-keep class com.google.firebase.components.** { *; }
-keep class * implements com.google.firebase.components.ComponentRegistrar { *; }
