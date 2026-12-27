# Estado del proyecto

Para retomar: lee este archivo, `docs/DISENO.md` y el último plan de `docs/plans/`.

## Fases

| Fase | Estado |
| --- | --- |
| 0. Análisis y diseño | Terminada |
| 1. Base | Terminada |
| 2. Un mapa | Terminada |
| 3. Consola | Terminada |
| 4. Configuración | Terminada |
| 5. Copias | Terminada |
| 6. Actualizaciones, tareas y avisos | Terminada |
| 7. Clústeres | Terminada |
| 8. Usuarios, permisos y auditoría | Terminada |
| 9. Acabado | Terminada |
| 10. Mods | Terminada |
| 11. Extra | Terminada |
| 12. Jugadores | Terminada |
| 13. Interfaz | Terminada |
| 14. Clonar, clústeres y copias externas | Terminada |
| 15. Verificación en dos pasos y restaurar un jugador | Terminada |
| 16. Editores de engramas, criaturas, objetos y niveles | Terminada |
| 17. Cajas de botín y zonas | Terminada |
| 18. Eventos de temporada y registro de tribus | Terminada |
| 19. Menú de configuración, cabecera y orden de las listas | Terminada |
| 20. Historial de la configuración | Terminada |
| 21. Plantillas | Terminada |
| 22. Página pública de estado | Terminada |
| 23. Averías a propósito y mucho volumen | Terminada |
| 24. Aviso de poco disco | Terminada |
| 25. Chat del juego en la web | Terminada |
| 26. Aviso de versión nueva de Arkel | Terminada |
| 27. Censo del mapa | Terminada |
| 28. Bienvenida y normas | Terminada |
| 29. Ajustes por grupos y fluidez | Terminada |
| 30. Copias que se hacen solas | Terminada |
| 31. Actualizar Arkel con un botón | Terminada |
| 32. Versión 0.2.1: aviso temprano de la carpeta de datos | Terminada |
| 33. Versión 0.2.2: la página Versión se entera sola | Terminada |
| 34. Versión 0.2.3: un solo panel por carpeta | Terminada |
| 35. Versión 0.2.4: órdenes del juego con listas y acciones por jugador | Terminada |
| 36. Versión 0.2.5: respuestas en el chat y votaciones de día y noche | Terminada |
| 37. Versión 0.2.6: resumen de cómo se ha jugado y aviso semanal | Terminada |
| 38. Versión 0.2.7: cuidados automáticos (reinicio inteligente y FPS) | Terminada |
| 39. Versión 0.2.8: anuncios en el chat por turnos | Terminada |
| 40. Versión 0.2.9: límite de procesador por servidor | Terminada |
| 41. Versión 0.2.10: números comprobados, stats al crear y perfil recomendado | Terminada |
| 42. Versión 0.2.11: verificar los archivos del juego cada semana o mes y al actualizar | Terminada |
| 43. Versión 0.2.12: límites de medio núcleo y núcleos de la máquina en el Panel | Terminada |

## Sin verificar

- Red `arkel` de Podman (pasta): el LXC de desarrollo no tiene `/dev/net/tun`. Se prueba con `ARKEL_NETWORK=host`.
- Arranque automático tras reiniciar la máquina.
- `install.sh` con la red privada `arkel` (por el mismo motivo) y en otra distribución que no sea Debian 13.
- `deploy/compose.yaml`: se instala y prueba con el Quadlet.
- **El servidor no sale en la lista de no oficiales** (27-12-2026, ASA 104.13, versión del cliente igual, sin filtros en el juego). Comprobado: el puerto UDP 7777 se reenvía bien (vuelve por la IP pública); el servidor dice que se anuncia y mantiene conexión con Epic; el nombre con Ñ no era. Sin `-NOSTEAM` se cuelga al arrancar con nuestro Wine; con el Proton completo (`proton run`, `default_pfx` y `steamclient.so` de SteamCMD) Steam arranca bien, pero tampoco salía. Después se añadió `[Internationalization] Culture=en` a `GameUserSettings.ini` y el usuario entró el 27-12 desde fuera de su red (se movió, escribió en el chat y creó una tribu). Falta saber si lo encontró en la lista o entró con la IP: si fue por la lista, el panel debe escribir `Culture=en` siempre.
- Actualizar ASA de una compilación a otra: aquí solo está la última. El recorrido entero se probó con el juego simulado, y la consulta a Steam, de verdad.
- Un aviso en un canal real de Discord (hace falta un webhook): se probó contra un Discord simulado.
- Un viaje real entre dos mapas de un clúster: necesita dos mapas a la vez (unos 22 GB de memoria; aquí hay 18) y un jugador.
- CurseForge de verdad: falta la clave. Probado contra uno simulado; el real solo respondió rechazando una clave falsa. Puede que no acepte claves de terceros para ASA; entonces los mods se añaden por número.
- Actualizar un mod real a una versión nueva y un mapa de mod real (probados con el juego simulado).
- El anuncio de un evento en el chat con jugadores reales (pasa la prueba automática).
- Que un jugador real vetado sea rechazado (con ASA real se comprobó que el veto queda guardado).
- Restaurar un jugador o tribu reales: probado con archivos de prueba. Que lo que lleva encima no vuelva y el nivel sí se deduce de cómo guarda el juego, no se ha visto con un personaje de verdad; el nombre sí se lee bien de un personaje y una tribu reales.
- El efecto de cada editor dentro del juego. Comprobado: ASA arranca con todas las listas puestas y la sustitución de criaturas funciona. Botín, recetas, pilas, engramas, niveles, topes y fuerza de las criaturas necesitan un jugador.
- Líneas reales del registro de tribus: se vio de verdad la de entrar en una tribu. Las demás (domas, muertes, destrucciones) salen del ejecutable de ASA y se prueban con el juego simulado. Cambiar el nombre de la tribu no deja línea, así que el registro sigue con el nombre viejo.
- La página pública detrás de un proxy real: se probó cortando en el navegador las rutas que la guía dice que no pasan.
- Copias en una nube real (Backblaze, R2, Nextcloud…): probadas contra servidores S3 y WebDAV locales de `rclone`.
- Las órdenes que piden el número de un jugador (dar objetos o experiencia, cambiar el nombre, matar…) en el juego real: el número se lee bien de un personaje real (coincide con el que da el registro), falta ver que ASA las acepte. La ruta de un objeto de un mod se deduce (`/<carpeta del mod>/…`) sin comprobar; las del juego coinciden con las conocidas.
- Las criaturas domadas del censo: los campos se conocen por `ark-save-parser` y se probaron escribiéndolos en una copia de un mundo real; aquí no hay ninguna domada de verdad.
- Las respuestas del chat y las votaciones con jugadores reales: probadas con el juego simulado y el chat de un jugador real ya se lee bien. Falta ver `SetTimeOfDay` en el juego real.
- La bienvenida con un jugador real: con ASA real se comprobó que los mensajes salen en el chat, y la entrada, con el juego simulado.
- La fluidez con jugadores: solo se ha visto el mapa real vacío, a 30.

