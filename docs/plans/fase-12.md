# Fase 12: jugadores

Fallo de partida, comprobado con ASA real: el juego guarda los vetados y la lista blanca en `Binaries/Win64/{BanList,PlayersJoinNoCheckList}.txt`. Esa carpeta se monta en solo lectura, así que responde «Banned» y no guarda nada.

1. Montar esos dos archivos con escritura, uno por servidor. Con ASA real, así los guarda y los respeta.
2. Pestaña «Jugadores»: conectados, historial (primera y última vez, tiempo jugado, visitas) y tres listas: vetados, lista blanca y administradores.
3. Con el mapa en marcha, los cambios van por RCON y los escribe el juego; parado, los escribe el panel. Los administradores (`Saved/AllowedCheaterAccountIDs.txt`) se aplican al reiniciar.
4. Un cambio se puede hacer en un servidor o en todos.
5. No se puede activar «solo lista blanca» sin nadie en la lista.
