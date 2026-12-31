# Novedades / Changes

El panel lee este archivo para avisar de que hay una versión nueva y contar qué trae. Cada versión lleva sus cambios en los dos idiomas, uno por línea, y va antes que las anteriores.

## 0.6.1

### Español

- El camino que sigue un jugador hasta cada mapa, dibujado en su *Resumen*: internet, tu router, la máquina de Arkel y el mapa, con lo que va bien, lo que está cortado y lo que no se ha comprobado. Pulsa un paso para saber qué es y cómo arreglarlo.
- Arkel comprueba si el router deja pasar el puerto de cada mapa, justo antes de arrancarlo o cuando lo pidas con el mapa cerrado. Si falta la regla, te da la que hay que poner, lista para copiar. Si tu router no permite saberlo, dice que no se ha podido comprobar.
- Página *Red*, con las direcciones de tu casa y el camino de todos los mapas.
- El diagnóstico avisa de los mapas cuyo puerto no deja pasar el router.

### English

- The way a player follows to each map, drawn in its *Overview*: internet, your router, the Arkel machine and the map, with what is fine, what is broken and what has not been checked. Press a step to know what it is and how to fix it.
- Arkel checks whether the router lets the port of each map through, just before starting it or when you ask with the map closed. If the rule is missing, it gives you the one to add, ready to copy. If your router does not allow knowing it, it says that it could not be checked.
- *Network* page, with the addresses of your home and the way to every map.
- The check-up warns about maps whose port the router does not let through.

## 0.6.0

### Español

- 66 ajustes nuevos en *Ajustes del juego*, con su explicación y buscables: criocápsulas sin crionevera cerca o con enemigos al lado, borrado de los domados que sobren, experiencia por tipo de criatura, horario de PvE y PvP, guerras de tribus, límite de generadores, construir en zonas prohibidas y más.
- Categoría nueva «Lost Colony»: búnkeres, hospital criogénico, forja de sangre y puestos.
- *Configuración → Otros ajustes*: pega una opción tal como la dice la guía y el panel la guarda en el archivo que toca, aunque no la conozca. Si ya tiene su sitio en el panel, te dice cuál.
- Las plantillas y las copias entre servidores incluyen los ajustes nuevos. Lo de «Otros ajustes» va en las copias, no en las plantillas.

### English

- 66 new settings in *Game settings*, explained and searchable: cryopods without a cryofridge nearby or with enemies close by, destroying tames over a limit, experience for each kind of creature, PvE and PvP hours, tribe wars, generator limit, building in forbidden areas and more.
- New category “Lost Colony”: bunkers, cryo hospital, bloodforge and outposts.
- *Settings → Other options*: paste an option as the guide says it and the panel saves it in the right file, even if it does not know it. If it already has its place in the panel, it says which.
- Templates and copies between servers include the new settings. What is in “Other options” goes in copies, not in templates.

## 0.5.0

### Español

- Actualizar Arkel tarda segundos en vez de minutos: descarga el programa ya hecho en lugar de construirlo en tu máquina. Tampoco hacen falta ya los 6 GB de disco y 3 GB de memoria libres.
- El panel deja de ser un contenedor y pasa a ser un programa de tu usuario, todavía sin root. Los mapas siguen cada uno en su contenedor. El cambio se hace solo al actualizar: conserva tus datos, tu dirección y tus opciones, los mapas no se cierran y, si algo falla, vuelve la versión de antes.
- Sus ajustes están en un solo archivo, `~/.config/arkel/arkel.env`, y las órdenes empiezan por `~/.local/bin/arkel`, por ejemplo `~/.local/bin/arkel reset-password USUARIO`.
- Los fallos al entrar cuentan por dispositivo: antes, los de uno podían bloquear a todos.

### English

- Updating Arkel takes seconds instead of minutes: it downloads the program already made instead of building it in your machine. The 6 GB of disk and 3 GB of memory are not needed any more either.
- The panel is no longer a container but a program of your user, still without root. Each map is still in its own container. The change happens by itself when updating: it keeps your data, address and options, the maps do not close and, if something fails, the version before comes back.
- Its settings are in a single file, `~/.config/arkel/arkel.env`, and its orders start with `~/.local/bin/arkel`, such as `~/.local/bin/arkel reset-password USER`.
- Failed attempts to sign in count for each device: those of one could block everybody before.

## 0.4.0

### Español

