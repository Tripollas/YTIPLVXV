import java.util.Base64
import com.google.protobuf.gradle.proto

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
    id("com.google.devtools.ksp")
    id("com.google.protobuf")
}

android {
    namespace = "com.funfun.app"
    compileSdk = 34

    defaultConfig {
        applicationId = "com.funfun.app"
        minSdk = 26        // Android 8.0
        targetSdk = 34
        versionCode = 1
        versionName = "0.1.0"

        // En release la URL del servidor NO viaja como texto en el binario:
        // la reconstruye Endpoint.kt desde fragmentos codificados. Para
        // cambiar la dirección: python3 scripts/gen_endpoint.py https://...
        // (este campo solo lo usa el build de debug con el emulador local).
        buildConfigField("String", "API_BASE_URL", "\"\"")
        buildConfigField("int", "PROTOCOL_VERSION", "1")
    }

    signingConfigs {
        create("release") {
            // Firma de producción vía secretos externos (NUNCA keystore en el repo).
            val keystoreB64 = System.getenv("FUNFUN_KEYSTORE_BASE64")
            if (!keystoreB64.isNullOrBlank()) {
                val keystoreFile = File.createTempFile("funfun", ".jks").apply {
                    writeBytes(Base64.getDecoder().decode(keystoreB64))
                    deleteOnExit()
                }
                storeFile = keystoreFile
                storePassword = System.getenv("FUNFUN_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("FUNFUN_KEY_ALIAS")
                keyPassword = System.getenv("FUNFUN_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        debug {
            // El emulador de Android accede al servidor local como 10.0.2.2.
            buildConfigField("String", "API_BASE_URL", "\"http://10.0.2.2:8080\"")
        }

        release {
            isMinifyEnabled = true          // R8: ofuscación y reducción
            isShrinkResources = true        // recursos sin usar fuera
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
            if (!System.getenv("FUNFUN_KEYSTORE_BASE64").isNullOrBlank()) {
                signingConfig = signingConfigs.getByName("release")
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    sourceSets {
        getByName("main") {
            // Extensor `proto` del plugin com.google.protobuf (0.9.x): añade el
            // directorio donde vive el fun.proto compartido del repo.
            proto {
                srcDir("../../protocol")
            }
        }
    }
}

protobuf {
    protoc {
        artifact = "com.google.protobuf:protoc:3.25.3"
    }
    generateProtoTasks {
        all().forEach { task ->
            task.builtins {
                create("java") { option("lite") }
                create("kotlin") { option("lite") }
            }
        }
    }
}

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2024.09.03")
    implementation(composeBom)
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-core")
    implementation("androidx.activity:activity-compose:1.9.2")
    implementation("androidx.core:core-ktx:1.13.1")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.6")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.8.6")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.8.6")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.8.1")

    // Red: OkHttp (protobuf binario sobre HTTPS) + WebSocket para presencia.
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
    implementation("com.google.protobuf:protobuf-kotlin-lite:3.25.3")

    // Caché local sin conexión (Room) y preferencias (DataStore).
    implementation("androidx.room:room-runtime:2.6.1")
    implementation("androidx.room:room-ktx:2.6.1")
    ksp("androidx.room:room-compiler:2.6.1")
    implementation("androidx.datastore:datastore-preferences:1.1.1")

    // Credenciales cifradas con Android Keystore.
    implementation("androidx.security:security-crypto:1.1.0-alpha06")

    // FUN SECURE R2 — caché local cifrada (SQLCipher sobre Room).
    implementation("net.zetetic:sqlcipher-android:4.22.0")
    implementation("androidx.sqlite:sqlite-ktx:2.4.0")

    debugImplementation("androidx.compose.ui:ui-tooling")

    testImplementation("junit:junit:4.13.2")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.8.1")
}