## Dudas para el usuario

- Clave de CurseForge: se pone en *Ajustes → Buscador de mods*.

- Para probar aquí la red de Podman haría falta pasar `/dev/net/tun` al CT 800 (cambio en Proxmox y reinicio del contenedor).

## Decisiones de la fase 1

- El código de instalación sale en el log del panel y cambia en cada arranque hasta que hay administrador.
- Límite de intentos: 5 por IP y 50 por cuenta cada 15 minutos, para que nadie pueda bloquear a otro usuario a propósito.
- El editor de INI usará CodeMirror en vez de Monaco: pesa mucho menos dentro del binario.
- La interfaz se construye antes que el binario (`npm run build` en `web/`).

## Decisiones de la fase 2

- Las contraseñas del servidor se ven solo con permiso de configuración, en una ruta aparte y con registro en la auditoría: el administrador necesita la suya para `enablecheats`.
- El nombre del panel es el de la sesión: un solo nombre evita confusiones.
- Puertos automáticos de dos en dos desde 7777 (juego) y 27020 (RCON).
- Recuperación ante caídas adelantada desde la fase 6: 3 intentos en 10 minutos (10, 30 y 90 s) y se rinde.
- Podman no da la muestra anterior de CPU; el panel la calcula entre dos lecturas.
- El asistente y el formulario comparten catálogo (`src/catalog.json`, 182 ajustes en español e inglés).

Probado con ASA real desde el panel: crear, arrancar (100 s), reiniciar con guardado verificado (30 s hasta volver a lanzar), parar a mitad de carga (64 s, código 0), nombre con eñe y tildes.

## Decisiones de la fase 3

- `DoExit`, `Exit` y `Quit` se rechazan en la consola: el panel lo tomaría por una caída y volvería a arrancar el mapa.
- ASA solo entiende ASCII por RCON (comprobado: «ñ» llega como dos caracteres raros). El panel quita tildes y eñes al enviar.
- ASA no avisa de las órdenes que no existen: responde como si no hubiera respuesta.
- Las 14 órdenes que ofrece la consola están probadas con ASA real.

## Decisiones de la fase 4

- El editor de texto muestra las contraseñas como `********`; si no se tocan, se conservan.
- Guardar un INI exige la versión que se leyó: si alguien lo cambió antes, avisa en vez de pisarlo.
- Cambiar `SessionName` en el archivo cambia también el nombre en el panel.
- El archivo que usa el juego (con sus ~300 valores por defecto) se puede ver, pero no editar: el juego lo reescribe.

## Decisiones de la fase 5

- Una copia es un `.zip` con `SavedArks`, `SaveGames`, los INI (sin contraseñas) y `arkel.json`. Con el servidor en marcha, primero se pide un guardado verificado; el mundo se copia cuando nadie lo escribe y se comprueba con SQLite antes de darla por buena.
- La retención solo borra copias automáticas. Borrar un servidor borra también sus copias, y el diálogo lo dice.
- Restaurar e importar hacen siempre una copia antes. Si algo falla, los archivos vuelven a como estaban y el servidor vuelve a arrancar si lo estaba.
- Importar admite `.zip` o un `.ark` suelto. Los mundos de mapas que no son oficiales quedan para la fase de mods.
- Las tareas usan la zona horaria del navegador que las crea. Si el panel estaba apagado más de 10 minutos, se espera a la siguiente vez.
- Una copia programada se salta si el servidor está parado y nada cambió desde la última.

Probado con ASA real: copia en marcha (9 s, 52 MB que quedan en 7,7 MB) y restauración con copia previa y rearranque (30 s más la carga del mapa); el juego cargó el mundo restaurado. La importación se probó con ese mundo real en el servidor simulado, no con una partida de un jugador traída de Windows.

## Decisiones de la fase 6