- El panel va siempre cifrado (HTTPS), también en la red de casa. **La primera vez el navegador avisará** de que no conoce el certificado, porque lo crea Arkel: elige «Avanzado» y continúa. La dirección y el puerto son los mismos. En Ajustes → Conexión segura está cómo quitar el aviso y cómo usar el certificado de un dominio. Si tienes delante un proxy con HTTPS, no cambia nada.
- Aspecto nuevo en todo el panel, de día y de noche. Cada servidor muestra el paisaje de su mapa con un obelisco cuya luz dice cómo está: turquesa en marcha, ámbar arrancando o parando, rojo si ha fallado y apagado si está parado.
- Buscador arriba, o con Ctrl+K: escribe parte del nombre de un servidor, una página o un ajuste y ve directo.
- Diagnóstico (Ajustes → Diagnóstico): mira Podman, el disco, la memoria, internet, el reloj, las copias y si cada mapa sale en la lista de servidores del juego, y dice cómo arreglar lo que falle.
- Archivo para pedir ayuda, en la misma página: un .zip con los ajustes y los últimos registros, sin contraseñas, claves, direcciones IP de fuera ni números de jugadores.
- Invitaciones (Usuarios → Invitar): un enlace para que alguien cree su propia cuenta con los permisos que elijas. Vale para una sola cuenta, caduca y se puede anular.
- El botón de copiar avisa si el navegador no le deja, y funciona también dentro de los diálogos sin HTTPS.

### English

- The panel is always encrypted (HTTPS), also in the home network. **The first time the browser will warn** that it does not know the certificate, as Arkel makes it: choose “Advanced” and go on. The address and the port are the same. Settings → Secure connection has how to remove the warning and how to use the certificate of a domain. With an HTTPS proxy in front, nothing changes.
- A new look for the whole panel, by day and by night. Each server shows the landscape of its map with an obelisk whose light says how it is: teal running, amber starting or stopping, red if it crashed and dark while stopped.
- Search at the top, or with Ctrl+K: write part of the name of a server, a page or a setting and go straight there.
- Check-up (Settings → Check-up): looks at Podman, the disk, the memory, the internet, the clock, the backups and whether each map shows in the game's list of servers, and says how to fix what is wrong.
- A file to ask for help, on the same page: a .zip with the settings and the last logs, without passwords, keys, outside IP addresses or numbers of players.
- Invitations (Users → Invite): a link for somebody to create their own account with the permissions you choose. It is good for one account, expires and can be cancelled.
- The copy button says when the browser does not let it, and also works inside dialogs without HTTPS.

## 0.3.3

### Español

- Al abrir la lista de un ajuste numérico, la página ya no salta hacia arriba: la lista sale junto a su ajuste.
- En las opciones de un servidor, guardar vacía la contraseña de administrador crea una segura, como al crear el servidor. Antes daba un error.
- El editor de niveles avisa de que Survival Ascended tiene un nivel máximo propio que la tabla no puede subir. Los puntos de engrama propios se rellenan con los del juego, no con 10 en todos.

### English

- Opening the list of a number setting no longer makes the page jump to the top: the list shows beside its setting.
- In the options of a server, saving the administrator password empty makes up a safe one, as when creating the server. It used to be an error.
- The levels editor warns that Survival Ascended has a maximum level of its own that the table cannot raise. Own engram points start with the ones of the game, not with 10 for all.

## 0.3.2

### Español

- Puntos por nivel recomendados: el perfil «Recomendado» ya no sube solo el peso, también algo la salud, el aguante, el oxígeno, la comida, el agua y la fortaleza del jugador, y el aguante y la comida de los dinos domados.
- Botón «Poner los recomendados» en la tabla de puntos por nivel, al crear un servidor y en su configuración, para rellenarla sin cambiar nada más. El daño y la velocidad se quedan como en el juego.

### English

- Recommended points per level: the “Recommended” profile no longer raises only the weight, but also a bit the health, stamina, oxygen, food, water and fortitude of the player, and the stamina and food of tamed dinos.
- A “Use the recommended ones” button in the table of points per level, when creating a server and in its settings, to fill it in without changing anything else. Damage and speed stay as in the game.

## 0.3.1

### Español

- En algunas máquinas, sobre todo contenedores de Proxmox con Debian, el panel tardaba 90 segundos de más en arrancar al encenderlas: esperaba un aviso de «red lista» que nunca llegaba. Ahora arranca en cuanto hay conexión. Se arregla solo al actualizar.
- Las notas de cada versión en GitHub cuentan todo lo que cambia desde la versión publicada anterior, con un enlace a los cambios del código.

### English

- On some machines, above all Debian containers in Proxmox, the panel took 90 extra seconds to start when they were turned on: it waited for a “network ready” notice that never came. Now it starts as soon as there is a connection. Updating fixes it.
- The notes of each version on GitHub tell everything that changes since the version published before, with a link to the changes in the code.

