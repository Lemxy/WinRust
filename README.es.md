<p align="center"><img src="assets/logo.svg" alt="WinRust" width="140"></p>

<h1 align="center">WinRust</h1>

<p align="center"><b>Tu Windows, sin lo innecesario.</b><br>La barra de tareas, el Explorador de archivos, la búsqueda de archivos y el Administrador de tareas reconstruidos en Rust: nativos, diminutos y rápidos.</p>

<p align="center">
  <a href="https://github.com/Lemxy/WinRust/releases/latest"><img src="https://img.shields.io/github/v/release/Lemxy/WinRust?style=for-the-badge&logo=github&label=release&color=B7410E" alt="Latest release"></a>
  <a href="https://github.com/Lemxy/WinRust/releases"><img src="https://img.shields.io/github/downloads/Lemxy/WinRust/total?style=for-the-badge&label=downloads&color=0078D4" alt="Downloads"></a>
  <a href="https://github.com/Lemxy/WinRust/actions/workflows/build.yml"><img src="https://img.shields.io/github/actions/workflow/status/Lemxy/WinRust/build.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=build" alt="Build"></a>
  <a href="https://discord.gg/5H4r7kBsxP"><img src="https://img.shields.io/badge/Discord-join-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Discord"></a>
</p>
<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D4?style=flat-square" alt="Windows 10 | 11 x64">
  <img src="https://img.shields.io/badge/made%20with-Rust-B7410E?style=flat-square&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/no-.NET%20%C2%B7%20Electron-6E5494?style=flat-square" alt="No .NET, no Electron">
  <img src="https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-555?style=flat-square" alt="License">
  <a href="https://github.com/Lemxy/WinRust/stargazers"><img src="https://img.shields.io/github/stars/Lemxy/WinRust?style=flat-square&logo=github&color=E3B341" alt="Stars"></a>
</p>

<p align="center">
  <a href="https://github.com/Lemxy/WinRust/releases/latest"><b>⬇ Descargar WinRust.exe</b></a> ·
  <a href="#instalar">Instalar</a> ·
  <a href="#qué-se-instala">Qué incluye</a> ·
  <a href="#comunidad">Comunidad</a> ·
  <a href="https://discord.gg/5H4r7kBsxP">Discord</a>
</p>

<p align="center"><a href="README.md">English</a> | <a href="README.ru.md">Русский</a> | <a href="README.ja.md">日本語</a> | <a href="README.pt-BR.md">Português (Brasil)</a> | <a href="README.zh.md">简体中文</a> | <b>Español</b></p>

![La barra de WinRust con su menú de ajustes, tema Ruby](docs/screenshots/taskbar.webp)

> [!WARNING]
> **Lee esto primero.** WinRust desactiva la Búsqueda de Windows, oculta la barra de tareas y puede desactivar Explorer como shell. El ejecutable no está firmado digitalmente, así que SmartScreen mostrará una advertencia. Se crea un punto de restauración antes de instalar, pero pruébalo primero en un equipo secundario o una máquina virtual.

## Por qué WinRust

<table>
<tr>
<td width="33%" valign="top">⚡ <b>Rápido</b><br>Una ventana de carpeta abre en 60 ms en lugar de 420 ms; buscar en toda la unidad C: tarda 45 ms (<a href="#benchmark">mediciones</a>).</td>
<td width="33%" valign="top">🪶 <b>Ligero</b><br>Todo el shell consume 46 MB de memoria; explorer.exe consumía 366 MB.</td>
<td width="33%" valign="top">🦀 <b>Nativo</b><br>Pequeños programas Win32: sin .NET y sin Electron.</td>
</tr>
<tr>
<td width="33%" valign="top">↩️ <b>Reversible</b><br>Cada valor se guarda antes de cambiarse y se restaura al desinstalar. Un botón lo elimina todo.</td>
<td width="33%" valign="top">🎨 <b>A tu gusto</b><br>Ocho estilos (Ruby, Terminal, Floating dock, Windows 98 y más), cualquier color, la barra en cualquier borde, English, Русский, 日本語, Português, 简体中文 o Español.</td>
<td width="33%" valign="top">💬 <b>Comunidad</b><br>Ayuda, ideas y configuraciones en inglés y ruso en <a href="https://discord.gg/5H4r7kBsxP">Discord</a>.</td>
</tr>
</table>

