# Plan de mejoras — tauri-plugin-thermal-printer

> Basado en la revisión del repo en la versión **2.1.5** (diciembre 2026).
> Estado de partida: 50 tests en Rust pasan, `cargo clippy` da 17 avisos menores
> y el código de producción no tiene `unwrap`/`panic`. Lo de iOS sale de leer el
> código; no se ha probado en un dispositivo.

El plan está dividido en cuatro fases. Las fases 1 y 2 no cambian la API pública y
pueden salir como **2.1.6**. La fase 3 cambia la API (errores y tipos) y debería
salir como **2.2.0** o **3.0.0**. La fase 4 son features nuevas.

> **Estado (2.2.0):** las fases 1, 2 y 4 están hechas, y la 3 en parte. Lo que falta
> rompe apps y queda para la 3.0: ver [Pendiente para la 3.0](#pendiente-para-la-30).

---

## Fase 1 — Bugs (patch, sin cambios de API)

### 1.1 ✅ iOS: impresiones concurrentes dejan la promesa colgada

- **Archivos:** `ios/Sources/ThermalPrinterPlugin.swift:68-79`,
  `ios/Sources/BLEPrinter.swift`, `ios/Sources/NetworkPrinter.swift`
- **Problema:** el plugin guarda una sola instancia en `self.blePrinter` /
  `self.networkPrinter`. Una segunda impresión la reemplaza y la primera se libera.
  Como sus closures (incluido el del timeout) usan `[weak self]`, nunca se llama a
  `completion` y el `await` del JS no termina nunca.
- **Solución:** guardar los trabajos en curso en un diccionario por id de trabajo
  (`[UUID: BLEPrinter]`) y quitarlos al terminar, o hacer que cada impresora se
  retenga a sí misma hasta llamar a `completion`.
- **Criterio de aceptación:** dos `print_thermal_printer` lanzados a la vez se
  resuelven (o fallan) los dos.
- **Hecho:** cada impresión y cada búsqueda usa su propio objeto, retenido por
  `InFlight` hasta que termina. Esto arregla además que `list_thermal_printers` solo
  funcionara la primera vez: los objetos de búsqueda se reutilizaban ya terminados.
- Dos trabajos simultáneos a la misma impresora BLE podían mezclarse en el papel:
  resuelto después con la cola por impresora de la fase 4.

### 1.2 ✅ iOS BLE: los trabajos grandes se cortan

- **Archivo:** `ios/Sources/BLEPrinter.swift:38,148-180`
- **Problema:** el timeout de 20 s cubre toda la operación, escritura incluida. Con
  `withResponse`, una imagen grande puede tardar más. Además, el ritmo de envío es un
  retraso fijo de 20 ms y puede perder paquetes.
- **Solución:**
  - Separar el timeout de conexión (fijo) del de escritura (proporcional al tamaño,
    como ya hace `BluetoothPrinter.kt` en Android).
  - Con `withoutResponse`, usar `peripheral.canSendWriteWithoutResponse` y el
    delegado `peripheralIsReady(toSendWriteWithoutResponse:)` en vez del retraso fijo.
- **Criterio de aceptación:** imprimir la imagen de calibración de 80 mm por BLE
  sale completa.
- **Hecho:** en vez de un timeout proporcional, uno de inactividad (`Watchdog`): solo
  falla si la impresora no avanza en 20 s. Aplica también a la impresión por red, que
  tenía el mismo problema. El retraso de 20 ms se mantiene, además de
  `canSendWriteWithoutResponse`, porque las impresoras baratas pierden datos a toda
  velocidad.
- **Falta comprobar** el criterio de aceptación con una impresora BLE real.

### 1.3 ✅ Comandos `async` que bloquean el runtime

- **Archivo:** `src/commands.rs`
- **Problema:** `lp`, `WritePrinter` y `run_mobile_plugin` son llamadas bloqueantes
  dentro de un `async fn` y ocupan un hilo de tokio mientras dura la impresión.
- **Solución:** envolver el trabajo en `tauri::async_runtime::spawn_blocking`
  (o volver los comandos síncronos, que Tauri ejecuta en un pool aparte).
- **Criterio de aceptación:** mientras se imprime, otros comandos de la app siguen
  respondiendo.

### 1.4 ✅ Windows: errores perdidos, escrituras parciales y lectura insegura

- **Archivo:** `src/desktop_printers/windows.rs`
- **Problemas y soluciones:**
  - [x] `last_os_error()` se lee después de `ClosePrinter`/`EndDocPrinter`
    (líneas 248, 259, 276), así que se pierde el código de error real.
    Capturarlo **antes** de limpiar.
  - [x] No se comprueba `bytes_written == data.len()` (línea 269). Reintentar con
    el resto o devolver error si la escritura es parcial.
  - [x] Liberar el handle con un guard RAII (`struct PrinterHandle` con `Drop`)
    en vez de llamar `ClosePrinter` a mano en cada rama.
  - [x] `Status` es una máscara de bits pero se compara con `match` exacto
    (línea 135). Revisar los bits con `&` y priorizar (Offline > Paper Out > Error…).
  - [x] El cast de `Vec<u8>` a `*const PRINTER_INFO_2W` (línea 125) no garantiza
    alineación. Resuelto reservando el buffer como `Vec<u64>`, que alinea también
    los textos que Windows guarda dentro.
  - [x] Solo se usa `PRINTER_ENUM_LOCAL` (líneas 79, 95), así que no aparecen las
    impresoras compartidas en red. Añadir `PRINTER_ENUM_CONNECTIONS`.
  - [x] Con el servicio de impresión parado, listar devolvía una lista vacía. Ahora
    devuelve el error de Windows.
- **Criterio de aceptación:** compila y pasa clippy en Windows (lo cubre el CI de
  la fase 2); un error de impresora devuelve un mensaje con el código real.

### 1.5 ✅ Android USB: bucle infinito si `bulkTransfer` devuelve 0

- **Archivo:** `android/src/main/java/UsbPrinter.kt:65-69`
- **Solución:** tratar `sent <= 0` como fallo (o reintentar un número limitado de
  veces antes de fallar).

### 1.6 ✅ Linux/macOS: errores de `lp` sin motivo

- **Archivo:** `src/desktop_printers/unix_base.rs`
- **Problema:** no se captura el `stderr` de `lp`, así que el error solo dice
  "lp failed with status 1". Si CUPS no está instalado, el error es críptico.
- **Solución:**
  - [x] Usar `.stderr(Stdio::piped())` e incluir el texto en el error.
  - [x] Si `lp`/`lpstat` no existe (`ErrorKind::NotFound`), devolver
    "CUPS no está instalado".
  - [x] Revisar el código de salida de `lpstat`.
  - [x] Nombres que empiezan por `-`: comprobado que `lp -d` los toma como nombre,
    no como opción; no hace falta cambiar nada.

---

## Fase 2 — Higiene del repo (patch, sin cambios de API)

- [x] **Sacar de git `android/.gradle/` y `android/local.properties`.**
  `local.properties` contiene una ruta local y el propio archivo dice que no se
  debe commitear. Hacer `git rm -r --cached` y añadirlos a `android/.gitignore`.
- [x] **Quitar la dependencia `printers = "2.2.1"`** (`Cargo.toml:29,32`): no se usa
  en ninguna parte.
- [x] **Borrar código muerto:**
  - el struct `PowerShellPrinter` en `windows.rs`;
  - `is_supported_mobile()` en `mobile.rs` (siempre es `true` en `cfg(mobile)`);
  - el método comentado `get_command_bit_image` en `image_code.rs`.
- [x] **Android `build.gradle.kts`:** quitar `material` y `appcompat`, que una
  librería sin interfaz no necesita.
- [x] **Arreglar los avisos de clippy** (`div_ceil`, `io::Error::other`,
  `RangeInclusive::contains`, etc.; `module_inception` queda permitido a propósito
  porque `qr/qr.rs` es la convención del proyecto) y pasar `cargo fmt` a todo el
  crate. El CI ya exige `cargo clippy -- -D warnings` y `cargo fmt --check`.
- [x] **Añadir CI** en `.github/workflows/ci.yml`:
  - `cargo fmt --check`, y `cargo clippy -- -D warnings` y `cargo test` en
    Linux, Windows y macOS;
  - Android: `cargo clippy` para el target y build de la librería con Gradle;
  - iOS: `cargo clippy` para el target, que también compila el paquete Swift;
  - `tsc --noEmit` y `bun run build` para `guest-js`.
- [x] **Actualizar dependencias:** `image` 0.25, `base64` 0.23, `kamadak-exif` 0.6,
  TypeScript 6, rollup y acciones del CI. Los mínimos hacia las apps (`tauri` 2.9.5,
  `@tauri-apps/api` 2.10.1, `core-ktx` 1.13.1) no se suben a propósito, para no
  obligar a las apps a actualizarse. `rust-version` pasa a 1.88.
- [x] **Añadir `CHANGELOG.md`** empezando por 2.1.0.
- [x] **Tests nativos:** la lógica pura (identificadores, rutas, troceado BLE,
  timeouts Bluetooth) se movió a `PrinterIdentifier.kt` / `PrinterIdentifier.swift`
  y tiene tests; el CI los corre (JUnit en Gradle, XCTest en un simulador iOS).

---

## Fase 3 — Diseño de la API (minor/major, cambia la API)

### 3.1 Errores tipados

- **Archivos:** `src/error.rs`, `src/desktop.rs`, `src/mobile.rs`, `guest-js/index.ts`
- **Problema:** todo llega al JS como un string (`Error::Io(InvalidInput)`), así que
  no se puede distinguir "impresora no encontrada" de "datos inválidos".
- **Solución:** variantes concretas (`InvalidInput`, `PrinterNotFound`,
  `PermissionDenied`, `ConnectionFailed`, `Timeout`, `Io`…) serializadas como
  `{ kind, message }`, con su tipo correspondiente en TypeScript.
- **Pendiente para la 3.0:** las apps que tratan el error como un texto (por ejemplo
  `String(e)` o `e.includes(...)`) dejarían de funcionar.

### 3.2 ✅ (en parte) Enums en vez de strings

- **Archivos:** `src/models/print_sections.rs`, `src/models/paper_size.rs` y los
  módulos de `commands_esc_pos`
- **Problema:** `PaperSize::from_string`, `align`, `font`, `size`,
  `barcode_type`, `error_correction`, `feed_type`, `mode`… vuelven al valor por
  defecto sin avisar, así que un error de tipeo pasa desapercibido.
- **Solución:** enums de serde con `rename_all = "snake_case"` (y `alias` donde haga
  falta). El JSON que manda el JS no cambia, pero un valor inválido da un error claro.
- **Hecho:** un valor inválido da un error con la lista de los aceptados
  (`parse_choice`), y las mayúsculas dan igual.
- **Pendiente para la 3.0:** los campos siguen siendo `String`. Cambiarlos a enums
  rompería la compilación de las apps que usan los modelos desde Rust.
- **Hecho también:** los números fuera de rango (por ejemplo `size: 20` en un QR) dan
  error en vez de usar el valor por defecto (`check_range`).

### 3.3 ✅ Límites al decodificar imágenes

- **Archivo:** `src/commands_esc_pos/image_escpos/image_processor.rs`
- **Problema:** un PNG malicioso o enorme puede reventar la memoria.
- **Solución:** decodificar con `image::ImageReader` y `Limits` (dimensiones y bytes
  máximos) y devolver `InvalidInput` si se superan.
- **Hecho:** 16384 píxeles por lado y 256 MB ya decodificada. El crate `image` ya
  limitaba a 512 MB por defecto, pero es demasiado para un móvil.

---

## Fase 4 — Features nuevas

- [x] **Impresión directa por TCP en escritorio.** Si el identificador es
  `host:port` (por ejemplo `192.168.1.50:9100`), abrir un `TcpStream` sin pasar por
  CUPS o el spooler. Así escritorio queda igual que Android e iOS. Es la mejora de
  más valor para el usuario final.
- [x] **Cola por impresora.** Serializar los trabajos dirigidos a la misma impresora
  (sobre todo Bluetooth, donde dos trabajos compiten por el socket). Hecho en Rust
  (`PrinterQueues`) para Android e iOS; en escritorio ya lo hace el sistema. En
  Android, usar a la vez el nombre y la MAC de una misma impresora crea dos colas.
- [x] **Android: hostnames e IPv6.** `networkRegex` en `Thermal_Printer_Plugin.kt`
  solo acepta IPv4 con puerto; `impresora.local:9100` o IPv6 no funcionan.
- [x] **Estado real de la impresora** (papel, tapa, errores) con `DLE EOT n`, que
  ya se usa en Bluetooth para confirmar la entrega.
- [x] **Documentar en el README** que `setLogo` (`FS q`) escribe en la memoria flash
  de la impresora y que usarlo en cada ticket la desgasta.

---

## Orden sugerido de PRs

| PR | Contenido | Versión |
|----|-----------|---------|
| 1 | Fase 2 primero (higiene + CI), para que el CI valide lo demás | 2.1.6 |
| 2 | Fase 1 (bugs 1.1–1.6) | 2.1.6 |
| 3 | Fase 3: límites de imagen, valores y números inválidos | 2.2.0 |
| 4+ | Fase 4, una feature por PR | 2.2.0 |
| 5 | Errores tipados y enums en Rust (ver abajo) | 3.0.0 |

---

## Pendiente para la 3.0

Rompen las apps, así que conviene sacarlos juntos para romperlas una sola vez.

- [ ] **Errores tipados** (3.1). Es lo de más valor: la app podría distinguir
  "impresora no encontrada" de "sin permiso" o "datos inválidos".
- [ ] **Enums en Rust** (3.2). Un valor mal escrito fallaría al compilar. Para las
  apps de JS no cambia nada, y hoy ya da un error claro al imprimir.

### Fallos encontrados al hacer las vistas previas

Cambian lo que se imprime, así que van en su propio PR (2.2.1). Las vistas previas de
`docs/examples` muestran hoy el comportamiento con estos fallos.

- [ ] **`ESC !` apaga la negrita.** `get_styles_diff` cambia el tamaño con `ESC !`
  después de `ESC E`, y `ESC !` también fija la negrita, el subrayado y la fuente. Por eso
  los subtítulos (negrita forzada) y los textos grandes en negrita salen sin negrita.
  Arreglo: cambiar el tamaño con `GS !`, que solo toca el tamaño.
- [ ] **Cortes invertidos.** Con avance (`GS V m n`), Epson define `m = 65` como corte
  completo y `m = 66` como parcial, y el plugin los usa al revés (`CUT_MODE_PARTIAL = 65`).
- [ ] **Estilos de las celdas de tabla.** Se aceptan pero se ignoran: toda la tabla sale con
  los estilos globales y alineada a la izquierda. Lo esperable es respetar al menos `bold` y
  `align` de cada celda.
- [ ] **CODE128 sin juego de caracteres.** Epson exige que los datos empiecen por `{A`,
  `{B` o `{C`; el plugin los manda tal cual, y en impresoras estrictas puede no imprimirse.

### Limitaciones conocidas

No rompen nada, así que pueden salir en cualquier versión.

- [ ] **Escritorio: las impresoras de red no se listan.** `list_thermal_printers`
  solo devuelve las instaladas en CUPS o Windows; hay que saber la dirección
  `host:port`. Se podría buscar con mDNS (`_pdl-datastream._tcp`), como ya hace iOS.
- [ ] **Estado de impresoras del sistema.** `get_thermal_printer_status` no funciona
  con las instaladas en CUPS o Windows, porque el sistema no deja leer lo que
  contesta la impresora. Como mucho se podría dar el estado de la cola (pausada,
  sin conexión) que reporta el sistema.
- [ ] **Android: dos colas para una misma impresora.** Usar a la vez el nombre y la
  MAC de una impresora Bluetooth crea dos colas, y esos trabajos pueden chocar. Se
  arregla resolviendo el nombre a la MAC antes de encolar.
