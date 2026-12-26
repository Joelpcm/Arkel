# Fase 9: acabado

1. Primer arranque: pantalla de bienvenida que revisa la máquina (Podman, disco, memoria), instala ARK y lleva al asistente del primer servidor.
2. Recuperar el acceso: `arkel reset-password USUARIO` desde la máquina.
3. Página de error propia, política de contenido (CSP) y repaso de cada pantalla en móvil, en los dos idiomas y con tema claro.
4. Instalador `install.sh` sin root: comprueba requisitos, construye las dos imágenes, instala el Quadlet y muestra el código. También actualiza y desinstala (sin borrar datos).
5. Documentación: README (es/en), instalación en Proxmox, uso, seguridad y solución de problemas.
6. Prueba real del instalador en esta máquina, con red `host`.
