# Estado del proyecto

Para retomar: lee este archivo, `docs/DISENO.md` y el último plan de `docs/plans/`.

## Fases

| Fase | Estado |
| --- | --- |
| 0. Análisis y diseño | Terminada |
| 1. Base | En curso |

## Sin verificar

- Red `arkel` de Podman (pasta): el LXC de desarrollo no tiene `/dev/net/tun`. Se prueba con `ARKEL_NETWORK=host`.
- Arranque automático tras reiniciar la máquina.
- Entrada de un jugador real a un servidor.

## Dudas para el usuario

- Para probar aquí la red de Podman haría falta pasar `/dev/net/tun` al CT 800 (cambio en Proxmox y reinicio del contenedor).

## Entorno de desarrollo (CT 800)

- `target/` es un enlace a `/disk2/arkel-target`. Referencias en `/disk2/arkel-refs`.
- Usuario sin privilegios `arkel` (home `/disk2/arkel-home`); `asark <orden>` ejecuta como él con su sesión de systemd.
- `arkimg` construye la imagen `localhost/arkel-server:dev`. ASA real instalado en `/disk2/arkel-home/data/real`.