- Todos los mapas comparten el juego, así que actualizar los cierra todos a la vez. Si uno no confirma el guardado, no se toca el juego y todos vuelven a arrancar.
- La actualización automática viene apagada. Una versión que ya se intentó no se repite en 6 horas.
- Durante una actualización o un reinicio, el servidor sigue marcado como encendido: si el panel muere a medias, lo arranca al volver.
- La cuenta atrás se puede cancelar y termina antes si no queda ningún jugador.
- Programar una acción exige también el permiso de hacerla a mano.
- Del webhook solo se guardan (cifrados) su identificador y su clave; la dirección la forma el panel, así que nunca puede llamar a otro sitio. Los nombres de jugadores van sin formato y sin menciones.
- El TLS de las peticiones salientes usa `rustls` con `aws-lc-rs` (ISC/Apache-2.0) y los certificados del sistema.

## Decisiones de la fase 7

- Un clúster es una carpeta `clusters/<id>` montada en todos sus mapas con `-clusterid=<id>`. Borrarlo exige los mapas parados y pierde lo que haya en tránsito.
- Las copias de un servidor no incluyen lo que está en tránsito en el clúster: restaurarlo duplicaría objetos y dinos.
- ASA usa un mutex de Windows (`ASAClusterMutex_<id>`) entre procesos de la misma máquina. Con un contenedor por mapa cada uno ve el suyo; es como funcionan también los demás proyectos con contenedores.

Probado con ASA real: un mapa dentro de un clúster arranca, acepta el identificador y se reinicia bien. Dos paneles de prueba con `ARKEL_NETWORK=host` no pueden tener mapas en marcha a la vez: chocan los puertos de RCON.

## Decisiones de la fase 8

- Un rol se da para todo el panel o para un servidor. Dado para un servidor, solo cuentan sus permisos sobre servidores.
- Nadie da permisos que no tiene ni toca a quien tiene más que él. El rol de administrador no se edita, solo vale para todo el panel y siempre queda un administrador que puede entrar.
- Los cambios de permisos valen al momento en la API; una página ya abierta se entera en 20 segundos como mucho.
- El propio usuario cambia su contraseña en «Mi cuenta», que pide la actual; no se puede desactivar ni borrar a sí mismo.
- El registro de actividad se conserva un año y guarda la dirección desde la que se entra.

## Decisiones de la fase 9

- `install.sh` construye las imágenes en la propia máquina: no hay ninguna publicada. Nunca usa `sudo`; dice qué falta.
- Las opciones del instalador se leen del Quadlet ya instalado, así que actualizar no las pierde.
- Desinstalar para los mapas con guardado y deja los datos.
- `arkel reset-password USUARIO` solo se puede usar desde la máquina.
- La base de datos se crea con permisos 0600.
- En un LXC, la memoria total se lee del `/proc/meminfo` de la máquina y la libre descuenta lo que usan los mapas.
- Con la red privada de Podman todos los clientes llegan con la misma dirección, así que el límite de intentos por IP es común. Un proxy inverso (`--behind-proxy`) lo evita.

Probado con ASA real y red `host`: instalar desde cero (4 min; imágenes de 1,04 GB y 106 MB), primer arranque en el navegador, descarga del juego (8 min), crear y arrancar un mapa, copia en marcha, actualizar el panel con el mapa encendido (sigue jugando), recuperar la contraseña y desinstalar (27 s con guardado).

## Decisiones de la fase 10

- Los mods los descarga y actualiza el propio juego al arrancar, en una carpeta por servidor. El panel no baja archivos de CurseForge: solo pregunta nombres y versiones.
- Todo funciona sin clave, por número. La clave se comprueba antes de guardarla y se guarda cifrada.
- Una versión nueva de un mod sigue los mismos ajustes que una de ARK: automática o no, hora y cuenta atrás.
- Si el juego dice que un mod no se pudo instalar, el error lo nombra en vez de mostrar «código 10».

Probado con ASA real: un mod existente se descarga y carga (mapa listo en 65 s) y uno inexistente cierra el mapa con su explicación.

## Decisiones de la fase 11

- Un evento es una capa que se añade al arrancar el mapa; ni la configuración del servidor ni sus copias cambian.
- Empezar y acabar reinicia el mapa. ASA tiene una configuración dinámica por URL que evitaría el reinicio, pero obligaría a publicar una dirección para el juego y no se puede comprobar desde fuera que la aplicó.
- Si el servidor está parado, el evento no lo arranca.
- Un evento activo no se borra: primero se desactiva, y así el reinicio lo quita.
- Crear eventos exige permiso para tareas, configuración y encendido.
- Las tareas solo se repiten cada pocos minutos si son mensajes u órdenes.

Probado con ASA real: renovar los dinos salvajes, y un evento que empieza (experiencia de 3 a 6, reinicio de 63 s) y termina solo (vuelve a 3).

## Decisiones de la fase 12

- Corregido: los vetados y la lista blanca no se guardaban, porque el juego los escribe en su carpeta de programa, que se monta en solo lectura. Ahora cada servidor tiene los suyos en `servers/<id>/lists/`, montados con escritura.
- Los archivos del juego son la verdad: lo que un administrador vete desde dentro del juego también sale en el panel.
- El historial se apunta con la lista de conectados, cada 30 segundos. No hay datos de antes de esta versión.
- Una copia del mundo no lleva las listas: restaurarla no quita vetos.

Probado con ASA real: vetar, lista blanca y administradores con el mapa parado y en marcha, y que siguen tras reiniciar. Falta ver a un jugador real rechazado.

## Decisiones de la fase 13

