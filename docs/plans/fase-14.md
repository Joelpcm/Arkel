# Fase 14: clonar, clústeres y copias fuera de la máquina

1. **Clonar** un servidor: ajustes, mods y contraseñas, con otro puerto. A elegir: otro mapa, el mundo, las listas de jugadores, tareas y eventos. Con mundo sale fuera del clúster, porque duplicaría personajes.
2. **Clúster**: mensaje, copia y ajustes iguales para todos, además de arrancar, reiniciar y parar.
3. **Copias en otro sitio**, a elegir varios:
   - carpeta de otro disco o NAS: la monta quien administra la máquina con `ARKEL_BACKUP_DIR`; la interfaz solo la activa, nunca escribe rutas;
   - almacenamiento compatible con S3 (AWS, Backblaze B2, Cloudflare R2, MinIO…);
   - WebDAV (Nextcloud y muchos NAS).
   Cada sitio guarda las N últimas de cada servidor. Borrar una copia aquí no la borra allí, y se puede traer de vuelta.
4. **Copia del propio panel**, cada día: base de datos, clave, configuración y listas. Fuera de la máquina solo sale cifrada con una contraseña de recuperación. `arkel restore-panel ARCHIVO` la recupera.

Pruebas: contra `rclone serve s3` y `rclone serve webdav`, que comprueban firma y contraseña de verdad.
