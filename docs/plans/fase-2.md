# Fase 2: un mapa

1. `engine`: trait con la única puerta a Podman; montajes y opciones calculados por el panel. Motor en memoria para las pruebas.
2. Servidor falso (`image/fake`): mismo contenedor y mismo script de entrada, con un Wine y un SteamCMD simulados que imitan log, RCON y ficheros.
3. `ini`: edición que conserva comentarios, orden y claves desconocidas.
4. `game`: instalación única compartida, con progreso.
5. `servers` y `monitor`: crear, arrancar, parar con guardado verificado, reiniciar, forzar, borrar; estado real y consumo.
6. WebSocket de estado, operaciones y consumo.
7. Interfaz: panel, lista, asistente de creación y ficha del servidor.
8. Pruebas: motor en memoria, contenedor falso con Podman y servidor real, en el navegador.
