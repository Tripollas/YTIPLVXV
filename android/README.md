# android/ — App nativa FUN FUN

Kotlin + Jetpack Compose, MVVM, minSdk 26 (Android 8), R8 en release.

## Compilar

Requisitos: JDK 17, Android SDK 34, Gradle 8.7 y `protoc` instalado en el
sistema (el plugin de protobuf lo invoca).

```bash
gradle wrapper --gradle-version 8.7   # primera vez (el wrapper no se versiona)
./gradlew :app:assembleDebug          # APK debug → apunta a http://10.0.2.2:8080
./gradlew :app:assembleRelease        # APK release con R8 (sin firmar salvo secretos)
```

En CI no hace falta wrapper: el workflow instala Gradle 8.7 y ejecuta
directamente los mismos targets.

## Configurar la URL del servidor

- Debug: `http://10.0.2.2:8080` (emulador → servidor local).
- Release: la URL NO va en `build.gradle.kts` (no debe existir como texto en
  el APK). Se regenera el endpoint ofuscado con:

```bash
python3 scripts/gen_endpoint.py https://TU-SERVICIO.onrender.com
```

Esto reescribe `data/Endpoint.kt` con la dirección codificada en fragmentos
que se reconstruyen en runtime.

## Firma release (secretos, nunca archivos en el repo)

```
FUNFUN_KEYSTORE_BASE64      # keystore codificado en base64
FUNFUN_KEYSTORE_PASSWORD
FUNFUN_KEY_ALIAS
FUNFUN_KEY_PASSWORD
```

Con esos secretos en el entorno, `assembleRelease` produce un APK firmado;
sin ellos, un APK release sin firmar (para pruebas).
