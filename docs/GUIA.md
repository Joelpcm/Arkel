# Guía de uso

## Primeros pasos

1. Abre la dirección que mostró el instalador, escribe el código y crea tu usuario. El código cambia cada vez que arranca el panel; el último está en `journalctl --user -u arkel`.
2. La página de inicio revisa la máquina y ofrece instalar el juego (unos 12 GB).
3. Pulsa **Crear un servidor** y responde al asistente. Casi todo tiene ya un valor normal.
4. Cuando el servidor diga **En marcha**, búscalo en ARK en *Unirse a partida*, con *Servidores no oficiales* marcado. Un mapa tarda un par de minutos en cargar.

Para usar órdenes de administrador dentro del juego: `enablecheats CONTRASEÑA`. La contraseña está en *Configuración → Servidor*.

## Ajustes

- **Vacío** significa el valor normal del juego. **2** suele ser el doble.
- Los cambios se guardan al momento y se aplican en el siguiente arranque; el panel avisa de que falta reiniciar.
- ARK reescribe sus archivos al cerrarse. Por eso mandan los del panel: no edites los de la carpeta del servidor.

### Otros ajustes

Si una guía habla de una opción que no encuentras, prueba primero el buscador de *Ajustes del juego*: también busca por el nombre en inglés. Si no está, pégala en *Configuración → Otros ajustes* tal como la da la guía, con su `[Título]` si lo trae. ARK ignora sin avisar las que no conoce, así que comprueba en el juego que hace algo. Van en las copias a otros servidores, pero no en las plantillas.

### Engramas, criaturas, botín y demás

En *Configuración* hay un editor para cada cosa. Las listas salen del juego instalado y de los mods del servidor, así que hace falta haber descargado el juego. **Vacío** significa «como en el juego»: el panel no puede enseñar los valores de ARK porque van comprimidos en sus archivos.

- **Niveles**: cuántos hay, cuánta experiencia pide cada uno y los puntos de engrama. Puedes rellenar la tabla de golpe y retocarla. Los últimos 100 niveles se reservan para la ascensión, las notas y las runas. Survival Ascended tiene además un nivel máximo propio (los jugadores hablan de 195, y cambia con los mapas que salen) que la tabla no puede subir.
- **Engramas**: permitirlos o no, nivel, puntos y si se aprenden gratis.
- **Criaturas**: si aparecen, cuál las sustituye, cuántas hay, si se doman y su fuerza. **Zonas**: qué sale en cada sitio.
- **Objetos**: cuánto se recoge, cuántos caben en un montón y su receta.
- **Cajas de botín**: qué lotes llevan. Puedes añadir a los del juego o sustituirlos, y copiar un contenido a otras cajas.
- **Puntos por nivel** tiene también los valores con los que se empieza y los topes de los objetos.

Los cambios de criaturas solo afectan a las que aparezcan después: usa *Renovar los dinos salvajes* para verlos ya. Si traías un `Game.ini` de otro panel, sus líneas salen en estos editores.

### Historial y plantillas

- En *Configuración → Historial* está cada cambio, con quién lo hizo y qué valía antes. **Volver a antes de esto** deshace ese cambio y todos los que vinieron después; eso también queda en el historial, así que se puede deshacer. Se guardan los últimos 100 de cada servidor. Las contraseñas no entran.
- El botón **Plantillas** guarda partes de la configuración (el botín, los niveles, las criaturas…) para usarlas en cualquier servidor. Usar una guardada **sustituye** esa parte entera; usar una ya hecha **añade** a lo que tengas. En los dos casos ves los cambios y decides si los guardas.
- Las plantillas son de todo el panel: las ve cualquiera que pueda cambiar la configuración de algún servidor. Las borra quien las hizo o quien administra el panel.

## Si va a tirones

En *Resumen* está la **fluidez**: cuántas veces por segundo mueve el servidor el mundo. Lo normal son 30. Por debajo de 25 va justo y por debajo de 15 se notan los tirones, aunque la conexión de los jugadores sea buena. La gráfica enseña el peor minuto de cada tramo, así que se ve a qué hora empezó y con cuántos jugadores.

