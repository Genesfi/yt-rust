# Keep JNA & UniFFI generated classes and @Structure.FieldOrder annotations
-keepattributes *Annotation*,Signature,InnerClasses,EnclosingMethod
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep @com.sun.jna.Structure$FieldOrder class * { *; }
-keep class uniffi.yt_core_ffi.** { *; }
-dontwarn java.awt.**
-dontwarn javax.swing.**