- Las ilustraciones de los mapas son formas dibujadas en `web/src/lib/map-art.ts`. No hay ninguna imagen del juego.
- Consumo: una fila por minuto con el mapa en marcha, 30 días, en la base de datos (unas 43 000 filas por servidor).
- Un ajuste cuenta como cambiado si su valor no es el del juego, aunque esté escrito en el archivo.
- Las ayudas salen de lo que se sabe de cada ajuste; no se ha probado el efecto de los 184 dentro del juego. Tres etiquetas que decían otra cosa están corregidas (balsas y plataformas, daño en cuevas, caída sin daño).

## Decisiones de la fase 14

- La carpeta de otro disco solo la elige quien administra la máquina (`ARKEL_BACKUP_DIR`, `install.sh --backups`); la interfaz la activa, nunca escribe rutas. No se crea si no existe: un disco sin montar pasaría desapercibido.
- Un sitio se prueba al guardarlo: escribe, lee y borra un archivo.
- El límite de cada sitio solo cuenta las copias automáticas, igual que aquí. Un archivo de más de 5 GB no cabe en S3 (no hay envío por partes).
- La copia del panel lleva la clave que descifra los secretos, así que solo sale cifrada con la contraseña de recuperación.
- Duplicar con el mundo deja la copia fuera del clúster: en él los personajes estarían repetidos.
- La firma de S3 es propia (unas pocas líneas con `hmac` y `sha2`) para no traer un SDK entero.

Probado: envío, credenciales malas y contenedor inexistente contra S3 y WebDAV de `rclone`; panel recuperado en una carpeta vacía desde la nube, con sus cuentas, y una copia traída de vuelta. Con ASA real: duplicar con el mundo, que carga entero, y el historial de consumo.

## Decisiones de la fase 15

- Los códigos son TOTP normales (SHA-1, 6 cifras, 30 s), lo que entienden todas las apps. Cada uno vale una vez y se admite un periodo de diferencia de reloj.
- Quien sabe la contraseña tiene 5 intentos de código cada 15 minutos, con su propio contador.
- `arkel reset-password` quita también la verificación: quien tiene acceso a la máquina ya lo tiene todo.
- Activarla cierra las demás sesiones. No es obligatoria para nadie.
- Restaurar un jugador cambia solo su `.arkprofile` y una tribu solo su `.arktribe`, con copia previa y reinicio. Con `-usestore` en los argumentos esos archivos no existen y la lista sale vacía.

## Decisiones de las fases 16 a 18

- Las listas salen de los índices `.utoc` del juego y de los mods en cada servidor; no hay un catálogo que mantener. Los nombres se deducen del nombre interno y se mejoran con `src/names/`.
- Los valores normales del juego no se enseñan: están comprimidos con Oodle, que no es libre.
- El servidor trata cada línea como texto y comprueba que esté bien formada; la interfaz la entiende y conserva los campos que no conoce.
- Quitados del catálogo dos ajustes que no existen en ASA (`ForceFlyerExplosives` y `AllowIntegratedSPlusStructures`).
- Un evento de temporada es un evento con mods. Al acabar, `-passivemods` conserva lo que trajo mientras el evento siga en la lista. Poner mods en un evento pide permiso de mods.
- Las fechas de temporada son las de 2026 y se repiten cada año; el usuario las ve y las cambia antes de guardar.
- El registro de tribus guarda 90 días y 50 000 entradas por servidor. Solo cuentan las líneas que empiezan por la hora, para que nadie las imite desde el chat. Las frases del juego se traducen al mostrarlas.

Probado con ASA real: arranque con reglas en todas las listas; Winter Wonderland se descarga y carga, y al renovar los dinos aparecen 29 Gacha Claus y 6 renos; al acabar se carga como pasivo y, tras renovar los dinos, ya no aparecen. Al sustituir dilofosaurios por dodos, el guardado pasa de 248 a 0 dilofosaurios y de 329 a 646 dodos.

## Decisiones de las fases 19 a 22

- «Lo más buscado» de cada editor es una lista fija en `web/src/lib/classes.ts`, escogida a mano.
- El historial se anota al escribir los archivos, venga el cambio de donde venga (formulario, editor de texto, igualar). Guarda 100 por servidor y nunca contraseñas, nombre ni puertos. Deshacer vuelve al estado anterior a ese cambio, no quita solo ese.
- Una plantilla guardada sustituye las partes que lleva; las ya hechas (`web/src/lib/templates.ts`) añaden a lo que hay. Las dos rellenan el formulario sin guardar. Son de todo el panel y se validan como los ajustes de un servidor.
- «Sin gigantes» sustituye cada uno por nada (`ToClassName=""`).
- La página pública es de solo lectura, con un enlace de 256 bits que se puede cambiar. Un enlace malo y la página apagada responden lo mismo. No enseña direcciones, identificadores ni errores. El próximo reinicio sale de las tareas y los eventos; una actualización automática no se sabe de antemano.

Probado con ASA real: los otros cinco eventos de temporada (Love Ascended, Eggcellent Adventure, Summer Bash, Fear Ascended y Turkey Trial) se descargan y cargan, y al renovar los dinos aparecen criaturas suyas; el mapa arranca con las cinco plantillas ya hechas a la vez. Sustituir por nada funciona: con los dodos, el guardado pasa de 117 a 0. En ese mundo no había gigantes con los que comprobar la plantilla tal cual.

## Decisiones de las fases 23 a 26

