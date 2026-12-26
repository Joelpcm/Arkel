# Fase 15: verificación en dos pasos y restaurar un jugador

1. **Verificación en dos pasos** (TOTP, RFC 6238), que cada usuario activa en *Mi cuenta* con su contraseña y una app del móvil: QR, clave escrita y 10 códigos de recuperación de un solo uso.
   - La clave se guarda cifrada; los códigos, como huella. Un código no vale dos veces.
   - Si se pierde el móvil: código de recuperación, un administrador de usuarios, o `arkel reset-password` en la máquina.
2. **Restaurar un solo jugador o tribu** desde una copia: su archivo `.arkprofile` o `.arktribe`, con copia previa y rearranque como cualquier restauración.
   - El nombre se lee del archivo si se puede; si no, sale el identificador.
   - Lo que el jugador lleva encima, sus dinos y sus construcciones están en el mundo: no vuelven. La interfaz lo dice.