## 0.3.0

### Español

- Instalar y actualizar ponen ahora la última versión publicada en GitHub (Releases), no lo último que haya en el repositorio: lo que está a medias no le llega a nadie. A mano basta con `cd Arkel && ./install.sh`, sin `git pull`; con `--this-version` instala la carpeta tal como está. Nunca se vuelve a una versión anterior.
- Los mapas salen en la lista de servidores no oficiales aunque la máquina esté en español: el panel escribe siempre `Culture=en` en `[Internationalization]`, salvo que hayas puesto otra.

### English

- Installing and updating now take the latest version published on GitHub (Releases), not the latest that is in the repository: unfinished work reaches nobody. By hand, `cd Arkel && ./install.sh` is enough, without `git pull`; with `--this-version` it installs the folder as it is. It never goes back to an older version.
- Maps show in the list of unofficial servers even when the machine is in Spanish: the panel always writes `Culture=en` in `[Internationalization]`, unless you set another one.

## 0.2.12

### Español

- El límite de procesador se puede poner de medio en medio núcleo: 1, 1,5, 2, 2,5, 3, 3,5… hasta 8, y después de uno en uno.
- El procesador de cada mapa se muestra ahora sobre lo que puede usar (su límite o todos los núcleos): 100 % es que lo usa todo. Debajo dice cuántos núcleos está usando, por ejemplo «1,3 de 4 núcleos». La gráfica de evolución usa la misma medida.
- Nuevo en el Panel: «Procesador de la máquina», con una gráfica pequeña por núcleo de los últimos 5 minutos. Como mucho se ven 16; si la máquina tiene más, se juntan los vecinos para que la página no se descoloque.

### English

- The processor limit can be set in halves: 1, 1.5, 2, 2.5, 3, 3.5… up to 8, and one by one after that.
- The processor of each map is now shown against what it can use (its limit or every core): 100% means it uses all of it. Below it says how many cores it is using, such as “1.3 of 4 cores”. The history chart uses the same measure.
- New on the Dashboard: “Machine processor”, with a small chart per core for the last 5 minutes. At most 16 are shown; if the machine has more, neighbours are put together so the page keeps its shape.

## 0.2.11

### Español

- Comprobar los archivos del juego cada semana o cada mes (Ajustes → Actualizaciones): Steam revisa ARK entero y vuelve a descargar lo que esté dañado, a la hora de las actualizaciones automáticas. Los mapas en marcha se cierran avisando a los jugadores y con una copia antes, y se vuelven a abrir solos.
- También se comprueban al instalar cada versión nueva (se puede quitar), para que una descarga a medias no deje el juego roto.
- «Verificar los archivos» ya no pide parar los servidores: avisa a los jugadores, cierra los mapas y los vuelve a abrir. El panel dice cuándo se comprobaron por última vez, y avisa por Discord si tuvo que reparar algo.

### English

- Check the files of the game every week or every month (Settings → Updates): Steam goes through the whole of ARK and downloads again what is damaged, at the hour of the automatic updates. Running maps are closed warning the players and with a backup first, and open again by themselves.
- They are also checked when installing each new version (it can be turned off), so that a half-finished download does not leave the game broken.
- “Verify the files” no longer needs the servers stopped: it warns the players, closes the maps and opens them again. The panel says when they were last checked, and tells on Discord if something had to be repaired.

## 0.2.10

### Español

- Al crear un mapa y en Configuración, el panel comprueba cada número antes de guardar: los que el juego no admite (un 0 que lo pararía todo, un negativo, decimales donde no van, más de lo que permite) salen en rojo con lo que falta, y no se guardan hasta corregirlos.
- Los multiplicadores se eligen de una lista con los valores habituales (0,1, 0,5, 1, 2, 3, 5, 10, 20…), y se puede escribir cualquier otro. El nivel de dificultad dice hasta qué nivel salen los salvajes.
- La tabla de puntos por nivel, con estadísticas separadas para el jugador, los dinos domados y los salvajes, ya se puede rellenar también al crear el mapa (paso Ajustes avanzados).
- Nuevo punto de partida «Recomendado», con lo que suelen usar los servidores no oficiales: XP y recolección x3, doma x5, cría x10, pilas x3, el doble de peso por nivel, recoger construcciones siempre, mimos de cualquiera y tónico de olvido sin límite.
- Un evento que multiplica un valor ya muy alto ya no puede impedir que arranque el mapa: se queda en el máximo que admite el juego.

### English

