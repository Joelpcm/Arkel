# Arkel: análisis y diseño

Panel web autoalojado para servidores de ARK: Survival Ascended (ASA). Un solo
binario en Rust con la interfaz embebida, SQLite para los datos y un contenedor
de Podman sin root por cada mapa.

## 1. Qué se aprovecha de cada referencia

| Referencia | Licencia | Qué se toma | Qué no |
| --- | --- | --- | --- |
| [Cubel](https://github.com/Joelpcm/Cubel) (`8a88f4b`) | Propia; lo de DiscoPanel, MIT | Interfaz Svelte: componentes `ui/`, tema, disposición, tarjetas, consola. En el backend, las ideas: operaciones con progreso, copia previa a restaurar, permisos por recurso y servidor | Todo lo de Minecraft, protobuf/Connect, módulos, proxy, Docker con root |
| [POK](https://github.com/Acekorneya/Ark-Survival-Ascended-Server) (`73892c5`) | MIT | Arranque con GE-Proton (`proton runinprefix`) y apagado con guardado confirmado en el log | `POK-manager.sh`, coordinación de actualizaciones, vigilancia y copias: las hace el panel |
| [obelisk-ark-panel](https://github.com/TimonNL2/obelisk-ark-panel) (`4adc9e5`) | MIT | Catálogo de ajustes INI con sus valores por defecto y la idea de editar línea a línea | Gestión de procesos en el host |
| [cerious-aasm](https://github.com/ryoucerious/cerious-aasm) (`5b63baa`) | MIT | Casos límite (ver §7) | Electron, malla de equipos, AsaApi |
| [pok-manager-ui](https://github.com/sselph/pok-manager-ui) (`dba5b97`) | MIT | Consulta: avisos de Discord y secuencia de actualización | Código |
| [discopanel](https://github.com/nickheyer/discopanel) (`c8cbb0e`) | MIT | Consulta: es el origen de la interfaz de Cubel | Código nuevo |

No hay código GPL ni sin licencia. Lo copiado se anota en `THIRD_PARTY_NOTICES.md`.

## 2. Arquitectura

```text
navegador ──HTTP/WS──> arkel (contenedor, UID 0 en el espacio de usuario = usuario sin root del host)
                         │  Axum · SQLite · interfaz embebida
                         ├── socket de Podman del usuario (API compatible con Docker)
                         ├── red interna «arkel» ── RCON ──> arkel-<id>  (un contenedor por mapa)
                         └── /data
```

- **`arkel`**: único proceso del panel. Módulos: `auth`, `api`, `db`, `engine`
  (contenedores), `servers` (ciclo de vida), `monitor`, `rcon`, `ini`, `catalog`,
  `backup`, `import`, `scheduler`, `updates`, `notify`, `ws`.
- **`engine`** es un *trait*. La implementación real usa bollard; las pruebas, un
  motor en memoria. Es el único módulo que habla con Podman y solo sabe crear
  contenedores con la imagen configurada y montajes calculados por el panel:
  ninguna ruta ni opción de contenedor llega desde la API.
- **Imagen `arkel-server`** (`image/`): debian:trixie-slim, SteamCMD y GE-Proton
  fijados por checksum. No contiene el juego.

### Usuarios y permisos en disco

El juego corre como UID 1000 *dentro* del contenedor, que en el host es un UID
subordinado distinto del usuario que tiene el socket de Podman. Si alguien
escapara de un servidor, no tendría acceso al socket. El panel corre como UID 0
de su contenedor (el usuario sin privilegios del host), que sí puede leer y
escribir esos ficheros. Para desarrollo sin contenedor se usa `podman unshare`.

Los contenedores de juego llevan `cap-drop=ALL` y `no-new-privileges`, montan los
ficheros del servidor en **solo lectura** y no montan el socket.

### Datos en disco

```text
/data
  arkel.db            base de datos
  secret.key          clave para cifrar secretos (0600)
  server/             instalación única de ASA (~15 GB), compartida
  servers/<id>/
    config/           INI del panel: los que cuentan
    saved/            ShooterGame/Saved del mapa
    mods/             mods descargados por el mapa
  clusters/<id>/      transferencias
  backups/<id>/       copias .zip
  imports/            subidas en curso
```

## 3. Decisiones

| Decisión | Motivo |
| --- | --- |
| Una sola instalación del juego, compartida en solo lectura | Los mapas oficiales vienen todos en el depot 2430931 (11,4 GB de descarga). Ahorra ~15 GB por mapa. A cambio, actualizar exige parar todos los mapas |
| Los INI del panel mandan | ASA reescribe `GameUserSettings.ini` al cerrarse y pierde comentarios. El panel guarda su copia y la escribe antes de cada arranque; editar con el servidor encendido no se pierde |
| Contraseñas por INI, no por línea de órdenes | La línea de órdenes se ve en la lista de procesos y en `podman inspect` |
| Guardado verificado dentro del contenedor | Vale tanto si para el panel como si se apaga la máquina (`SIGTERM`) |
| Parar falla si el guardado no se confirma | Se ofrece «forzar» aparte; nunca se pierde progreso en silencio |
| Sin política de reinicio en Podman | El panel arranca al inicio y levanta los mapas que estaban encendidos; así las caídas pasan siempre por el panel, con límite de intentos y aviso |
| RCON sin publicar | Solo en la red interna `arkel`. En modo `host` (desarrollo) queda en la máquina y se avisa |
| rusqlite con SQLite incluido | Datos pequeños y locales; sin servicio aparte |
| Copias en `.zip` | Se abren en cualquier sistema y sirven también para importar |
| Controlador de pantalla nulo de Wine en vez de Xvfb | Un servidor dedicado no dibuja nada. Confirmado con ASA real |
| Llamar al Wine de GE-Proton sin su script `proton` | El script rehace una plantilla de 612 MB si falta. Sin él y sin la parte de 32 bits la imagen pasa de 1,87 a 1,04 GB |
| Descarga del servidor con progreso propio | El panel lee la salida de SteamCMD |

## 4. Modelo de datos

- `users` (nombre, hash argon2id, idioma, activo) · `sessions` (hash del token, caducidad)
- `roles` (permisos) · `role_assignments` (usuario, rol, servidor o «todos»)
- `servers` (mapa, nombre, puertos, jugadores, memoria, opciones, estado deseado, clúster)
- `clusters` · `server_mods` (orden de carga)
- `backups` (motivo, tamaño, build, suma) · `tasks` y `task_runs`
- `audit_log` · `settings` (clave/valor; los secretos, cifrados con ChaCha20-Poly1305)

## 5. API

REST en `/api/v1`, JSON, errores `{ "error": { "code", "message" } }`; `code` es
estable y la interfaz lo traduce. Sesión en cookie `HttpOnly; SameSite=Strict`,
con comprobación de `Origin` en todo lo que modifica.

| Grupo | Rutas |
| --- | --- |
| Inicio | `GET /status`, `POST /setup` |
| Sesión | `POST /auth/login`, `POST /auth/logout`, `GET/PATCH /auth/me` |
| Servidores | `GET/POST /servers`, `GET/PATCH/DELETE /servers/{id}`, `POST /servers/{id}/{start,stop,restart,kill}` |
| Consola | `GET /servers/{id}/logs`, `POST /servers/{id}/command`, `GET /servers/{id}/players` |
| Configuración | `GET /catalog`, `GET/PUT /servers/{id}/settings`, `GET/PUT /servers/{id}/files/{ini}` |
| Copias | `GET/POST /servers/{id}/backups`, `.../{backup}/restore`, `.../download`, `/imports` |
| Juego | `GET /game`, `POST /game/install`, `POST /game/check`, `POST /game/update`, `POST /game/verify` |
| Tareas | `/tasks` |
| Clústeres, usuarios, roles, auditoría, ajustes | CRUD |
| Tiempo real | `GET /ws`: estado, consumo, operaciones, consola |

## 6. Seguridad

- Primer arranque con código de un solo uso que sale en el log del panel: nadie
  que llegue antes por la red puede crear el administrador.
- Intentos de login limitados por IP y por usuario; tiempo constante si el
  usuario no existe.
- RCON solo interno. Contraseñas y webhook nunca vuelven por la API.
- Copias e importaciones: rutas normalizadas, sin enlaces simbólicos, con lista
  de extensiones y límites de tamaño y número de ficheros.

## 7. Casos límite tomados de las referencias

- `World Save Complete` en el log es la única prueba de guardado; la respuesta de RCON no lo es.
- RCON no escucha hasta `advertising for join`; `Full Startup` sale antes.
- El log puede empezar con BOM y el lanzador de Proton puede acabar antes que el juego.
- SteamCMD puede devolver 0 aunque falle: manda su línea `Success!`.
- Bajo Wine hacen falta `-NoHangDetection`, `-NOSTEAM` y `-norhithread` (Cerious).
- `ServerPVE` sin `=True` se interpreta como falso.
- Los mods los descarga el propio servidor al arrancar con `-mods=`.

## 8. Riesgos

| Riesgo | Respuesta |
| --- | --- |
| ASA no arranca con Podman sin root | Resuelto: probado con ASA real en la fase 0 (§9) |
| Falta de memoria (10-18 GB por mapa) | Límite por contenedor, aviso al crear si no cabe |
| Una actualización de ASA rompe Proton | Versión fijada y ajustable en la construcción; copia previa a cada actualización |
| Cambio de nombres de clave INI | El editor de texto siempre permite cualquier clave |

## 9. Resultados de la prueba real (26-12-2026, build 27643206)

Máquina: LXC Debian 13 con 4 núcleos y 17 GB de RAM; Podman 5.4.2 sin root, red `host`.

| Qué | Resultado |
| --- | --- |
| Descarga con SteamCMD | 11,4 GB; 14 GB instalados |
| Imagen propia | 1,04 GB (81,6 MB son la base) |
| Usuario dentro / fuera | UID 1000 / subordinado 10999; `cap-drop=all`, `no-new-privileges` |
| Instalación en solo lectura | Funciona montando aparte `Saved` y `Binaries/Win64/ShooterGame` (mods) |
| Arranque de The Island | 85-100 s hasta `advertising for join` |
| Memoria | 11,1 GB sin jugadores, mundo nuevo |
| Guardado verificado | 4 s |
| Apagado (`podman stop`) | 23-26 s, código 0, dos guardados en el log |
| Apagado a mitad de arranque | 71 s: espera a que el mapa responda, guarda y sale con 0 |
| INI | ASA **borra los comentarios** y añade ~300 claves; conserva las desconocidas |
| Guardado en disco | `<Mapa>.ark` es SQLite con `-journal` aparte, más `.arkrbf` de reversión |

Mapas incluidos en la instalación (hay un `.umap` de cada uno en los paquetes):
The Island, Scorched Earth, The Center, Aberration, Extinction, Ragnarok,
Valguero, Astraeos, Lost Colony, Genesis y Dragontopia. Fjordur, Crystal Isles y
Lost Island solo aparecen citados en el ejecutable: aún no se distribuyen.

**No verificado aquí:** la red propia de Podman (este LXC no tiene
`/dev/net/tun`), el arranque tras reiniciar la máquina y la entrada de un
jugador real.