- **Cortes.** Restaurar apunta en `replaced-*/plan` qué va a mover antes de tocar nada; al arrancar, el panel lo deshace si quedó a medias. Una descarga que seguía sola al caer el panel se termina antes de abrir ningún mapa. Una tarea que falla no se repite hasta la siguiente hora.
- **Disco lleno.** El panel no cierra un mapa que no ha confirmado que guardó. Avisa con 10 GB (se puede cambiar) y otra vez cuando casi no queda nada.
- **Chat.** Se lee del log. Mientras no se haya visto en él ningún mensaje de un jugador, también se pregunta con `GetChat` cada 5 s si hay alguien conectado: no se sabe si todas las versiones lo escriben. Guarda 30 días o 20 000 mensajes.
- **Versión nueva.** El repo es privado, así que el panel no puede mirarlo: lo hace un temporizador del usuario con su propio acceso a git y le pasa `CHANGELOG.md` por la entrada de `arkel news`. Desde la fase 31 también la instala, si se pide.

Averías probadas con ASA real: el mapa cortado ocho veces en mitad de un guardado (de 2 ms a 3 s después de empezar) vuelve con el mundo entero, también cuando queda el diario a medias; el panel lo levanta solo y a la cuarta caída en diez minutos deja de insistir. Con el juego simulado: 117 cortes al restaurar, la actualización cortada en cada paso y el disco lleno en cada operación.

Repaso de seguridad: `npm audit` y `cargo audit` sin vulnerabilidades. `cargo audit` avisa de que `chrono` y `chrono-tz` ya no se mantienen (RUSTSEC-2026-0543 y 0555); los usa también `croner`, así que se cambiarán cuando él lo haga.

## Decisiones de la fase 27

- `src/census.rs` lee el guardado sin dependencias nuevas: es SQLite y cada objeto lleva sus propiedades con tipo y tamaño. Una criatura es un objeto con `DinoID1` y `_Character` en la clase; el nivel está en su componente de estado. Comprobado con un mundo real: 14 951 criaturas de 114 especies, ninguna sin leer, en 0,6 s.
- Cuenta sobre una copia, la misma que hacen las copias de seguridad, para no leer mientras el juego escribe. Solo guarda en memoria el último censo.
- No se sabe qué especies *debería* tener cada mapa (está dentro de archivos comprimidos del juego), así que se compara con lo que hubo: una cuenta diaria por mapa, 30 días.
- Si una versión del juego cambia el formato, el panel lo dice y nada más deja de funcionar.

## Decisiones de la fase 28

- El mensaje va por `ServerChat`, que ven todos. ASA admite `ServerChatTo` y `ServerChatToPlayer` (salen en el log como `SERVER: …`), pero contesta y anota lo mismo aunque ese jugador no exista: sin uno real no se sabe si solo lo ve él.
- «Nuevo» es quien el panel ve por primera vez después de activar la bienvenida. Se espera a que salga en la lista de jugadores; si se ha ido, no se dice nada.
- Los datos (`{jugador}`, `{mapa}`…) se rellenan de una sola pasada, para que un nombre con llaves no cambie el mensaje. Con ASA real se comprobó que `|` no separa órdenes por RCON.

## Decisiones de la fase 29

- *Ajustes* se divide como *Configuración*, con el mismo menú (`side-menu.svelte`), y la parte abierta va en la dirección (`/settings?view=…`). *Disco* y *Versión* dejan de ser páginas sueltas. Lo que está sin guardar en una parte espera mientras se miran las otras.
- **Fluidez.** ASA anota cada minuto en el log las veces por segundo que mueve el mundo (`ServerPerf: fps=…`); el tope visto es 30. Se avisa por debajo de 25 y de 15, elegidos a ojo. En la gráfica sale el peor minuto de cada tramo, porque la media esconde los tirones. Con el mapa real y sin jugadores marca 30.
- En el móvil las tarjetas de datos van de dos en dos y los botones de cada fila a la derecha.

## Decisiones de la fase 30

- Cada mapa recuerda con qué arrancó (`servers.loaded`: versión de ARK y mods con su último archivo). `src/changes.rs` lo compara al arrancar y, si va a cambiar algo, copia antes. Vale para cualquier arranque: a mano, por tarea, por evento o tras actualizar.
- Al reiniciar se copia con el mapa abierto y, si falla, no se cierra. Al arrancar a mano, sin copia no arranca. Tras una caída o una actualización sí arranca, porque dejar cerrado un mapa que estaba abierto es peor.
- «Antes de actualizar ARK» y «antes de cambiar mods» comparten interruptor.
- Las copias programadas y las de antes de un cambio se cuentan por separado al borrar las viejas.
- La elección de la pestaña *Copias* es una tarea normal; «No hacerlas» la deja en pausa.

## Decisiones de la fase 31

- El panel no puede actualizarse desde su contenedor ni debe poder ejecutar nada en la máquina. Deja una palabra (`install` o `check`) en `DATOS/update/request`; `arkel-update.path`, del usuario, arranca `scripts/update.sh`, que hace lo mismo que `git pull && ./install.sh`. El progreso vuelve por `update/state` (una línea por paso) y `update/log`. `src/panel_update.rs` lo lee.
- `update.sh` toca `state` cada 30 s. Sin noticias en 3 min, la actualización se da por interrumpida; una petición que nadie recoge en 1 min, por no contestada.
- `install.sh` construye las dos imágenes con la etiqueta `next` y solo las cambia cuando están las dos. Con el panel cerrado guarda la base de datos y las unidades en `update/previous`; si algo falla desde ahí hasta que el panel nuevo contesta tres veces seguidas, vuelve atrás él solo. Vale igual para quien lo ejecuta a mano.
- `arkel health` es la única orden que el instalador da a un panel que puede ser más viejo: una que no conozca arrancaría un segundo servidor.
- Nada se actualiza sin pedirlo. Quien instaló una versión sin este botón tiene que ejecutar el instalador una vez más.