- When creating a map and in Settings, the panel checks every number before saving: the ones the game does not take (a 0 that would stop everything, a negative, decimals where they do not go, more than it allows) show in red with what is wrong, and are not saved until they are fixed.
- Multipliers are chosen from a list of the usual values (0.1, 0.5, 1, 2, 3, 5, 10, 20…), and any other can be written. The difficulty level says up to what level wild dinos appear.
- The points per level table, with separate stats for the player, tamed dinos and wild dinos, can now also be filled in when creating the map (Advanced settings step).
- New “Recommended” starting point, with what unofficial servers usually run: XP and harvesting x3, taming x5, breeding x10, stacks x3, twice the weight per level, structures can always be picked up, anybody can cuddle babies and unlimited mindwipes.
- An event that multiplies a value that is already very high can no longer stop the map from starting: it stays at the most the game takes.

## 0.2.9

### Español

- Límite de procesador por servidor, al crearlo y en Configuración → Servidor: sin límite o de 1 núcleo a todos los de la máquina. Sirve para dejar sitio a otros mapas; cambiarlo pide reiniciar.
- La tarjeta del procesador muestra cuánto usa de lo que puede usar (su límite o todos los núcleos). 100 % sigue siendo un núcleo entero, así que con 4 núcleos el tope es 400 %.

### English

- Processor limit for each server, when creating it and in Settings → Server: no limit, or from 1 core to all those of the machine. It leaves room for other maps; changing it needs a restart.
- The processor card shows how much it uses of what it can use (its limit or every core). 100% is still one full core, so with 4 cores the top is 400%.

## 0.2.8

### Español

- Anuncios (pestaña Chat): mensajes que el panel dice por turnos en el chat cada cierto tiempo, de 10 minutos a 2 horas, mientras haya alguien conectado. Sirven para recordar las normas, el Discord o el próximo reinicio, y pueden llevar el servidor, el mapa, los conectados y el próximo reinicio.
- Se pueden mostrar también en grande en el centro de la pantalla, y probar cada uno en el juego antes de guardarlos. Hay ejemplos para empezar.
- Nuevo dato para la bienvenida, las respuestas y los anuncios: {ritmos}, que dice la experiencia, recolección, doma y cría del servidor tal como están (eventos incluidos). Hay un ejemplo de respuesta !rates que lo usa.
- Arreglado: la bienvenida, las respuestas del chat y otras secciones volvían a lo guardado al poco de cambiarlas mientras el servidor estaba en marcha, como si se cancelaran solas.
- El interruptor de la bienvenida, las respuestas y los anuncios se llama ahora «Activar», con una explicación de lo que hace.

### English

- Announcements (Chat tab): messages the panel says in turn in the chat every so often, from 10 minutes to 2 hours, while somebody is online. They are useful to remind of the rules, the Discord or the next restart, and can include the server, the map, who is online and the next restart.
- They can also show big in the middle of the screen, and each one can be tried in the game before saving. There are examples to start with.
- New detail for the welcome, the answers and the announcements: {rates}, which says the experience, harvest, taming and breeding of the server as they are (events included). There is an example answer !rates that uses it.
- Fixed: the welcome, the chat answers and other sections went back to what was saved soon after changing them while the server was running, as if they cancelled themselves.
- The switch of the welcome, the answers and the announcements is now called “Enable”, with an explanation of what it does.

## 0.2.7

### Español

- Cuidados automáticos (pestaña Eventos y tareas): el panel puede reiniciar el mapa por su cuenta cuando lleva muchas horas encendido y no hay nadie, o cuando usa más memoria de la que elijas. Si hay gente dentro, la avisa antes como en cualquier reinicio.
- Vigilancia de los FPS: si el servidor va lento durante un rato, te avisa por Discord o lo reinicia avisando a los jugadores.
- Nunca reinicia más de una vez por hora, y si el problema vuelve enseguida, solo avisa. En el registro de actividad queda cada reinicio y su motivo; nunca cuenta como caída.

### English

- Automatic care (Events and tasks tab): the panel can restart the map on its own when it has been open for many hours with nobody in, or when it uses more memory than you choose. If people are in, they are warned first as in any restart.
- FPS watch: if the server stays slow for a while, it tells you on Discord or restarts it, warning the players.
- It never restarts more than once an hour, and if the problem comes back soon, it only tells you. Each restart and its reason are kept in the activity log; it never counts as a crash.

## 0.2.6

### Español

- La pestaña Jugadores tiene un resumen de los últimos 7 o 30 días: cuántos jugadores vinieron y cuántos eran nuevos, el tiempo jugado comparado con los días anteriores, el máximo a la vez y los que más han jugado. Cuenta desde esta versión.
- Nuevo aviso en Discord, si lo activas: los lunes a las 10:00, ese resumen de todos los servidores.

