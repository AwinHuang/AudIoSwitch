# AudIoSwitch

[English](README.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [Deutsch](README.de.md) · [Français](README.fr.md) · **Español**

**Varios dispositivos, un solo atajo para cambiar de perfil.**

¿Usas altavoces para trabajar, auriculares para reuniones y un micrófono aparte para jugar? Guarda cada pareja de salida y entrada predeterminadas de Windows en un perfil. Como con `Alt+Tab`, mantén pulsadas las teclas para ver los perfiles y suéltalas para aplicar. Para ver una película, envía el sonido al televisor sin cambiar de micrófono.

[**Descargar ZIP portátil para Windows x64**](https://github.com/AwinHuang/AudIoSwitch/releases/latest) · En **Assets**, elige el archivo que termina en `-windows-x64.zip`.

![Switcher muestra los perfiles Trabajo, Reunión, Juego y Película](docs/assets/readme/es/switcher-light.png)

El perfil Trabajo está activo. Al soltar las teclas se aplica Reunión, marcado con un borde turquesa. Los dispositivos son simulados.

[Tema oscuro](docs/assets/readme/es/switcher-dark.png) · [Perfiles](docs/assets/readme/es/profiles.png) · [Editar perfil](docs/assets/readme/es/editor.png)

<details>
<summary>Ver cómo cambiar de Trabajo a Juego y volver (GIF)</summary>

![Primero se muestra la vista previa de Reunión y después se aplica Juego. Al recorrer los perfiles en sentido inverso se vuelve a Trabajo.](docs/assets/readme/es/switcher.gif)

</details>

[Instalación](#instalación) · [Primer cambio](#primer-cambio) · [Atajos](#atajos) · [Personalización](#personalización) · [Preguntas frecuentes](#preguntas-frecuentes) · [Actualizaciones y copias de seguridad](#actualizaciones-y-copias-de-seguridad) · [Desarrollo y licencia](#desarrollo-y-licencia)

## Instalación

Probado en Windows 11 x64. Quedan combinaciones de hardware por verificar. Extrae el ZIP de [Releases](https://github.com/AwinHuang/AudIoSwitch/releases) en una carpeta con permiso de escritura y abre `AudIoSwitch.exe`. Los ajustes se guardan junto al EXE de forma predeterminada. Compara el SHA-256 con el archivo `.zip.sha256` correspondiente. **Source code (zip)** y **Code → Download ZIP** solo incluyen el código fuente.

**Cambiar el idioma** — En **Ajustes → General → Idioma de la interfaz**, elige un idioma o **Idioma del sistema** y pulsa **Guardar ajustes**. El cambio es inmediato. Los seis idiomas funcionan sin conexión.

### Compilar desde el código fuente

Instala Visual Studio Build Tools con **Desarrollo para el escritorio con C++**, MSVC y Windows SDK. Instala las herramientas Rust MSVC con [rustup](https://rustup.rs/). Clona o extrae el proyecto y ejecuta `cargo build --release --locked` en PowerShell desde la carpeta de `Cargo.toml`. Copia `target\release\AudIoSwitch.exe` a otra carpeta con permiso de escritura antes de abrirlo para conservar los ajustes al ejecutar `cargo clean`.

## Primer cambio

1. Con los altavoces y el micrófono USB activos, pulsa **Perfiles → Crear con los dispositivos actuales**. Llama al perfil **Trabajo**, comprueba ambos dispositivos y pulsa **Guardar**.
2. Pulsa **Duplicar** junto a Trabajo y llama a la copia **Reunión**. Usa **Elegir dispositivo** en **Salida** y **Entrada** para elegir los auriculares y su micrófono. Para seguir usando el micrófono activo, selecciona **Mantener** en Entrada.
3. **Guardar** por sí solo no cambia el audio. Pulsa **Vista previa** y luego `Esc` para cerrar Switcher sin cambiar nada.
4. Pulsa **Aplicar** junto a Reunión. Comprueba el estado **Aplicado** y ambos dispositivos. Tras la llamada, pulsa **Aplicar** junto a Trabajo.

## Atajos

Los atajos vienen desactivados. En **Ajustes → Cambio rápido**, pulsa **Grabar**, combina Ctrl, Alt o ambos con una letra o cifra y pulsa **Guardar ajustes**.

- Si grabaste `Ctrl+Alt+J`, pulsa brevemente para avanzar o usa `Ctrl+Alt+Shift+J` para retroceder.
- Mantén pulsado `Ctrl+Alt` y pulsa `J` para ver los perfiles. Usa `J` o las flechas para elegir. Suelta las teclas o pulsa `Enter` para aplicar. Pulsa `Esc` antes de soltarlas para cancelar.
- Para ir directamente a un perfil, escribe por ejemplo `Ctrl+Alt+2` en **Editar → Atajo propio** y pulsa **Guardar**.
- Arrastra el asa izquierda para ordenar los perfiles. Pulsa **Orden fijo** para pasar a **Recientes**. Haz clic en el icono de la bandeja para elegir un perfil o doble clic para volver a la ventana.

## Personalización

En **Editar → Icono del perfil**, elige un icono o **Importar imagen** y pulsa **Guardar**. Cambiar la imagen en **Dispositivos** actualiza de inmediato todos los perfiles que usan ese dispositivo.

## Preguntas frecuentes

- **¿Sigue activo el micrófono equivocado?** Solo cambian los dispositivos predeterminados normales de Windows. Se mantienen el dispositivo predeterminado de comunicaciones y las asignaciones de cada aplicación. Elige la opción predeterminada del sistema en tu aplicación de reuniones. El cambio durante la llamada depende de la aplicación.
- **¿Sin conexión o con diferencias?** Los dispositivos disponibles aún pueden cambiar. Vuelve a conectar el dispositivo y pulsa **Volver a aplicar**. Se respetan los cambios manuales en Windows.
- **¿Qué hace ×?** De forma predeterminada oculta la ventana y los atajos siguen activos. Para salir, haz clic derecho en el icono de la bandeja y selecciona **Salir de AudIoSwitch**.
- **¿Qué ocurre al iniciar?** Al iniciar normalmente se aplica una vez la última selección. **Quitar selección** conserva los dispositivos actuales y evita aplicarla al próximo inicio. Para el inicio automático, activa **Iniciar al entrar en Windows** y pulsa **Guardar ajustes**.

## Actualizaciones y copias de seguridad

Sal del programa y reemplaza solo el EXE. Conserva `AudIoSwitch.toml`, las imágenes y los demás ajustes. Guarda los cambios antes de **Ajustes → Exportar ZIP**. Protege el archivo sin cifrar que incluye nombres, ID de dispositivos e imágenes en uso.

Con **Restaurar desde ZIP**, revisa las diferencias antes de sustituir los ajustes, incluido el idioma. Se mantienen la carpeta local y la preferencia de inicio. En otro equipo, usa **Dispositivos → Reasignar** para los dispositivos ausentes. Ninguna operación cambia el audio al instante. Comprueba los dispositivos y pulsa **Aplicar** o **Volver a aplicar**.

## Desarrollo y licencia

Desarrollado con Rust, GPUI y Win32. Documentación técnica en chino tradicional — [ARCHITECTURE](docs/ARCHITECTURE.md) · [AUDIO](docs/AUDIO.md) · [CONFIGURATION](docs/CONFIGURATION.md) · [UI-UX](docs/UI-UX.md) · [I18N](docs/I18N.md) · [TESTING](docs/TESTING.md) · [VALIDATION](docs/VALIDATION.md) · [RELEASING](docs/RELEASING.md) · [TODO](TODO.md)

Se distribuye bajo la [licencia MIT](LICENSE). [Tabler Icons v3.34.1](https://github.com/tabler/tabler-icons/tree/v3.34.1) tiene una [licencia MIT independiente](assets/tabler/LICENSE). Incluye ambas al redistribuir el programa.