Probado con una instalación de verdad en CT 800 (`install.sh`, un repositorio de prueba con versiones inventadas y el botón pulsado en el navegador), con un mapa simulado abierto en ella y el mapa real de otra al lado:

- Dos actualizaciones completas, de unos 3 min. El panel dejó de contestar menos de un segundo. El mapa no se cerró, y el real siguió a 30 FPS mientras se compilaba. Hicieron falta unos 2 GB de memoria.
- Una versión que no compila: sigue la que había. Una que cambia la base de datos y se cae al arrancar: vuelve la de antes en medio minuto, con su base de datos sana.
- Sin acceso al repositorio, con cambios propios en la carpeta y con la actualización cortada a medias: lo dice, no toca nada y se puede repetir.
- La vuelta atrás, también cuando cambia a la vez la imagen de los mapas y cuando el puerto nuevo está ocupado: quedan las imágenes y la configuración de antes.
- El botón contra el repositorio de GitHub: el usuario pasó de la 0.2.0 a la 0.2.2 desde el navegador el 27 de diciembre, en 3 min 20 s, con el mapa real abierto.

## Decisiones de la fase 32

- Desde el 27 de diciembre de 2026 el usuario prueba con una instalación normal en CT 800: clon de GitHub con una clave de solo lectura del usuario `arkel`, en el puerto 8080, sobre la carpeta de datos del mapa real.
- Al instalarla, `install.sh` paró al final: la raíz de esa carpeta era de otro usuario por unas pruebas a mano. Ahora lo comprueba antes de construir nada, con la carpeta y lo que el panel escribe en ella. La orden que propone no lleva `-R`: los archivos del juego son del usuario de su contenedor.
- Es la 0.2.1, la primera versión que se instala con el botón contra GitHub.

## Decisiones de la fase 33

- Con la página Versión abierta de antes, el usuario no vio la 0.2.1: solo pedía las novedades al abrirse. La barra lateral sí se enteraba, por los datos en directo (el panel mira `news.md` cada minuto). Ahora la página vuelve a pedirlas cuando cambia la versión que anuncian esos datos. Probado con el navegador: sin recargar, la vio en 26 s.

## Decisiones de la fase 34

- El 27 de diciembre dos paneles de prueba olvidados seguían en marcha; uno usaba la carpeta de la instalación del usuario. Hacían sus tareas programadas: a las 3:37 y 6:37 el reinicio lo hizo el de prueba, y el de verdad lo tomó por una caída.
- Ahora el panel toma `arkel.lock` con `flock` antes de tocar la carpeta. El sistema lo suelta cuando el proceso acaba, aunque lo maten, así que nunca hay que borrarlo a mano. El archivo dice qué proceso y en qué dirección, para el mensaje del segundo. Vale entre contenedores sobre la misma carpeta.
- Las órdenes sueltas (`health`, `news`, `reset-password`) no lo toman: se usan con el panel en marcha.

## Decisiones de la fase 35

- Muchas órdenes de ASA piden el número que el juego muestra como identificador del jugador, no su identificador de Epic, y `ListPlayers` no lo da. Se lee de su `.arkprofile` (`PlayerDataID`, junto con `TribeID` y el nombre del personaje) y el de las tribus de su `.arktribe`. El juego escribe esos archivos al guardar, así que alguien que acaba de entrar puede no tenerlo: el diálogo lo avisa y ofrece guardar el mundo y volver a mirar.
- Las propiedades de ASA llevan cuatro bytes más antes del tamaño que las de ASE; el lector acepta los dos y solo da un número si el tamaño que dice el archivo es el esperado. Lo leído se guarda mientras el archivo no cambia.
- `GET /servers/{id}/roster` junta los personajes guardados y los jugadores que el panel ha visto sin guardar aún; pide `console.command`, como las órdenes.
- La lista de objetos del juego trae la ruta que piden las órdenes (`/Game/…/X.X`), sacada del mismo índice de los paquetes.
- Las órdenes se escriben con valores comprobados (identificadores, números en su rango, horas), en una sola línea; los nombres con espacios van entre comillas. Las que no se deshacen piden confirmación.
- No están `TeleportPlayerIDToPlayerID` ni las que necesitan a un administrador dentro del juego (las de "a mí" o "a lo que miro"): por RCON no funcionan.

## Decisiones de la fase 36

- Las respuestas salen de lo que el panel ya lee del chat: solo los mensajes de jugadores de los últimos dos minutos que empiezan por `!`. Lo que dice el servidor nunca se contesta, así que no hay bucles.
- Se contestan en público con `ServerChat`, que está comprobado; `ServerChatTo` (en privado) no se ha visto funcionar en ASA real.
- La misma respuesta no se repite en 30 segundos, ni los avisos de votación, para que nadie llene el chat. Comparten turno con la bienvenida, así que no se mezclan.
- Las palabras se comparan sin mayúsculas ni tildes (`!Día` es `!dia`) y valen en los dos idiomas para lo que el panel contesta solo; sus mensajes salen en el idioma del servidor.
- Votación: 2 minutos, la parte de los conectados que se elija (la mitad por defecto, al menos un voto) y 10 minutos hasta la siguiente. Día es `SetTimeOfDay 08:00` y noche, `22:00`. Con un solo jugador gana enseguida.
- `!hora` usa la zona horaria del navegador de quien guardó los ajustes, como las tareas.
- Los ajustes de lo que cada servidor hace solo se guardan en una tabla `features` (JSON por nombre) que servirá también para lo que venga; se copian con las tareas al copiar un servidor.

## Decisiones de la fase 37

