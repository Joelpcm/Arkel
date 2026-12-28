<div align="center">
  <img src="web/static/icon.svg" alt="" width="112" height="112" />

  # Arkel

  **Panel web autoalojado para tus servidores de ARK: Survival Ascended**

  [English](README.md)
</div>

---

Arkel crea y administra servidores de ARK: Survival Ascended (ASA) desde el navegador. Eliges mapa, nombre y cómo quieres jugar; el panel descarga el juego, lo configura, asigna los puertos y lo arranca. No hay que editar archivos ni usar la terminal.

## Qué hace

- **Un servidor por mapa**, cada uno en su contenedor de Podman sin root. La instalación del juego (14 GB) se comparte entre todos.
- **Asistente de creación** con puntos de partida (oficial, solo o con amigos…) y 185 ajustes explicados. También se puede editar el INI a mano.
- **Editores como los del Ark Server Manager**: engramas, criaturas, zonas de aparición, objetos y recetas, cajas de botín, niveles y puntos por nivel. Se elige de listas sacadas del juego instalado y de tus mods, sin escribir clases a mano.
- **Historial de la configuración**, con vuelta atrás, y **plantillas** para llevar tu botín, tus niveles o tus criaturas a otro servidor.
- **Página para tus amigos**: un enlace, sin cuenta, con el mapa, quién juega y el próximo reinicio.
- **Jugadores**: historial, tiempo jugado, vetos, lista blanca y administradores.
- **Chat del juego**: lee lo que escriben los jugadores y contéstales desde la web. **Bienvenida y normas** automáticas a quien entra.
- **Consola en vivo** y órdenes habituales a un clic.
- **Apagado seguro**: no para un mapa hasta que el juego confirma que ha guardado.
- **Copias** a mano, cada cierto tiempo y antes de cada cambio delicado (actualizar ARK, poner o quitar mods), con restauración en un clic, entera o de un solo jugador o tribu. Importa partidas de otro servidor o de un jugador.
- **Copias en otro sitio**: otro disco, un NAS, Nextcloud (WebDAV) o una nube compatible con S3. El propio panel también se copia, cifrado.
- **Actualizaciones** de ARK a mano o automáticas, con cuenta atrás en el chat, copia previa y rearranque. Las del propio panel, con un botón y vuelta atrás si algo falla.
- **Censo del mapa**: cuántas criaturas hay de cada especie, dónde están, qué nivel tienen y si alguna ha desaparecido, leído del guardado.
- **Registro de tribus**: domas, muertes, destrozos y miembros de cada una.
- **Eventos** que se ponen y se quitan solos: multiplicadores y los de temporada del juego (Navidad, Halloween…), y tareas programadas: copias, reinicios, mensajes, renovar dinos salvajes.
- **Mods** de CurseForge y mapas de mods: buscar, ordenar y actualizar.
- **Clústeres** para viajar entre mapas, con mensajes, copias y ajustes para todos a la vez.
- **Duplicar un servidor**, con o sin su mundo.
- **Vigilancia**: levanta los mapas que se caen y avisa en Discord. También avisa antes de que se llene el disco y dice qué ocupa, y cuando hay una versión nueva de Arkel.
- **Usuarios y roles**, para todo el panel o para un solo servidor, con verificación en dos pasos y registro de actividad.
- **Diagnóstico** con cómo arreglar cada cosa, y un archivo sin contraseñas para pedir ayuda.
- **Invitaciones**: un enlace para que cada uno cree su propia cuenta.
- En español e inglés, y pensado también para el móvil.

## Requisitos

| | |
| --- | --- |
| Sistema | Linux x86-64 con systemd. Probado en Debian 13 |
| Podman | 4.9 o posterior (probado con 5.4), sin root |
| Memoria | Unos 11 GB por mapa sin jugadores; mejor 16 GB o más |
| Disco | 25 GB libres para empezar, más mundos y copias |

## Instalar

Con un usuario normal, no root:

```bash
sudo apt install git podman uidmap passt netavark aardvark-dns dbus-user-session
git clone https://github.com/Joelpcm/Arkel.git
cd Arkel
./install.sh
```

Instala la última versión publicada en [Releases](https://github.com/Joelpcm/Arkel/releases), no lo que esté a medias en el repositorio. Al acabar muestra la dirección del panel y un código para crear el primer usuario. Las versiones nuevas se ponen desde el propio panel, con un botón.

La guía completa, con los pasos para Proxmox, está en [docs/INSTALL.md](docs/INSTALL.md). El uso diario y los problemas frecuentes, en [docs/GUIA.md](docs/GUIA.md).

## Seguridad

- Nada se ejecuta como root, y el juego corre con un usuario distinto del que controla Podman.
- El panel solo crea contenedores con su propia imagen y carpetas que calcula él; ninguna ruta llega desde la web.
- RCON no se publica: solo lo usa el panel por una red interna.
- Sin contraseñas por defecto. Los intentos de entrar están limitados.
- El panel va siempre cifrado (HTTPS), también en casa. El navegador avisa la primera vez, porque el certificado lo crea Arkel ([quitar el aviso](docs/INSTALL.md#conexión-cifrada-https)).
- Para entrar desde fuera, mejor una VPN o un proxy inverso que abrir el puerto del panel ([cómo](docs/INSTALL.md#acceso-desde-fuera)).

## Desarrollo

Rust (Axum, Tokio, SQLite) y Svelte 5. El binario lleva la interfaz dentro.

```bash
(cd web && npm ci && npm run build)
cargo run
scripts/check.sh   # lo mismo que comprueba la CI
```

El diseño está en [docs/DISENO.md](docs/DISENO.md).

### Publicar una versión

Las instalaciones solo reciben versiones publicadas, así que lo que se sube a `main` no le llega a nadie hasta que se publica:

1. En `main`, sube la versión en `Cargo.toml` (y `Cargo.lock`) y escribe qué trae en `CHANGELOG.md`, bajo `## 1.2.3`.
2. En GitHub: *Actions → Publicar versión → Run workflow*, sobre `main`.

Pasa las mismas comprobaciones que la CI y, si todo va bien, crea la release `v1.2.3`. Sus notas son todo lo que dice el CHANGELOG desde la release anterior, con un enlace a los cambios del código. Se niega si esa versión ya está publicada o si el CHANGELOG no dice nada de ella. Los paneles la ven en un día como mucho, o al pulsar *Buscar ahora*.

## Licencia

Arkel es **source-available** bajo la [PolyForm Noncommercial License 1.0.0](LICENSE): puedes usarlo, estudiarlo y modificarlo para cualquier fin no comercial. El código de terceros conserva su licencia, en [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

No tiene relación con Studio Wildcard, Snail Games ni Valve. ARK: Survival Ascended es de sus dueños.