## Capturas

| Ejecutar (Win+R) | Gestor de archivos |
|---|---|
| ![Cuadro Ejecutar con comandos recientes](docs/screenshots/run.webp) | ![rust-explorer, tema Ruby](docs/screenshots/explorer.webp) |

**Administrador de tareas** (interfaz en ruso)

![Administrador de tareas](docs/screenshots/task-manager.webp)

## Instalar

1. Descarga `WinRust.exe` desde la [última versión](https://github.com/Lemxy/WinRust/releases/latest) (Windows 10/11, x64).
2. Ejecútalo como administrador.
3. Elige **Rápida (recomendada)** y pulsa **Instalar**: búsqueda, Administrador de tareas, la barra, Configuración, análisis de disco y visor de fotos, sin eliminar nada y manteniendo Explorer en su lugar. O elige **Personalizada (avanzado)** para marcar tú mismo los componentes, incluido `rust-explorer` (reemplaza el shell de Windows Explorer; también disponible como interruptor **Reemplazar Explorer** en el engranaje de la fila `topbar`) y los extras. Se instalan en el orden correcto; si uno falla o se omite no detiene a los demás, y la última página muestra el resultado de cada componente.

**Pruébalo primero:** si no hay nada instalado, la primera página incluye **Probar 15 minutos sin instalar**: la barra, Inicio y los ajustes rápidos se ejecutan desde una carpeta temporal, luego se cierran y vuelve la barra de tareas de Windows. No se instala nada.

La Búsqueda de Windows es opcional: en un Windows recortado (por ejemplo, una imagen LTSC sin el servicio Windows Search), ese paso se omite con una advertencia en lugar de hacer fallar la instalación.

Si UAC pide la contraseña de **otro administrador**, los ajustes por usuario (entradas de inicio, tareas programadas, perfil de PowerShell, permisos de búsqueda) siguen aplicándose al usuario que inició la sesión, no al administrador introducido. Si el instalador no puede identificar quién es, se detiene antes de cambiar nada.

**Actualizaciones automáticas:** tras la primera instalación, una tarea programada `WinRust-update` (se ejecuta como SYSTEM, sin aviso UAC) comprueba la última versión al arrancar y una vez al día. Descarga el nuevo `WinRust.exe` (y cualquier programa que una versión publique aparte), verifica cada archivo contra un manifiesto firmado con la clave del proyecto (se rechazan versiones alteradas o sin firmar); luego el nuevo `WinRust.exe` reemplaza los programas instalados que difieran de los que contiene. Solo se reemplazan archivos que ya están instalados. Un programa en ejecución cambia a la nueva versión la próxima vez que se inicia (al iniciar sesión o reiniciar). Registro: `%ProgramData%\plugin-launcher\install.log` (líneas `autoupdate:`). Para desactivarlas, deshabilita la tarea `WinRust-update` en el Programador de tareas; **Eliminar WinRust** la borra.

**Actualización manual:** descarga el nuevo `WinRust.exe` de la página de lanzamientos, ejecútalo como administrador y pulsa **Actualizar** en la tarjeta Rápida (reinstala lo ya instalado y añade lo que falte), o usa Personalizada. Un `rust-explorer` existente permanece marcado. Tus ajustes y los valores originales guardados de Windows se conservan.

El instalador usa el idioma de tu sistema automáticamente si está disponible (o inglés si no). En su esquina hay una lista desplegable de idiomas — English, Русский, 日本語, Português (Brasil), 简体中文, Español; la misma lista está detrás del engranaje de la barra (**Ajustes de barra → Idioma**), y `rust-settings` la tiene en Personalización (**Idioma de la interfaz**). La elección se guarda en `%ProgramData%\WinRust\lang.txt` (`en`, `ru`, `ja`, `pt`, `zh`, `es`); todos los programas de WinRust en ejecución cambian en menos de un segundo sin reiniciar (las ventanas que construyen textos al abrirse, como menús o encabezados de columna, los mostrarán en el nuevo idioma la próxima vez que se abran).

## Desinstalar

- **Eliminar WinRust** en la primera página del instalador revierte todo: vuelven la Búsqueda de Windows, la barra de tareas, Explorer y los servicios.
- Sin el instalador (por ejemplo, si el antivirus lo borró): **Configuración → Aplicaciones → Aplicaciones instaladas → WinRust → Desinstalar** hace lo mismo que Eliminar WinRust.
- Un plugin a la vez: `plugin-launcher uninstall <plugin>` (ver [Línea de comandos](#línea-de-comandos)).
- **Si la pantalla se queda sin barra de tareas o sin escritorio:** pulsa Ctrl+Alt+Supr → Administrador de tareas → Ejecutar nueva tarea → `explorer.exe`, luego ejecuta el instalador y pulsa Eliminar WinRust.

Al desinstalar, `rust-explorer` restaura los valores de inicio de los servicios y el umbral de agrupación de svchost guardados antes de la instalación. Los servicios cuyo inicio fue modificado también vuelven al estado en ejecución o detenido registrado antes del cambio. Las instalaciones antiguas solo pueden restaurar los valores que guardaron.

## Qué se instala

| Plugin | Qué obtienes | Qué cambia en Windows |
|---|---|---|
| **rust-search** | Búsqueda de archivos en todas las unidades NTFS, Alt+Espacio. Con topbar, Win+R abre su modo Ejecutar: historial, autocompletado de carpetas (Tab), Ctrl+Shift+Enter ejecuta como administrador. Win+S también abre la búsqueda. Filas instantáneas encima de los archivos: calculadora (`2+2*2`, Enter copia), herramientas y ajustes de Windows por nombre, `kill <nombre>` cierra un programa y los comandos de tus mods. La **tienda de mods** está fijada arriba en Inicio (o escribe `mods`): mods comunitarios en el lenguaje de mods de WinRust (atajos, comandos de búsqueda, temporizadores, reacciones a ventanas / batería / portapapeles, widgets en la barra, expansiones de texto; en sandbox, mostrando permisos antes de instalar), marcados como **✓ Verificado por un moderador** cuando están revisados y firmados ([crea el tuyo](mods/README.md)) | Desactiva el servicio Búsqueda de Windows, bloquea SearchHost.exe y oculta el cuadro de búsqueda de la barra |
| **rtaskmgr-win32** | Administrador de tareas (Ctrl+Shift+Esc lo abre) | `taskmgr.exe` se redirige hacia él (el archivo del sistema queda intacto). También instala el limpiador de disco **rs-du**. La página **Velocidad** tiene interruptores opcionales y reversibles: perfiles Juego / Trabajo (detienen servicios en segundo plano, cierran lanzadores o apps de sincronización y los vuelven a iniciar; con Juego activo, los programas en segundo plano que saturan un núcleo pasan a modo eficiencia), limpiar caché en espera de memoria (ahora o automáticamente mientras corre topbar), bloquear procesos del menú Inicio, widgets y Enlace Móvil de Windows, un `winget upgrade` semanal en lugar de actualizadores de terceros, exclusiones de Defender para cachés de compilación y bibliotecas de juegos, NTFS más rápido (sin fechas de último acceso ni nombres 8.3), archivo hosts bloqueador de anuncios, menos trabajo en segundo plano (apps de Store fuera del segundo plano, sin P2P de actualizaciones, sin retardo de inicio) y desactivar seguridad basada en virtualización / integridad de memoria (juegos más rápidos, menor protección del núcleo; pregunta antes). **Inicio** también lista tareas de inicio de sesión/arranque y servicios de terceros, con cuánto retrasó cada uno los últimos arranques (registro propio de Windows). **Qué va lento** muestra tiempo de controladores (DPC/interrupciones), ventanas colgadas, disco lento y tiempos de arranque. Desinstalar lo revierte todo |
| **topbar** | Barra estilo Windows 11: ventanas, reloj, volumen, menús | Oculta la barra de tareas original. También instala **reshell** (atajos: Win+Ctrl+1/2/3 y Win+\` cambian de escritorio, Win+1..9 abren los botones de la barra, Win+D muestra el escritorio, Win+I abre Configuración, Win+E el gestor de archivos; devuelve la barra de tareas si la barra falla), **rs-du** y un bloque en tu perfil de PowerShell (`zoxide`, `grep`=rg, `ll`=eza, `cat`=bat; no hace nada si no están). El menú del engranaje tiene páginas breves: Tema, Colores y transparencia (cualquier color para la barra y ventanas de WinRust, opacidad de la barra), Aspectos guardados (guarda tus propios estilos y cambia entre ellos), Barra (borde inferior / superior / izquierdo / derecho, tamaño, tamaño de iconos ajustable, ocultar automáticamente, botones a la izquierda como en Windows 10, Inicio en la esquina izquierda, barra en cada monitor, botones reordenables arrastrando) y Restablecer valores predeterminados |
| **rust-explorer** | Gestor de archivos con pestañas y el escritorio | Carpetas y unidades se abren en él; **Explorer deja de ser el shell** (vuelve por sí solo si topbar falla). En instalaciones limpias, ajusta el inicio de InventorySvc, lfsvc y DoSvc, y el umbral de agrupación svchost, si pueden respaldarse. Incluye copiador propio (varios archivos a la vez en SSD, sin búfer para archivos grandes, progreso en la barra de estado) y clic derecho **Comprimir en ZIP** (todos los núcleos) / **Extraer aquí** (ZIP y 7z), motor ZIP propio; un `.zip` se abre como una carpeta (explorar, copiar fuera, abrir archivos dentro). «Mostrar en carpeta» desde otros programas selecciona el archivo (para carpetas comunes: Descargas, Documentos, Escritorio, Imágenes, Música, Vídeos y fijadas, incluso sin ventana abierta); funcionan los botones atrás/adelante del ratón; clic derecho en el escritorio para ocultar o escalar iconos y texto; teléfonos y cámaras aparecen en Dispositivos portátiles (explorar, abrir archivos). Requiere topbar |
| **wiztree** | Mapa de uso del disco («WinRust Disk» en Inicio) | Nada, aparte del archivo y un acceso directo |
| **photoview** | Visor de fotos rápido | Lo añade a «Abrir con» (no se establece como predeterminado) |
| **rust-settings** | Configuración en Rust: pantalla (resolución, frecuencia), sonido (volumen), plan de energía y espacio en disco, volumen por app y elección de dispositivo, luz nocturna, disposición de pantallas arrastrando, adaptadores de red, Wi-Fi en cada adaptador (contraseña o 802.1X), VPN y proxy, zona móvil (nombre, contraseña), Bluetooth, aplicaciones, Windows Update, limpieza de disco, tema, acerca de | Nada, aparte del archivo y un acceso directo. Win+I y los menús de la barra abren esta ventana en lugar de la Configuración de Windows (solo unas pocas secciones poco frecuentes siguen abriendo las del sistema) |
| **debloat** | Desactiva: telemetría, diagnósticos, Copilot, Recall, anuncios en Inicio, Edge en segundo plano | Servicios y políticas del registro; los valores antiguos se guardan y restauran al desinstalar. **Solo línea de comandos:** `install debloat --yes` |
| **purge** | Elimina apps preinstaladas como Tiny11: Clipchamp, Noticias, El tiempo, capas de Xbox, Teams, Cortana, Widgets, Skype y más, además de tareas de telemetría | **IRREVERSIBLE, sin deshacer.** Las apps se eliminan para todos los usuarios y de la imagen; Store, Configuración, Inicio y runtimes permanecen. Ejecuta `purge.exe` primero: solo lista. **Solo línea de comandos:** `install purge --yes` (OneDrive y Edge: `purge.exe --apply --onedrive --edge`) |

Cada cambio es reversible: desinstalar restaura los valores que había antes.

## Estilos

El engranaje en el extremo izquierdo de la barra abre **Ajustes de barra**; un estilo elegido en su página **Tema** se aplica al instante a la barra, al gestor de archivos (`rust-explorer`) y a la ventana de búsqueda (Alt+Espacio):

| Estilo | Apariencia |
|---|---|
| **Normal** | Azul Windows 11, la barra abajo |
| **Terminal** | Verde sobre negro, Consolas, esquinas cuadradas |
| **Dock flotante** | Una barra en forma de píldora en el centro; las ventanas maximizadas ocupan toda la pantalla, el dock se desliza sobre ellas y vuelve en el borde inferior |
| **Mosaico** | Barra fina arriba, acento ámbar, redondeada como Normal; «Mosaico de ventanas» coloca las ventanas abiertas lado a lado |
| **Ruta blanca** | Marfil claro con dorado: triángulos low-poly tenues, algunos trazados en dorado, detrás de la barra, sus paneles y `rust-settings` |
| **Rubí** | Granate oscuro con acento rubí brillante: degradado suave de arriba abajo con brillo sutil detrás de la barra y sus paneles |
| **Windows 98** (BETA) | Gris clásico con acento azul marino, esquinas cuadradas, Tahoma. Solo colores, esquinas y fuente: aún sin biseles 3D |
| **Windows 7** (BETA) | Azul cristal estilo Aero con texto blanco |

El menú del engranaje también ajusta la posición de la barra (abajo, arriba, izquierda o derecha: una barra lateral muestra solo iconos y los paneles abren junto a ella), el tamaño de los iconos y ocultar automáticamente. Ctrl+Alt+T organiza las ventanas abiertas en mosaico.

La elección se guarda en `%ProgramData%\WinRust\style.txt`.

## Benchmark

Mediciones puntuales en un equipo (Windows 11 IoT Enterprise 10.0.26300, RTX 4060 Laptop, NTFS). Tómalas como órdenes de magnitud, no cifras de laboratorio.

| Qué | Windows | WinRust | Diferencia |
|---|---|---|---|
| Búsqueda de archivos (`rust-search` en todo C: vs `dir /s` en una carpeta) | 8.340 ms | 45 ms | **185×** · 99,5% más rápido |
| Igual vs `Get-ChildItem -Recurse` | 16.200 – 28.600 ms | 45 ms | **360–636×** · 99,7–99,8% más rápido |
| Abrir una ventana de carpeta (`rust-explorer`, mediana de 5 ejecuciones) | 420 ms | 60 ms | **7×** · 86% más rápido |
| Memoria del shell (`topbar` + `rust-explorer` + `rs-shell` + `reshell` vs `explorer.exe`) | 366 MB | 46 MB | **8×** · 87% menos |
| Igual, más el índice de búsqueda (53 MB) | 366 MB | 99 MB | **3,7×** · 73% menos |
| Tamaño del binario del gestor de archivos (con ZIP y 7z incluidos) | 3.280 KB | 1.179 KB | **2,8×** · 64% menor |
| Tamaño del binario del Administrador de tareas | 5.791 KB | 954 KB | **6×** · 84% menor |
| CPU en reposo de la barra (`topbar` tras optimización, % de un núcleo) | 0,00–0,10% (explorer) | 0,05–0,10% | a la par que Explorer |
| Copiar 5.000 archivos pequeños, ~160 MB (`rust-explorer`: IFileOperation, motor de Explorer, vs su propio copiador) | 16,3 s | 2,3 s | **7×** · 86% más rápido |
| Copiar un archivo de 1 GB (igual) | 0,58 s | 0,60 s | igual |
| Empaquetar esos 5.000 archivos en ZIP (`Compress-Archive` vs Comprimir en ZIP de `rust-explorer`) | 48,4 s | 0,75 s | **64×** · 98% más rápido |

En resumen: **64–99% más rápido o pequeño en las pruebas de tamaño/velocidad, igual en CPU en reposo y al copiar un archivo grande.** Matices: `rs` busca en un índice MFT ya listo (cuesta 53 MB de memoria), mientras que `dir` y PowerShell recorren el disco desde cero; `explorer.exe` seguía abierto con sus ventanas durante la prueba, así que el ahorro de memoria está ligeramente sobreestimado; no se compararon Windows Search ni el Administrador de tareas original. Las pruebas de copia y ZIP (`cargo test -p rust-explorer --release bench -- --ignored`) fueron ejecuciones únicas sobre datos recién escritos, así que ambos leían de la caché en memoria; nuestro ZIP fue algo mayor (0,9 MB vs 0,7 MB) porque cada archivo se comprime en su propio núcleo.

### Carga en segundo plano

Los programas que siguen ejecutándose, antes y después de la reescritura orientada a eventos de la v0.5.7, en el mismo equipo: tiempo de CPU usado durante 60 s con el escritorio inactivo (`TotalProcessorTime` del proceso), memoria privada y manejadores abiertos. «Antes» corresponde a la compilación instalada justo antes de ese cambio.

| Programa | CPU en reposo antes | CPU en reposo después | Memoria privada antes | después | Manejadores antes | después |
|---|---|---|---|---|---|---|
| topbar | 6,3 ms/s (0,63% de un núcleo) | 0,5 ms/s (0,05%) | 9,2 MB | 7,7 MB | 459 | 426 |
| rs-launcher (Alt+Espacio, oculto) | 6,3 ms/s (0,63%) | 0 | 12,7 MB | 1,4 MB | 800 | 110 |
| rs-shell | 2,1 ms/s (0,21%) | 0 | 1,2 MB | 1,3 MB | 95 | 102 |
| rs (servicio de índice de búsqueda) | 0 | 0,26 ms/s | 59,6 MB | 56,7 MB | 70 | 70 |

Qué cambió: la barra sigue eventos de ventana en lugar de listar todas las ventanas dos veces por segundo, y dibuja su fondo una sola vez en vez de en cada fotograma; `rs-launcher` dejó de refrescar toda la lista de procesos cada 2 s; `rs-shell` dejó de lanzar `reg.exe` y hacer instantáneas de procesos. La fila de CPU en reposo de la tabla anterior se midió de otro modo, antes de este trabajo.

## Comunidad

<p align="center">
  <a href="https://discord.gg/5H4r7kBsxP"><img src="https://img.shields.io/badge/Discord-WinRust%20community-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Discord" height="42"></a>
</p>
<p align="center">Dudas, ayuda, ideas y tus configuraciones: charla con otros usuarios y con el desarrollador, en inglés y ruso.</p>

- **¿Encontraste un fallo o quieres una función?** [Abre un issue](https://github.com/Lemxy/WinRust/issues/new). Indica tu versión de Windows y qué plugins tienes instalados; si participa el instalador, adjunta el final de `%ProgramData%\plugin-launcher\install.log`. En inglés o ruso está bien.
- **Las Pull Requests son bienvenidas.** Una corrección o una función por PR, compilada y probada (`cargo test --workspace`). Las PR grandes que mezclan muchos cambios son difíciles de revisar y se cierran.
- **Las traducciones** viven en el código: las macros `t!` / `tf!` en `common/`. Un idioma nuevo implica añadirlo ahí y en cada texto.

---

## Para desarrolladores

### Estructura
```
src/            el instalador (plugin-launcher.exe)
  main.rs         la tabla de plugins PLUGINS: nombre, textos, par instalar/desinstalar, icono
  install/        qué cambia cada plugin y cómo se deshace (un archivo por plugin)
  cli.rs, ui.rs   la línea de comandos y la ventana; ambos llaman a las mismas funciones de instalación
common/         winrust-common: cambio de idioma (t!/tf!: inglés, ruso, japonés, portugués de Brasil, chino simplificado, español), estilos y paletas de UI, analizador de salida de reg.exe, lector MFT NTFS
plugins/        código fuente de cada plugin, cada uno su propio crate
ReShell/        reshell (atajos de escritorio, red de seguridad de topbar), incluido con topbar
payload.txt     los exe embebidos en el instalador y dónde los coloca la compilación
payload/        esos exe una vez compilados (no está en git)
scripts/        compilación, actualización, lanzamiento
```
Todo forma un único workspace de Cargo (un `Cargo.lock`, cada exe en `target\release`). `plugins/rust-search` y `plugins/chrome-rs` se compilan aparte porque necesitan `panic = "unwind"` (ver `Cargo.toml`).

### Añadir un idioma
`t!("русский", "english", ja: "日本語", pt: "português", zh: "中文", es: "español")` y `tf!(…)` devuelven cada texto en el idioma actual (sin `ja:`/`pt:`/`zh:`/`es:`, esos idiomas muestran el texto en inglés). Los idiomas están en el enum `Lang` en `common/src/lib.rs`.

### Compilar
Requiere Windows x64, Rust estable (1.85+) con la cadena de herramientas MSVC.
```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1
```
Resultado: `target\release\plugin-launcher.exe`, con todos los plugins dentro. Cierra primero cualquier instalador en ejecución. Pruebas: `cargo test --workspace` (y `cargo test` en `plugins\rust-search`). CI ejecuta lo mismo en cada push (`.github/workflows/build.yml`).

| Script | Qué hace |
|---|---|
| `build-all.ps1` | todo: plugins → `payload\` → instalador |
| `build-plugins.ps1` | solo plugins → `payload\` (sin recompilar el instalador) |
| `update-plugin.ps1 <plugin>` | recompila y reinstala un plugin ya instalado sin recompilar el instalador (pide admin por UAC) |
| `user-mode.ps1`, `dev-update.ps1` | modo desarrollador: ejecuta `topbar`, `rust-explorer`, `rs-shell` y `reshell` desde `%LOCALAPPDATA%` sobre Explorer e intercámbialos sin admin |
| `bench.ps1` | el benchmark de búsqueda y Administrador de tareas |
| `publish.ps1`, `release.ps1` | commit y push; lanzamiento en GitHub con `WinRust.exe` |

### Línea de comandos
Desde una terminal **con derechos de administrador**:
```
plugin-launcher list
plugin-launcher install <plugin>... --yes (uno o más nombres, o `all` para los componentes predeterminados; sin --yes solo muestra advertencias)
plugin-launcher update <plugin>|all        (reinstala desde payload\ junto al exe)
plugin-launcher uninstall <plugin>
plugin-launcher rollback --yes           (elimina todo)
plugin-launcher try [minutes]            (la barra durante 15 min desde una carpeta temporal, luego todo como estaba)
plugin-launcher autoupdate               (una comprobación de actualización ahora: lo que ejecuta la tarea WinRust-update)
```

Para incluir `rust-explorer` en una instalación masiva limpia, ejecuta `plugin-launcher install all rust-explorer --yes`. Si `topbar` ya está instalado, puedes instalar `rust-explorer` por separado.
Varios plugins en un mismo comando se instalan en el orden de la tabla (`topbar` antes que `rust-explorer`); que uno falle no detiene al resto. Códigos de salida: 0 éxito, 1 error (al menos un plugin falló), 2 argumentos incorrectos o falta `--yes`. Sin argumentos se abre la ventana. Registro de instalación: `%ProgramData%\plugin-launcher\install.log`.

### Añadir un plugin
1. Un crate en `plugins/<name>`, añadido a `members` en el `Cargo.toml` raíz.
2. Una línea en `payload.txt`.
3. `src/install/<name>.rs` con un par instalar/desinstalar (y una línea `mod` en `src/install/mod.rs`). Guarda los valores originales antes de cambiar nada para que desinstalar pueda devolverlos.
4. Una entrada en `PLUGINS` (`src/main.rs`). La ventana, su altura y la línea de comandos lo detectan automáticamente.

## Licencia

Licenciado bajo [MIT](LICENSE-MIT) o [Apache-2.0](LICENSE-APACHE), a tu elección.

---

<p align="center">
  <img src="assets/logo.svg" alt="" width="42"><br>
  <sub>Hecho con Rust · <a href="https://discord.gg/5H4r7kBsxP">Discord</a> · <a href="https://github.com/Lemxy/WinRust/issues/new">Reportar un fallo</a> · Dale estrella al repo si WinRust te resulta útil</sub>
</p>
