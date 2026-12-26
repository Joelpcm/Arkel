# Fases 16 a 18: editores como los del Ark Server Manager

El usuario quiere poder cambiar todo lo que cambiaba en ARK: Survival Evolved, sin escribir líneas a mano.

**De dónde salen las listas.** El panel lee el índice de los paquetes del juego instalado (`.utoc`) y de los mods de cada servidor. Así aparecen siempre los engramas, objetos, criaturas, cajas y zonas de la versión que hay, también los de los mods. Los nombres se sacan del nombre interno, y se mejoran con las listas de `src/names/`.

**Cómo se guarda.** Las listas son claves repetidas de `Game.ini`. El servidor las trata como texto y comprueba que estén bien formadas; la interfaz las entiende y conserva los campos que no conoce. Lo escrito a mano o traído de otro panel se ve y se edita igual.

- **Fase 16**: engramas; criaturas (aparición, sustituir, domar, daño y resistencia); objetos (recolección, pila, receta); niveles y experiencia; valores iniciales y topes de objetos en la tabla de puntos.
- **Fase 17**: contenido de las cajas de suministros y criaturas de cada zona.
- **Fase 18**: eventos de temporada (mods oficiales con fechas) y registro de tribus.

No hay valores por defecto que enseñar: los archivos del juego que los tienen están comprimidos. Un campo vacío significa «como en el juego».