- Si lleva días en marcha, reinicia el mapa. Mejor aún, programa un reinicio diario en *Eventos y tareas*.
- Baja el número de dinos o de domados por tribu en *Configuración*.
- Si el procesador está alto en todos los mapas a la vez, a la máquina le falta potencia: cierra alguno.

## Copias

- Llevan mundo, personajes, tribus y configuración. Se pueden hacer con el servidor en marcha.
- En la pestaña *Copias* eliges **cada cuánto** las hace el panel y cuántas se conservan. Un servidor nuevo empieza con una cada 6 horas. Si quieres varias a horas distintas, ponlas en *Eventos y tareas*. Con el mapa parado y sin nada nuevo, no hace otra igual.
- El panel hace además una copia **antes de un cambio que no tiene vuelta atrás**: al actualizar ARK, y al arrancar un mapa con un mod nuevo, sin uno que tenía, con el de un evento o con una versión más nueva de cualquiera. La nota de la copia dice qué cambió. Se quita en *Ajustes → Actualizaciones*.
- Al reiniciar, esa copia se hace antes de cerrar: si no se puede (por falta de sitio, por ejemplo), el mapa sigue abierto como estaba.
- Al pasar del límite se borran las más viejas. Las de antes de un cambio se cuentan aparte, para que las de cada hora no las echen. Las que haces tú no se borran nunca.
- **Restaurar** cierra el mapa, hace antes una copia de lo que hay y lo vuelve a arrancar. También puedes devolver **un solo jugador** (nivel, engramas y aspecto) **o una sola tribu** (miembros, rangos y registro); lo que llevan encima, sus dinos y sus construcciones son parte del mundo y no cambian.
- **Importar** acepta un `.zip` con la partida o el `.ark` suelto. En un jugador, está en `ShooterGame/Saved/SavedArksLocal` de la carpeta del juego.
- Están en la misma máquina que el juego. Para tenerlas también fuera, sigue el apartado siguiente.

### Copias en otro sitio

En *Ajustes → Copias en otro sitio* puedes añadir uno o varios:

- **Otro disco o un NAS** ya montado en la máquina: instala con `./install.sh --backups /ruta/de/la/carpeta`.
- **Nextcloud** y otros con WebDAV: dirección, usuario y contraseña (mejor una «contraseña de aplicación»).
- **Nube compatible con S3**: Backblaze B2, Cloudflare R2, Amazon S3, MinIO… Hay que crear antes el contenedor (*bucket*) y una clave que solo sirva para él. Cada copia puede pesar hasta 5 GB.

Cada copia nueva se envía sola en un minuto. Borrar un servidor no borra lo que haya en otros sitios. Si una copia ya no está en la máquina, **Traer de vuelta** la recupera.

### Copia del panel

Cada día se guardan las cuentas, los ajustes y las listas. Para que salga de la máquina hay que poner una **contraseña de recuperación** en *Ajustes → Copia del panel*: va cifrada con ella. **Apúntala fuera de la máquina**: sin ella la copia no sirve.

Para recuperarlo todo en una máquina nueva: instala Arkel, baja el archivo `.arkel` más reciente de `arkel/panel/` y

```bash
systemctl --user stop arkel
~/.local/bin/arkel restore-panel ./ARCHIVO.arkel
systemctl --user start arkel
```

Después instala el juego y, en cada servidor, trae de vuelta y restaura su última copia.

## Actualizaciones

Todos los mapas comparten la instalación, así que actualizar los cierra todos a la vez y los vuelve a abrir. Los jugadores con el juego actualizado no pueden entrar hasta que el servidor también lo esté. En *Ajustes → Actualizaciones* puedes dejarlo automático y elegir a qué hora.

## Tareas y eventos

