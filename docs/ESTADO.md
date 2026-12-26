# Estado del proyecto

Para retomar: lee este archivo, `docs/DISENO.md` y el último plan de `docs/plans/`.

## Fases

| Fase | Estado |
| --- | --- |
| 0. Análisis y diseño | Terminada |
| 1. Base | Terminada |
| 2. Un mapa | En curso |

## Sin verificar

- Red `arkel` de Podman (pasta): el LXC de desarrollo no tiene `/dev/net/tun`. Se prueba con `ARKEL_NETWORK=host`.
- Arranque automático tras reiniciar la máquina.
- Entrada de un jugador real a un servidor.

## Dudas para el usuario

- Para probar aquí la red de Podman haría falta pasar `/dev/net/tun` al CT 800 (cambio en Proxmox y reinicio del contenedor).

## Decisiones de la fase 1

- El código de instalación sale en el log del panel y cambia en cada arranque hasta que hay administrador.
- Límite de intentos: 5 por IP y 50 por cuenta cada 15 minutos, para que nadie pueda bloquear a otro usuario a propósito.
- El editor de INI usará CodeMirror en vez de Monaco: pesa mucho menos dentro del binario.
- La interfaz se construye antes que el binario (`npm run build` en `web/`).

## Entorno de desarrollo (CT 800)

- `target/` es un enlace a `/disk2/arkel-target`. Referencias en `/disk2/arkel-refs`.
- Usuario sin privilegios `arkel` (home `/disk2/arkel-home`); `asark <orden>` ejecuta como él con su sesión de systemd.
- Pruebas de navegador en `/disk2/arkel-tools` (`shot.mjs`), con Chromium propio.
- `arkimg` construye la imagen `localhost/arkel-server:dev`. ASA real instalado en `/disk2/arkel-home/data/real`.