- Hasta ahora solo se guardaba el tiempo total de cada jugador. Desde esta versión, la tabla `play` guarda los segundos de cada jugador por día (UTC), con el mismo criterio de antes: el tiempo entre dos vistas de la misma visita. Se guarda un año largo (400 días).
- El resumen cuenta días enteros de UTC, hoy incluido. Jugadores son los que han entrado en ese tiempo (aunque fuera un momento) y nuevos, los que entraron por primera vez. El máximo a la vez sale del uso por minutos, que se guarda 30 días.
- El aviso semanal sale los lunes desde las 10:00 de donde está quien guardó los avisos (la zona del navegador se guarda al guardar) y solo una vez por semana. Si el panel estaba apagado todo el lunes, esa semana no hay aviso. Es un aviso más de los que se eligen; en instalaciones nuevas viene puesto.

## Decisiones de la fase 38

- Los ajustes van en la tabla `features` con el nombre `care`. Todo viene apagado. Un bucle mira cada minuto los mapas abiertos y listos, sin otra operación en curso.
- Vacío y muchas horas: reinicia si lleva al menos las horas elegidas abierto (desde que estuvo listo) y nadie dentro desde hace 10 minutos, según una lista de jugadores de menos de 2 minutos.
- Memoria: cuenta si pasa de la cifra 3 minutos seguidos. Si el mapa tiene límite, solo se puede elegir menos (al llegar al límite se cierra solo).
- FPS: cuenta si el último dato de `ServerPerf` está por debajo durante los minutos elegidos. Puede solo avisar por Discord o reiniciar.
- Nunca más de un reinicio automático por hora, aunque se cancele o falle. Por memoria o FPS, el mapa debe llevar una hora abierto; si vuelve a pasar antes de 6 horas de otro reinicio por lo mismo, solo avisa por Discord. Esa memoria se pierde si se reinicia el panel.
- El reinicio es el de siempre (operación `restart`, con la cuenta atrás «por mantenimiento»), así que no cuenta como caída. Queda en el registro de actividad como «panel» con el motivo, y hay un aviso nuevo de Discord, «care», que en instalaciones nuevas viene puesto.

## Decisiones de la fase 39

- Los anuncios van en la tabla `features` con el nombre `announcements`: hasta 20 mensajes de una línea (200 letras), cada 5 a 240 minutos (en la web, de 10 minutos a 2 horas).
- Solo salen con el mapa listo y alguien conectado. El primero sale una espera entera después de que entre alguien (así no coincide con la bienvenida); si se queda vacío, se empieza de nuevo. Van por orden y vuelven a empezar.
- Usan los huecos de la bienvenida menos el jugador, que no tiene sentido para todos (se rechaza). Uno que usa el próximo reinicio sin ninguno programado se salta y sale el siguiente.
- Se envían con `ServerChat` y, si se pide, también con `Broadcast` (en grande). No se mezclan con una bienvenida que esté saliendo.
- El botón de probar dice ese mensaje ahora en el juego, sin guardar.
- Hueco nuevo `{ritmos}`/`{rates}` en bienvenida, respuestas y anuncios: lee los archivos del servidor con los eventos activos y dice XP, recolección (`HarvestAmountMultiplier`), doma y cría (`BabyMatureSpeedMultiplier`).
- Arreglo: al llegar una vista nueva de un servidor, el panel web cambiaba el objeto entero y los formularios que cargaban sus ajustes al abrirse (bienvenida, respuestas, cuidados, anuncios) se recargaban y perdían lo escrito. Ahora se actualiza campo a campo (`put` en `live.svelte.ts`) y esos formularios dependen solo del id.

## Decisiones de la fase 40

- La verificación de archivos que iba a ser la fase 40 pasa detrás de lo que pidió el usuario el 27-12 (procesador; validación, stats al crear y perfil recomendado).
- `cpu_limit` en centésimas de núcleo, como se muestra el uso (150 = núcleo y medio); 0 es sin límite; de 50 a 6400. Va a Podman como `NanoCpus`. Comprobado en el CT 800: el usuario `arkel` tiene delegados `cpu memory pids` y el contenedor ve `cpu.max 150000 100000`.
- Sin límite la huella del contenedor no cambia, así que actualizar no pide reiniciar ningún mapa.
- El panel cuenta los núcleos con `available_parallelism` (respeta el LXC). El servidor real del usuario llegó al 132 % (un núcleo y un tercio) y de media al 27 %.

## Decisiones de la fase 41

