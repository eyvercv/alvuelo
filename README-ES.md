<p align="center">
  <img src="./.github/banner-es.png" alt="Alvuelo" width="100%">
</p>

<p align="center">
  <b>Hablas y ya está escrito.</b><br>
  <i>Dictado por voz para Windows. Pulsas una tecla, hablas y el texto aparece donde tengas el cursor. Todo ocurre en tu equipo.</i><br>
  <sub>Versión 1.2.0 · <a href="https://github.com/eyvercv/alvuelo/releases/latest/download/alvuelo-setup.exe">Descargar</a> · <a href="https://eyver.my/alvuelo/">Web</a> · <a href="https://github.com/eyvercv/alvuelo">Dar una estrella</a></sub>
</p>

<p align="center">
  <a href="#qué-hace">Qué hace</a> ·
  <a href="#marca">Marca</a> ·
  <a href="#tecnología">Tecnología</a> ·
  <a href="#instalar">Instalar</a>
</p>

<p align="center"><sub><a href="README.md">English</a> · Español · <a href="README-ZH.md">中文</a></sub></p>

<p align="center">
  <img src="./docs/imagenes/portada-es.png" alt="La ventana de Alvuelo y la tarjeta que sale al dictar" width="900">
</p>

## Qué hace

Alvuelo convierte tu voz en texto en cualquier programa de Windows. Transcribe **mientras hablas** y al soltar la tecla pega el resultado. No usa servidor, cuenta ni analítica: el modelo de voz vive en tu disco.

### Velocidad

| Momento | Tiempo medido |
| --- | --- |
| Abrir el micrófono al pulsar la tecla | 76–86 ms |
| Cargar el modelo la primera vez | 0,6–0,7 s |
| De soltar la tecla al texto, con unos 11 s de voz | 165, 304 y 320 ms |
| Lo mismo en la primera frase tras cargar el modelo (7,3 s de voz) | 0,63 s |

Medido el 17 de diciembre de 2026 en un portátil con Intel Core i5-1035G1, 32 GB de memoria y sin tarjeta gráfica dedicada, con el modelo Nemotron Streaming en el procesador. Son pocas tomas en un solo equipo: el tuyo puede dar otros números. Los modelos que no transcriben en directo empiezan al soltar la tecla y tardan más.

### Usar

- **Dictar**: `Ctrl + Espacio`. Mantén pulsado mientras hablas, o toca una vez para empezar y otra para terminar. `Esc` cancela.
- **En pantalla** el borde reacciona a tu voz. En **Avanzado → Superposición → En vivo**, las palabras provisionales aparecen en rojo y cambian de color al confirmarse. La marca de verificación aparece cuando termina el pegado.
- **Nemotron Streaming 3.5** muestra palabras mientras hablas. En la vista En vivo, Alvuelo prepara el modelo al abrirse salvo que hayas elegido liberarlo de la memoria de inmediato. Para medirlo con un WAV mono de 16 kHz y 16 bits, usa `alvuelo.exe --transcribe-file voz.wav --live --json`. El tiempo hasta el primer texto incluye el silencio inicial y excluye la carga del modelo.
- **Parakeet Ultra** ofrece avances periódicos en la vista En vivo con **División de audio largo** activada. Usa hasta cuatro segundos recientes y ajusta la frecuencia según la carga. El texto final usa toda la grabación.
- **Historial**: guarda texto y audio para copiar, escuchar o transcribir otra vez. Se puede limitar o borrar solo.
- **Archivos**: suelta un audio en la ventana y lo transcribe.
- **Tus palabras**: añade nombres propios y términos para que los escriba bien. También puede quitar muletillas.
- **Traducir al inglés**, con los modelos que lo permiten.
- **Repaso con IA** (apagado de serie): envía el texto al proveedor que configures para corregirlo. Es la única función que saca tu texto del equipo.
- **29 idiomas** en la interfaz, en claro y oscuro.

### Modelos

El catálogo trae 78 modelos de voz. Alvuelo recomienda según tus idiomas y tu equipo, y dice cuánto ocupa y cómo de rápido va cada uno antes de bajarlo. Con 16 frases de prueba en español en el equipo de arriba:

| Modelo | Espera al soltar | Errores |
| --- | --- | --- |
| Nemotron Streaming 3.5 (en directo) | 268 ms | 2,4 % |
| Canary | 584 ms | 2,9 % |
| Cohere Transcribe | 1149 ms | 1,7 % |

Cada modelo tiene su propia licencia, que se ve en su ficha. Se bajan una vez de Hugging Face y después no hace falta internet.

### Línea de comandos