### English

- The Players tab has a summary of the last 7 or 30 days: how many players came and how many were new, the time played compared with the days before, the most at once and who played the most. It counts from this version on.
- New Discord notice, if you turn it on: on Mondays at 10:00, that summary for every server.

## 0.2.5

### Español

- Respuestas en el chat (pestaña Chat): cuando un jugador escribe una palabra con «!» delante, como !normas o !discord, el panel le contesta con lo que hayas puesto. Hay ejemplos para empezar.
- El panel contesta solo a !ayuda (lo que se puede escribir) y !hora (la hora y el próximo reinicio).
- Votaciones con !dia y !noche: si vota la parte de los conectados que elijas en 2 minutos, cambia la hora del juego.

### English

- Answers in the chat (Chat tab): when a player writes a word with “!” before it, such as !rules or !discord, the panel answers with what you wrote. There are examples to start with.
- The panel answers !help (what can be written) and !time (the time and the next restart) on its own.
- Votes with !day and !night: if the share of those online that you choose votes within 2 minutes, the time of the game changes.

## 0.2.4

### Español

- La consola tiene un buscador de órdenes del juego por grupos (chat, jugadores, tribus, mundo, información) con 30 órdenes; cada una pide lo que necesita con listas: jugadores, tribus, objetos y criaturas, sin copiar identificadores.
- Nuevas órdenes: mensaje privado, dar objetos y experiencia, cambiar el nombre de un personaje o una tribu, modo creativo, vaciar el inventario, matar a un personaje, borrar lo de una tribu, velocidad del juego y borrar una especie.
- Las que no se pueden deshacer piden confirmación, y se ve la orden exacta antes de enviarla; también se puede dejar en la consola para cambiarla.
- El menú de cada jugador conectado tiene esas acciones directamente.

### English

- The console has a finder of game commands by group (chat, players, tribes, world, information) with 30 commands; each asks for what it needs with lists: players, tribes, items and creatures, without copying ids.
- New commands: private message, give items and experience, rename a character or a tribe, creative mode, empty an inventory, kill a character, remove what a tribe has, game speed and remove a species.
- Those that cannot be undone ask first, and the exact command shows before it is sent; it can also be left in the console to change it.
- The menu of each player online has those actions right there.

## 0.2.3

### Español

- Un segundo panel sobre la misma carpeta de datos no arranca y dice cuál la está usando: los dos harían las tareas programadas y cada uno tomaría lo que hace el otro por una caída.

### English

- A second panel on the same data folder does not start and says which one is using it: both would run the scheduled tasks, and each would take what the other does for a crash.

## 0.2.2

### Español

- La página Versión se entera sola de que hay una nueva, sin tener que recargarla.

### English

- The Version page finds out on its own that there is a new one, without reloading it.

## 0.2.1

### Español

- El instalador avisa nada más empezar si tu usuario no puede escribir en la carpeta de datos, en vez de después de construir las imágenes.

### English

- The installer warns right at the start if your user cannot write in the data folder, instead of after building the images.

## 0.2.0

### Español

- Chat del juego en la web: lee lo que escriben los jugadores y contéstales.
- Censo del mapa: cuántas criaturas hay de cada especie, dónde están y si falta alguna.
- Bienvenida y normas: el panel saluda en el chat a quien entra.
- Aviso antes de que se llene el disco, y una lista de qué ocupa.
- Copias automáticas antes de poner, quitar o actualizar mods. Cada cuánto se hacen las demás se elige en la pestaña Copias y al crear un servidor.
- Fluidez del servidor, con su gráfica: si va a tirones, se ve.
- Aviso de versión nueva de Arkel, con lo que trae y un botón para ponerla. Si no funciona, vuelve sola la de antes.
- Ajustes ordenados por grupos, y mejor vista en el móvil.
- Más resistente a cortes de luz y al disco lleno en mitad de una copia, una restauración o una actualización.

### English

- In-game chat on the web: read what the players write and answer them.
- Census of the map: how many creatures there are of each species, where they are and whether any is missing.
- Welcome and rules: the panel greets whoever comes in on the chat.
- A warning before the disk fills up, and a list of what takes it.
- Automatic backups before adding, removing or updating mods. How often the others are made is chosen in the Backups tab and when creating a server.
- Smoothness of the server, with its chart: if it lags, it shows.
- A notice when there is a new version of Arkel, with what it brings and a button to install it. If it does not work, the one before comes back on its own.
- Settings in groups, and a better view on phones.
- Sturdier when the power goes or the disk fills up during a backup, a restore or an update.

## 0.1.0

### Español

- Primera versión.

### English

- First version.
