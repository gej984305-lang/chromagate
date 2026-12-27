# ChromaGate

[English](README.md) | [Русский](README.ru.md) | [Deutsch](README.de.md) | Español | [Français](README.fr.md) | [Polski](README.pl.md) | [Português](README.pt.md) | [Türkçe](README.tr.md)

ChromaGate es una aplicación de Windows que cambia el color y la gamma del monitor para un juego o programa concreto. Cuando entras en el juego, se activa su preajuste. Cuando sales, vuelve tu color anterior.

La interfaz está disponible en ruso, inglés, alemán, español, francés, polaco, portugués y turco. Toma el idioma de Windows automáticamente en el primer inicio y puedes cambiarlo en la pestaña "Avanzado".

## Qué hace

- Guarda un conjunto de preajustes para cada juego con temperatura de color, brillo, tono, contraste, saturación y gamma.
- Activa el preajuste cuando la ventana del juego está activa, en el monitor donde se encuentra.
- Encuentra la ventana por nombre de `.exe`, título (completo o parcial) o expresión regular. Cada preajuste puede tener su propia aplicación.
- Cambia de preajuste con teclas, combinaciones o botones del ratón.
- Muestra el color normal mientras mantienes pulsada la tecla de comparación.
- Muestra una vista previa en vivo aproximada con un fotograma de la ventana del programa.
- Exporta e importa preajustes y perfiles en JSON, y perfiles como códigos de texto `CG2:`.
- Funciona en la bandeja del sistema y puede iniciarse con Windows.
- Permite dejar sin cambios los monitores que elijas.

## Compatibilidad de tarjetas gráficas

| Ajuste | AMD | NVIDIA | Otras |
| --- | --- | --- | --- |
| Saturación, tono | Controlador (ADL) | Controlador (NvAPI) | No disponible |
| Brillo, contraste, temperatura | Controlador (ADL) | Rampa gamma | Rampa gamma |
| Gamma | Rampa gamma | Rampa gamma | Rampa gamma |

Las funciones de NvAPI para saturación y tono no están documentadas por NVIDIA, por lo que una actualización del controlador podría romperlas.

Si el PC tiene cargado el controlador de AMD, un monitor conectado a una gráfica de un tercer fabricante solo recibe gamma.

## Instalación

Necesitas Windows 10 de 64 bits o posterior.

1. Descarga `chromagate.exe` desde la página [Releases](../../releases).
2. Colócalo en una carpeta con permisos de escritura, como `D:\Apps\ChromaGate`. Los ajustes se guardan junto al `.exe`, así que evita `Program Files`.
3. Ejecútalo.

El `.exe` no está firmado digitalmente, por lo que Windows SmartScreen puede mostrar un aviso la primera vez.

## Primeros pasos

1. En la pestaña "Mis juegos", pulsa "Añadir juego" y elige un programa abierto o un archivo `.exe`.
2. Se crean dos preajustes, "Normal" y "Brillante". F8 alterna entre ellos.
3. Haz clic en un preajuste y mueve los controles. Los cambios se aplican y guardan al instante.

Para desactivar la corrección de color, pulsa "Desactivar color" arriba o en el menú de la bandeja.

Cerrar la ventana envía ChromaGate a la bandeja. Para salir, haz clic derecho en el icono y elige "Salir".

## Si Windows rechaza una gamma fuerte

Windows limita cuánto puede cambiar la rampa gamma. La pestaña "Avanzado" tiene un botón que quita ese límite. Pide permisos de administrador, establece `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ICM\GdiICMGammaRange` en `256` y surte efecto tras reiniciar.

Para revertirlo, borra ese valor del registro y reinicia el PC.

## Archivos que crea la aplicación

| Archivo | Contenido |
| --- | --- |
| `config.json` | Tus juegos, preajustes y ajustes |
| `originals.json` | El color que tenía cada monitor antes de que ChromaGate lo cambiara |
| `config.json.bak`, `originals.json.bak` | Copia de un archivo que la app no pudo leer |
| `config.before-import-*.json` | Ajustes guardados antes de una importación completa |
| `crash.log` | Detalles de fallos |

Si la app o el PC fallan con un preajuste activo, abre ChromaGate y pulsa "Desactivar color" para restaurar el color guardado.

## Juegos y sistemas antitrampas

ChromaGate no inyecta código en los juegos ni lee su memoria. Cambia el color mediante el controlador gráfico y Windows. Comprueba qué ventana está activa, consulta a Windows el nombre del archivo de ese proceso y lee el teclado y el ratón para tus atajos. Para la vista previa captura la ventana del programa, y solo mientras ChromaGate está activa.

Ningún desarrollador de antitrampas la ha aprobado. Revisa las reglas de tu juego y úsala bajo tu propio riesgo.

## Compilar desde el código fuente

Instala [Rust](https://rustup.rs) con las herramientas MSVC y ejecuta:

```bat
cargo test
cargo build --release
```

El binario se genera en `target\release\chromagate.exe`. `build.bat` compila y lo copia a la carpeta del proyecto.

## Créditos

La interfaz usa [egui](https://github.com/emilk/egui). Los ID de funciones de NVIDIA provienen de [NvAPIWrapper](https://github.com/falahati/NvAPIWrapper).

## Licencia

[MIT](LICENSE)