```
alvuelo.exe --toggle-transcription      empieza o termina un dictado
alvuelo.exe --transcribe-file voz.wav   transcribe un WAV (16 kHz, mono) y sale
alvuelo.exe --list-models --json        modelos disponibles
alvuelo.exe --help                      todo lo demás
```

### Límites

- Solo Windows 10 y 11 de 64 bits.
- En árabe y hebreo, la ventana principal aún no ordena el texto de derecha a izquierda. La tarjeta de dictado sí.
- El instalador no lleva firma de pago, así que Windows puede avisar al abrirlo.
- El instalador está en español e inglés.

## Marca

<p align="center">
  <a href="./marca/video/alvuelo-es.mp4"><img src="./marca/video/alvuelo-es.webp" alt="Ver el vídeo" width="900"></a>
  <br><a href="./marca/video/alvuelo-es.mp4">▶ Ver el vídeo</a>
</p>

**Alvuelo**, de «coger al vuelo»: entender algo en cuanto se dice. El símbolo son unas comillas hechas con dos alas: la voz que se convierte en texto.

- **Archivos**: [logo y símbolo](./marca/logo), [tokens](./marca/tokens) (CSS, SCSS, DTCG, Tailwind) y [manual de marca en PDF](./marca/manual/alvuelo-guidelines.pdf).
- **Color**: rojo `#BF2508` para el símbolo y el botón principal, vino `#4A0F2A` para el ala pequeña, tinta `#251815`, papel `#F5F2F2`. En oscuro, fondo `#170C0A` y rojo `#F9674D`.
- **Tipografía**: Gabarito para los títulos y Hanken Grotesk para lo demás.
- **Movimiento**: las alas llegan batiendo y se asientan sin rebote. Todo respeta «reducir movimiento» de Windows.

## Tecnología

| Capa | Elección |
| --- | --- |
| App | Rust. Interfaz con egui, sin navegador incrustado |
| Tarjeta de dictado | ventana propia de Windows dibujada con Direct2D y DirectWrite |
| Bandeja, atajos e inicio con Windows | Tauri, usado solo como anfitrión |
| Transcripción | ggml en el procesador o, con Vulkan, en la tarjeta gráfica |
| Instalador | Rust y egui, por usuario y sin permisos de administrador; también actualiza y desinstala |
| Pruebas | `cargo pruebas` |

| Carpeta | Qué hay |
| --- | --- |
| `app/` | la aplicación; `src/ui/` es la ventana y `src/overlay.rs` la tarjeta |
| `instalador/` | el instalador, el actualizador y el desinstalador |
| `i18n/` | los textos en 29 idiomas |
| `herramientas/` | empaquetar y generar los avisos de licencia |
| `marca/` | logo, tokens, manual y la fuente del vídeo |
| `docs/` | la [web](https://eyver.my/alvuelo/) y las imágenes |

### Compilar

Necesita Rust, las Build Tools de Visual Studio 2022, CMake y el [SDK de Vulkan](https://vulkan.lunarg.com/), con `VULKAN_SDK` en el entorno y su carpeta `Lib` en `LIB`. Para que el instalador lleve las bibliotecas de Visual C++, `ALVUELO_VC_REDIST_DIRS` apunta a sus carpetas.

Para iterar, usa el mismo directorio de Cargo en un SSD y conserva la caché. Los tres comandos comparten el perfil incremental `rapido`. La primera compilación aún incluye C++ y Vulkan. Para compilar con LTO, usa `bash herramientas/empaquetar.sh release`.

```
cargo rapido
cargo pruebas
bash herramientas/empaquetar.sh     # deja dist/alvuelo-setup.exe
```

## Instalar

1. Descarga [`alvuelo-setup.exe`](https://github.com/eyvercv/alvuelo/releases/latest/download/alvuelo-setup.exe) y ábrelo. Si Windows avisa, pulsa «Más información» y «Ejecutar de todas formas».
2. Elige tus idiomas y un modelo. El recomendado ya viene marcado.
3. Pon el cursor donde quieras escribir y pulsa `Ctrl + Espacio`.

Se instala en `%LOCALAPPDATA%\Programs\Alvuelo`. Para quitarlo, usa **Configuración → Aplicaciones** de Windows: puedes borrar también tus ajustes y grabaciones. Los modelos se quedan en la carpeta de Hugging Face, que otras apps comparten.

## Licencia

Hecho por **eyvercv** ([@eyvercv](https://github.com/eyvercv)). Código con [licencia MIT](LICENSE). Incluye componentes de código abierto con sus propias licencias, reunidas en [`LICENCIAS-TERCEROS.txt`](LICENCIAS-TERCEROS.txt). Gabarito y Hanken Grotesk son fuentes abiertas (SIL OFL).
