# protocol/ — Definiciones del protocolo FUN FUN v0.1

`fun.proto` es la **única fuente de verdad** del formato de comunicación entre la
app Android y el servidor. Ambos lados comparten exactamente este archivo.

## Reglas

- Transporte: **HTTPS** + `application/x-protobuf`. El formato binario NO es
  cifrado: la seguridad la aporta TLS y el modelo de amenazas del servidor
  (ver `docs/SECURITY.md`).
- Toda petición incluye la cabecera `X-Fun-Protocol: 1`. El servidor rechaza
  versiones desconocidas con HTTP 400.
- Los errores se devuelven como JSON `{"code": "...", "message": "..."}` con el
  código HTTP apropiado (400/401/403/404/409/429/500).
- Cambios incompatibles = nuevo paquete `funfun.v2` y nueva cabecera de versión.
  Nunca se reutilizan números de campo con otro significado.

## Generación de código

| Destino | Herramienta | Cuándo se genera |
|---|---|---|
| Servidor Rust | `prost-build` vía `server/build.rs` | automático al compilar (`cargo build`) |
| App Android | Plugin Gradle `com.google.protobuf` (protobuf-kotlin-lite) | automático al compilar (`gradle assembleDebug`) |

Requisito único: tener instalado el binario `protoc`
(`sudo apt-get install protobuf-compiler` / `brew install protobuf`).

No se versiona código generado: todo se genera en tiempo de compilación desde
este `.proto`.
