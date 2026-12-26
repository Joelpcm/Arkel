# Fase 10: mods

Lo comprobado con ASA real: el propio servidor descarga y actualiza los mods de `-mods=` cada vez que arranca, sin clave; deja los datos de cada uno en `ModsUserData/83374/library.json`; y si falta uno, se cierra con el código 10 y escribe `Mods not installed: ...`.

1. Pestaña «Mods» por servidor: añadir por número o buscando, ordenar, quitar y copiar la lista de otro servidor.
2. Buscador de CurseForge con la clave de API que pone el usuario en Ajustes (cifrada, nunca se vuelve a mostrar). Sin clave, todo lo demás funciona.
3. Nombre, autor e imagen: de la biblioteca del juego o de CurseForge, guardados en la base de datos.
4. Aviso de versión nueva y reinicio automático con cuenta atrás, con los mismos ajustes que las actualizaciones de ARK.
5. Mapas de mods, en el asistente y en Opciones.
6. Un mod que no se pudo instalar se explica con su nombre en vez de «código 10».
