# FUN FUN v0.1 — reglas R8 (release)
-keepattributes *Annotation*, Signature, InnerClasses, EnclosingMethod

# Protocol Buffers lite
-dontwarn com.google.protobuf.**
-keep class com.google.protobuf.** { *; }
-keep class com.funfun.app.proto.** { *; }

# Room
-keep class * extends androidx.room.RoomDatabase
-dontwarn androidx.room.paging.**

# OkHttp / TLS
-dontwarn okhttp3.internal.platform.**
-dontwarn org.conscrypt.**
-dontwarn org.bouncycastle.**
-dontwarn org.openjsse.**

# Eliminar logs de depuración en release
-assumenosideeffects class android.util.Log {
    public static int v(...);
    public static int d(...);
    public static int i(...);
}

# security-crypto (Tink) referencia anotaciones de compile-time que no están en
# el classpath de R8; son inofensivas en runtime.
-dontwarn com.google.errorprone.annotations.**
-dontwarn javax.annotation.**
