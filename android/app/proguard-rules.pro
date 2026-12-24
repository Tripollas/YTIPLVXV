# FUN FUN v0.1 — reglas R8 (release)
#
# Ofuscación agresiva pero segura:
# - -repackageclasses 'a': aplana TODOS los paquetes de la app a 'a.a.a' —
#   un decompilador no puede reconstruir la estructura del proyecto.
# - -allowaccessmodification: permite ampliar visibilidad para renombrar y
#   fusionar más clases (más ofuscación, menos tamaño).
# - R8 elimina por defecto SourceFile y LineNumberTable (no se piden en
#   -keepattributes): los stack traces de un APK filtrado no revelan
#   nombres de archivos ni líneas. Nota: -removeattributes NO existe en R8.
# - El endpoint del servidor no es una constante: lo reconstruye Endpoint.kt
#   en runtime desde fragmentos codificados.

-keepattributes Exceptions, Signature, *Annotation*, InnerClasses, EnclosingMethod
-repackageclasses 'a'
-allowaccessmodification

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

# FUN SECURE R2 — SQLCipher (caché local cifrada con JNI)
-keep class net.zetetic.database.** { *; }
-dontwarn net.zetetic.database.**