- Cada número del catálogo lleva sus límites (`min`, `above` para «mayor que», `max`, `integer`). Los que dejan el juego parado o sin sentido a 0 (XP, doma, recolección, velocidades de cría, escalas del día…) van con `above: 0`; el resto, `min: 0`. Multiplicadores y escalas, hasta 10000. Casos de la wiki (ark.wiki.gg, Server configuration): calidad del botín de cajas y de pesca entre 1 y 5; `MaxTributeDinos` al menos 20 y `MaxTributeItems` al menos 50 (por debajo el juego vuelve al valor normal); `TributeCharacterExpirationSeconds` hasta un año; `OverrideOfficialDifficulty` hasta 100; `DifficultyOffset` entre 0 y 1; cuentas y segundos, enteros.
- Puntos por nivel: más de 0 (el juego toma el 0 como 1, por eso se pide 0.01 para casi anularlo). Topes de objetos: enteros de 0 a 65535.
- El servidor lo comprueba al guardar (`out_of_range`) y la web antes: mensaje en rojo bajo el campo, barra de guardar bloqueada y el asistente no avanza. En Configuración solo se miran los valores que cambian, para que un valor viejo no impida guardar otro. Se comprobó, solo leyendo, que el mapa real no tiene ninguno fuera de los límites.
- Los eventos ajustan su resultado al máximo del ajuste (`Limits::fit`) en vez de fallar, para no impedir un arranque.
- Multiplicadores y escalas se eligen de una lista (0,05 a 50, solo los que admite el ajuste) que acepta cualquier otro número escrito; el nivel de dificultad, de 1 a 10 con el nivel de los salvajes (×30).
- La tabla de puntos por nivel (jugador, domados, bonus al domar, afinidad y salvajes, más los topes de objetos) está también en el paso de ajustes avanzados del asistente.
- Perfil «Recomendado» a partir de lo que cuentan guías y jugadores (sportskeeda, nitrado, low.ms, apexminecrafthosting, foros de Steam y la wiki): no hay un consenso claro; los PvE suelen ir entre x2 y x5 con la cría bastante más rápida (x10 a x50) y pilas más grandes, y lo más pedido en estadísticas es más peso por nivel. Queda en XP y recolección x3, doma x5, apareamiento x3, espera entre apareamientos ×0,1, puesta ×0,5, incubación y crecimiento x10, mimos cada ×0,1 (tantos mimos como en oficial), cultivos x3, pilas x3, peso por nivel x2 en jugador y domados, y cuatro comodidades (recoger construcciones siempre, mimos de cualquiera, voladores que agarran en PvE, tónico de olvido sin límite). La vida y el daño de los domados no se tocan: sus valores normales (0,2 y 0,17) ya son bajos a propósito.
- Elegir un punto de partida con ritmos (oficial, recomendado, xN) quita antes los números de los otros; «Solo o con amigos» se suma a lo que haya.

## Decisiones de la fase 42

- `update::Settings` gana `verify` (`never`, `weekly`, `monthly`; por defecto nunca) y `verify_after` (por defecto sí, también en instalaciones que ya existían).
- La verificación usa el mismo recorrido que una actualización (cerrar los mapas en marcha avisando, copia si está activada, instalar y volver a abrir), con la operación `verify`, el aviso «por mantenimiento» y copias con el motivo `before_verify`. SteamCMD siempre instala la última versión, así que la verificación periódica no se hace si hay una versión nueva sin instalar: eso lo deciden las actualizaciones.
- Va a la hora de las actualizaciones automáticas (ventana de 3 horas). Toca si han pasado 7 o 30 días menos 4 horas desde la última, para que el día no se retrase cada vez; tras un intento fallido espera 6 horas.
- `game.verified_at` se apunta al terminar bien una instalación con `validate` o una descarga desde cero.
- Solo se avisa por Discord si se tuvo que volver a descargar algo con la misma versión (una línea de SteamCMD «downloading» con total mayor que 0) o si falla; que todo esté bien no merece un aviso cada semana.
- El botón «Verificar los archivos» del panel usa lo mismo y ya no pide parar los servidores; con mapas en marcha pregunta cuántos minutos avisar.

## Decisiones de la fase 43

- Límites de procesador de 0,5 en 0,5 núcleos hasta 8, después de 1 en 1 hasta 16 y luego de 4 en 4, para que la lista no sea eterna en máquinas grandes.
- Con cgroups v2 (Podman sin root) el kernel solo da el tiempo de procesador total de cada contenedor, no por núcleo: el reparto por núcleos solo existe para la máquina entera. Por eso cada mapa muestra un único porcentaje, ahora sobre lo que puede usar (100 % = su límite o todos los núcleos) con «1,3 de 4 núcleos» debajo; Podman sigue dando la cifra sobre un núcleo y la web la convierte.
- `src/cores.rs` lee `/proc/stat` cada 5 segundos y guarda 5 minutos en memoria (`Live::cores`), que llegan en el estado inicial del websocket y luego como eventos `cores`. Dentro de un contenedor `/proc/stat` lista todos los núcleos del anfitrión (en el CT 800, 12), así que solo cuentan los de `Cpus_allowed_list` de `/proc/self/status` (3, 5, 7 y 9); si ninguno coincide, como cuando `lxcfs` los numera desde 0, se usan todos. Comprobado dentro de un contenedor de Podman en el CT 800. La cifra es lo ocupado que está cada núcleo, también por otras máquinas de Proxmox que lo compartan.
- La web enseña como mucho 16 gráficas pequeñas (misma escala de 0 a 100 en todas); con más núcleos los junta en grupos de vecinos con su media. Hasta 4 van de 2 en 2 en la columna del Panel; más, de 4 en 4.

## Más adelante

Aplazado por el usuario: plugins (AsaApi) y bot de Discord. Descartada: calculadora de cría.

## Entorno de desarrollo (CT 800)

- `target/` es un enlace a `/disk2/arkel-target`. Referencias en `/disk2/arkel-refs`.
- Usuario sin privilegios `arkel` (home `/disk2/arkel-home`); `asark <orden>` ejecuta como él con su sesión de systemd.
- Pruebas de navegador en `/disk2/arkel-tools` (`shot.mjs`), con Chromium propio.
- `arkimg` construye `localhost/arkel-server:dev` y `:fake` (juego simulado, `image/fake`).
- `arkbuild DATOS ETIQUETA PUERTO` compila y arranca el panel como `arkel`; por ejemplo `arkbuild /disk2/arkel-home/data/fake fake 8101`. ASA real instalado en `/disk2/arkel-home/data/real`.
- `arksrc` copia el código para probar `install.sh`: `asark src/install.sh --host-network --port 8103 --data /disk2/arkel-home/inst`.