- Una **tarea** hace algo a su hora: copia, reinicio, mensaje en el chat (también cada pocos minutos), renovar los dinos salvajes o cualquier orden.
- Un **evento** pone multiplicadores y los quita solo: cada semana (de viernes a lunes, por ejemplo) o una vez entre dos fechas. Multiplica lo que ya tiene el servidor y no cambia tu configuración.
- El mapa se reinicia al empezar y al acabar un evento, porque ARK solo lee los multiplicadores y los mods al arrancar. La cuenta atrás empieza antes, para que el reinicio caiga a la hora. Si cancelas ese reinicio, el cambio queda para el siguiente arranque.
- Los **eventos de temporada** (Navidad, San Valentín, Pascua, verano, Halloween y Acción de Gracias) son mods oficiales del juego. Elígelo en la lista y el panel pone su mod en esas fechas. Las fechas que propone son las de los servidores oficiales en 2026; cambian unos días cada año.
- Con *Conservar lo conseguido*, al acabar siguen existiendo los objetos y criaturas del evento. Mientras quieras conservarlos, no borres el evento de la lista.
- La Navidad añade sus criaturas a las salvajes: si quieres verlas enseguida, renueva los dinos salvajes.
- Con varios eventos a la vez cuenta el mayor multiplicador de cada cosa.
- **Renovar los dinos salvajes** (menú ⋮ del servidor) los borra para que aparezcan otros, también los que alguien esté domando. Los domados no se tocan.

## Clústeres

Un clúster une mapas para llevar personajes, objetos y dinos de uno a otro desde un obelisco. Para viajar tienen que estar encendidos los dos, y cada uno usa su memoria. Lo que un jugador ha subido y no ha recogido no entra en las copias.

**Igualar ajustes** pone en todos los mapas los de uno. Para añadir un mapa a un clúster, lo más rápido es **Duplicar servidor** (menú ⋮) y elegir otro mapa.

## Jugadores

La pestaña *Jugadores* recuerda quién ha entrado, cuánto ha jugado y cuándo. Desde el menú de cada uno:

- **Vetar**: sale y no puede volver. Con *En todos mis servidores* vale para todos a la vez.
- **Lista blanca**: puede entrar aunque el servidor esté lleno. Con *Solo pueden entrar los de la lista*, los demás no pueden.
- **Administrador**: usa las órdenes de administrador en el juego sin escribir la contraseña. Se aplica al reiniciar.

A quien no ha entrado nunca se le añade con su identificador de Epic (EOS), de 32 letras y números.

## Chat

En la pestaña *Chat* de cada servidor se lee el chat global del juego y se contesta sin entrar en él. Si alguien escribe mientras miras otra pestaña, sale un número al lado. Se guardan 30 días y se puede buscar.

- Lo que envías sale en el juego como *SERVER*. En el panel se ve quién lo escribió.
- ARK no admite tildes ni eñes por aquí: «mañana» llega como «manana».
- El chat de tribu y el de cercanía no pasan por el servidor de forma que se puedan leer.
- Para tenerlo también en Discord, activa *Un jugador escribe en el chat* en *Ajustes → Avisos en Discord*.

### Bienvenida y normas

Debajo del chat puedes escribir lo que dice el panel cuando entra un jugador: una cosa la primera vez que viene (buen sitio para las normas) y otra las demás. Hay ejemplos para empezar y botones para añadir el nombre del jugador, el mapa, cuántos hay conectados o cuánto falta para el próximo reinicio. A la derecha se ve cómo saldrá, y **Probar en el chat** lo envía de verdad sin guardar nada.

Lo ve todo el mundo, no solo quien entra: por eso, si no lo cambias, a cada jugador se le saluda una vez al día como mucho. Quien ya había jugado antes de que lo activaras no cuenta como nuevo.

## Tribus

La pestaña *Tribus* guarda 90 días de lo que el juego apunta de cada tribu: domas, muertes, destrozos, miembros y alianzas. Se puede filtrar por tribu, por lo que ha pasado o por un nombre. Empieza a contar desde que se instala esta versión. La ve quien tiene permiso para ver la consola.

## Criaturas

