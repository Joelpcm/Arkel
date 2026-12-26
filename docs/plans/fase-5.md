# Fase 5: copias

1. Copia: guardado verificado, copia aparte del mundo (`.ark` es SQLite) hasta que no cambie mientras se copia, `quick_check`, y `.zip` con suma SHA-256. Sin contraseñas dentro.
2. Restaurar: para el mapa, hace una copia previa, extrae aparte, cambia las carpetas con un renombrado y vuelve a arrancar si estaba encendido. Si algo falla, se queda como estaba.
3. Importar: subir `.zip` o `.ark`, analizar sin tocar nada, elegir mundo y si se traen los INI, y aplicar por el mismo camino que restaurar.
4. Validación: rutas, enlaces, extensiones, número de ficheros, tamaño real extraído y espacio libre.
5. Tareas programadas (sirven para la fase 6) y retención de las copias automáticas; las manuales no se borran solas.
6. Pruebas: ida y vuelta, zip malicioso, mundo dañado, retención; navegador; ASA real.
