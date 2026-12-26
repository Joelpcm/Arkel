# Fase 13: interfaz

1. Historial de memoria, CPU y jugadores: una muestra por minuto con el mapa en marcha, 30 días. `GET /servers/{id}/history?hours=24` la agrupa en unos 240 tramos. Tres gráficas (24 horas, 7 días, 30 días) en «Resumen»: una serie por gráfica y el mismo eje de tiempo.
2. Una ilustración propia por mapa (SVG dibujado aquí, nada del juego) en tarjetas, cabecera y asistente.
3. Ajustes: ayuda en los 184, botón «Solo lo que he cambiado» y mensaje de bienvenida en un cuadro de varias líneas.
4. Pestañas: «Opciones» pasa dentro de «Configuración», y «Tareas» a «Eventos y tareas», con los eventos primero. En el móvil, una lista en vez de la fila.
5. Fechas de eventos con calendario propio, en el idioma del panel.