La pestaña **Criaturas** cuenta lo que hay en el mundo guardado: cuántas salvajes y domadas de cada especie y el nivel más alto. Se actualiza sola cada vez que el mapa guarda; **Guardar y contar** lo hace en el momento. No cuenta las que van dentro de una criocápsula ni los cadáveres.

Pulsa una especie para ver cada una con su nivel, su sexo y sus coordenadas, las mismas que enseña el GPS del juego, y sobre una cuadrícula. De las domadas sale también su nombre, su tribu y su dueño. Dónde están las domadas solo lo ve quien puede dar órdenes al juego, porque delata las bases. En los mapas de mods no salen coordenadas.

El panel hace una cuenta al día aunque no mires. Con eso enseña el cambio de cada especie y avisa si **ya no queda ninguna** de las que había en los últimos 30 días. Suele pasar cuando otras especies llenan el mapa; se arregla con *Renovar dinos salvajes*, que también puedes programar en *Eventos y tareas*.

## Mods

En la pestaña *Mods* de cada servidor. El juego los descarga y los actualiza solo cada vez que arranca el mapa, y los jugadores los reciben al entrar.

- Añádelos por su número, que está en la página del mod como *Project ID*. Con una clave de CurseForge en *Ajustes → Buscador de mods* también puedes buscarlos por nombre y el panel avisa de las versiones nuevas. La clave es gratuita, pero CurseForge decide si la acepta para ARK.
- Se cargan de arriba abajo: si dos cambian lo mismo, manda el primero.
- Quitar un mod borra del mundo lo que añadía. El panel hace una copia antes de arrancar con otros mods o con una versión nueva de ellos ([Copias](#copias)). Sin clave de CurseForge no puede saber si la hay, así que hace una al día como mucho.
- Para jugar en un **mapa de un mod**, elige *Mapa de un mod* al crear el servidor. Hacen falta el número del mod y el nombre interno del mapa, que da su autor.

## Usuarios

- **Administrador**: todo. **Operador**: encender, apagar, consola y copias. **Espectador**: solo mirar. Puedes crear otros roles.
- Un rol se da para todo el panel o para un servidor concreto.
- En *Actividad* está quién hizo qué.
- **Verificación en dos pasos**: cada uno la activa en *Mi cuenta* con una app de códigos del móvil. Guarda los códigos de recuperación. Muy recomendable si el panel se ve desde internet.

## Página para tus amigos

En *Ajustes → Página para amigos* activas un enlace que se abre sin cuenta. Enseña el mapa, si está abierto, cuántos juegan (y quiénes, si quieres), el evento activo y el próximo reinicio programado. Nada más: ni la dirección, ni los ajustes, ni las contraseñas.

- Tú eliges qué servidores salen. Los que crees después no salen hasta que los marques.
- Quien tenga el enlace puede verla. Si se te escapa, **Cambiar el enlace** deja el viejo sin servicio.
- Tus amigos tienen que poder llegar al panel. Para no abrirlo entero, el proxy puede dejar pasar [solo esta página](INSTALL.md#solo-la-página-para-amigos).

### Invitar a alguien

En *Usuarios → Invitar* eliges qué podrá hacer y cuándo caduca, y sale un enlace para mandárselo. Quien lo abra elige su nombre y su contraseña, así que tú no tienes que inventarle una. Vale para una sola cuenta. El panel no guarda el enlace: si lo pierdes, anula la invitación y haz otra. Si a quien la hizo se le quitan los permisos, sus enlaces dejan de valer.

## Red

El *Resumen* de cada mapa dibuja el camino que sigue un jugador hasta él, y la página *Red* reúne el de todos. Verde es que ese paso va bien, rojo que está cortado y gris que no se ha comprobado. Pulsa un paso para ver la explicación, o cambia entre *Desde fuera* y *Desde casa*.

Cada mapa necesita en el router una regla que mande su puerto UDP a la máquina de Arkel. Para saber si está, Arkel envía un mensaje a la dirección pública de tu casa y mira si vuelve. Lo hace antes de arrancar el mapa (como mucho una vez al día si ya iba bien) o al pulsar *Comprobar ahora* con el mapa cerrado, porque abierto usa él el puerto.

Algunos routers no dejan volver esos mensajes aunque la regla esté bien. Por eso Arkel solo dice que está cortado si con otro puerto sí ha funcionado. Para conocer tu dirección pública se pregunta a `checkip.amazonaws.com`.

## Diagnóstico

*Ajustes → Diagnóstico* mira si Podman contesta, el disco, la memoria, si la máquina llega a Steam, Epic y CurseForge, el reloj, las copias y si los mapas que llevan un cuarto de hora abiertos salen en la lista de servidores no oficiales del juego. Lo que va mal sale arriba, con cómo arreglarlo. Para mirar la lista descarga unos 50 MB cada vez.

Ahí mismo está el **archivo para pedir ayuda**, un `.zip` con los ajustes, el diagnóstico y los últimos registros. Se quitan contraseñas, claves, direcciones IP de fuera y números de jugadores, pero puede llevar nombres y chat de jugadores: dáselo solo a quien te ayude.

## Disco

Pulsa *Disco libre* en el panel, o ve a *Ajustes → Disco*, para ver qué ocupa cada servidor: su partida, sus mods y sus copias. Ahí eliges con cuánto sitio quieres que te avise (10 GB si no cambias nada): sale una franja arriba en todas las páginas y, si lo tienes activado, un mensaje en Discord. Avisa otra vez cuando casi no queda nada.

Con el disco lleno las copias fallan y el juego no puede guardar. El panel no cierra un mapa que no ha podido guardar: haz sitio y vuelve a intentarlo.

## Versiones nuevas de Arkel

Cuando hay una versión nueva, sale abajo en el menú, encima de tu usuario. Al pulsarla ves qué trae y un botón, **Actualizar Arkel**, que lo hace todo:

- Suele tardar menos de un minuto; algo más cuando también cambia lo que ejecuta los mapas. Puedes cerrar la página: sigue sola.
- Los mapas siguen abiertos y nadie se desconecta. El panel deja de contestar un momento al final y vuelve solo.
- Antes guarda una copia del panel. Si la versión nueva no funciona, vuelve la que tenías con todos sus datos.
- Si algo falla, te dice qué y te deja ver los detalles.

El panel mira una vez al día si hay versión nueva; con **Buscar ahora** lo hace en el momento. No se actualiza sin que se lo pidas. Para volver a ver las novedades de la tuya, pulsa el número de versión.

## Problemas frecuentes

**He olvidado la contraseña.** En la máquina, con el usuario del panel: `~/.local/bin/arkel reset-password TU_USUARIO`. Muestra una nueva.

**He perdido el móvil de los códigos.** Entra con un código de recuperación. Si no los tienes, otro administrador puede quitarte la verificación en *Usuarios*, y la orden de arriba también la quita.

**El servidor no sale en la lista del juego.** Comprueba que pone *En marcha*, que buscas con *Servidores no oficiales* marcado y que el puerto UDP está abierto en el router. A veces tarda unos minutos en aparecer.

**Se cierra solo.** Si pone *El mapa se quedó sin memoria*, sube el límite en *Configuración → Servidor* o apaga otro mapa. Si se cae tres veces en diez minutos, el panel deja de intentarlo; mira el final de la consola.

**«No se pudieron instalar estos mods».** El número está mal, el mod ya no existe o no sirve para consolas. Quítalo de la lista y el mapa volverá a arrancar.

**«El mapa no confirmó el guardado».** El panel no cierra un mapa si el juego no confirma que ha guardado. Espera e inténtalo otra vez. *Forzar el cierre* pierde lo jugado desde el último guardado.

**«Podman no responde».** `systemctl --user enable --now podman.socket` y, si no basta, `systemctl --user restart arkel`.

**Demasiados intentos al entrar.** Espera 15 minutos. Los fallos cuentan por dispositivo. Detrás de un proxy hay que decírselo al panel (`--behind-proxy`): si no, todos parecen el mismo.

**Ver el registro del panel.** `journalctl --user -u arkel`.
