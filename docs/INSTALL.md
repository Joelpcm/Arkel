# Instalación

## En Proxmox

Lo recomendado es una máquina virtual con Debian 13:

- **CPU**: tipo `host`, 4 núcleos o más. Con los tipos genéricos faltan instrucciones que el juego puede necesitar.
- **Memoria**: 16 GB para un mapa; suma unos 12 GB por cada mapa más que vaya a estar encendido a la vez. Desactiva el *ballooning*.
- **Disco**: 60 GB o más, mejor en SSD.

También sirve un contenedor LXC sin privilegios, con dos cambios que se hacen en Proxmox con el contenedor apagado:

1. En *Opciones → Características*, activa `nesting` y `keyctl`.
2. En *Recursos → Añadir → Paso de dispositivos*, añade `/dev/net/tun`. Lo usa la red privada de Podman.

El usuario del panel necesita un rango de identificadores que quepa en el contenedor, que solo tiene 65536. Así funciona:

```bash
sudo sed -i '/^ark:/d' /etc/subuid /etc/subgid
echo ark:10000:55000 | sudo tee -a /etc/subuid /etc/subgid
```

## Instalar

Crea un usuario para el panel y **entra directamente con él** (por SSH o consola): `su` no arranca su sesión de systemd.

```bash
sudo apt install git curl podman uidmap passt netavark aardvark-dns dbus-user-session
sudo adduser ark
```

Ya como `ark`:

```bash
git clone https://github.com/Joelpcm/Arkel.git
cd Arkel
./install.sh
```

El instalador pone la última versión publicada en [Releases](https://github.com/Joelpcm/Arkel/releases), aunque la carpeta tenga otra. Nunca usa `sudo`. Comprueba lo que falta y dice qué ejecutar, descarga el panel, construye la imagen con la que se ejecutan los mapas, crea el servicio y muestra la dirección y el código para crear el primer usuario. El panel arranca solo con la máquina si el usuario tiene *linger*; si el instalador no puede activarlo, te da la orden.

| Opción | Para qué |
| --- | --- |
| `--port 9000` | Otro puerto para el panel (8080) |
| `--data /mnt/ark` | Otra carpeta para juego, mundos y copias (`~/arkel-data`) |
| `--backups /mnt/nas` | Otro disco o NAS ya montado, para guardar copias también ahí |
| `--host-network` | Sin red privada, si no puedes tener `/dev/net/tun` |
| `--behind-proxy` | El panel está detrás de un proxy con HTTPS (`--no-proxy` lo deshace) |
| `--no-https` | Sin cifrar, solo si ya lo protege otra cosa como una VPN (`--https` lo deshace) |
| `--uninstall` | Quita el panel; los datos se quedan |
| `--this-version` | Construye e instala lo que tiene la carpeta, sin buscar la última versión publicada. Tarda unos minutos y pide unos 6 GB de disco y 3 GB de memoria |
| `--binary ./arkel` | Igual, con un programa que ya has compilado |

Las opciones se recuerdan al actualizar. Están en `~/.config/arkel/arkel.env`; también puedes cambiarlas ahí y ejecutar `systemctl --user restart arkel`.

### Cómo queda instalado

El panel es un programa de tu usuario, sin root: `~/.local/lib/arkel/arkel`. Lo arranca el servicio `arkel` de tu usuario por medio de `~/.local/bin/arkel`, que también sirve para darle órdenes, como `~/.local/bin/arkel reset-password USUARIO`. Se ejecuta con `podman unshare` porque los archivos del juego son del usuario que hay dentro de los contenedores, y sin más permisos que los de escribir en ellos.

Cada mapa sigue en su propio contenedor. El panel le habla por un puerto de RCON que solo existe dentro de la máquina (`127.0.0.1`).

> **`--host-network`**: los mapas usan la red de la máquina, así que su puerto RCON (27020 y siguientes) queda accesible desde tu red local. Pide contraseña, pero bloquéalo en el cortafuegos.

## Abrir los puertos del juego

Cada servidor usa un puerto **UDP**: 7777 el primero, 7779 el segundo… Está en *Resumen → Cómo entrar*. Para que entre gente de fuera, dirige ese puerto en el router a la máquina. No hace falta abrir nada más.

## Conexión cifrada (HTTPS)

El panel siempre se ve por HTTPS, también en casa: la contraseña y todo lo que haces viajan cifrados. Quien escriba `http://` va solo a `https://`, en el mismo puerto.

**El aviso del navegador.** Arkel crea su propio certificado, que los navegadores no conocen. Cada uno avisa la primera vez: elige *Avanzado* y continúa. Para quitar el aviso, *Ajustes → Conexión segura* tiene un archivo para instalar en tus dispositivos y los pasos de cada uno. Ese archivo solo vale para direcciones de casa, como `192.168.1.5` o `ark.lan`: no sirve para hacerse pasar por otra página.

**Con un certificado de tu dominio** no lo ve nadie. Déjalo en la carpeta `tls` de los datos (`~/arkel-data/tls`), como `own.crt` (el certificado con los que lo acompañan, `fullchain.pem` en Let's Encrypt) y `own.key` (su clave, `privkey.pem`). Arkel lo nota en menos de un minuto, también cuando se renueva.

**Desde la propia máquina**, `http://localhost:8080` sigue funcionando sin cifrar, para programas y túneles SSH.

## Acceso desde fuera

Desde fuera de tu red, lo más sencillo y seguro es una VPN (WireGuard, Tailscale).

Si prefieres un proxy inverso con HTTPS, por ejemplo Caddy:

```text
ark.ejemplo.com {
	reverse_proxy 127.0.0.1:8080
}
```

El proxy debe conservar la cabecera `Host` (Caddy lo hace; en nginx, `proxy_set_header Host $host;` y las cabeceras `Upgrade` y `Connection` para el tiempo real). Después dile al panel que está detrás de un proxy:

```bash
./install.sh --behind-proxy
```

Con eso marca las cookies como seguras y se fía de la dirección de cliente que manda el proxy. Úsalo solo si nadie puede llegar al panel sin pasar por él.

### Solo la página para amigos

Si solo quieres que se vea desde fuera la página de estado, deja pasar sus rutas y nada más:

```text
ark.ejemplo.com {
	@amigos path /status/* /api/v1/status/* /_app/* /icon.svg
	reverse_proxy @amigos 127.0.0.1:8080
	respond 404
}
```

En ese caso no uses `--behind-proxy`: tú sigues entrando por tu red. El enlace que copia el panel lleva la dirección con la que has entrado; cambia esa parte por la de fuera.

## Actualizar

Desde el panel: *Ajustes → Versión → Actualizar Arkel*. También a mano, en la máquina:

```bash
cd Arkel && ./install.sh
```

Las dos formas ponen la última versión publicada en [Releases](https://github.com/Joelpcm/Arkel/releases). Nunca vuelven a una anterior: si la carpeta ya tiene una más nueva, se queda con ella.

De las dos formas:

- Los mapas siguen en marcha. El panel solo se cierra al final, menos de un minuto.
- Antes de cambiar nada se guarda la base de datos en `~/arkel-data/update/previous`. Si la versión nueva no arranca, el instalador vuelve solo a la de antes, con sus datos.
- El programa se descarga ya hecho y se comprueba que ha llegado entero. Solo cuando cambia la imagen de los mapas hay que construirla otra vez, que tarda unos minutos.

**Desde la 0.4 o anterior**, en las que el panel era un contenedor, se actualiza igual y el cambio se hace solo: los datos, la dirección y las opciones son los mismos y los mapas no se cierran. Al terminar borra las imágenes que solo servían para construir el panel.

Cómo funciona: el panel no se cambia a sí mismo mientras está en marcha. El instalador deja dos unidades de systemd de tu usuario, que trabajan en la carpeta que bajaste y con tu acceso a git:

- `arkel-news.timer` mira una vez al día si hay versión nueva y le pasa al panel la lista de novedades. No instala nada.
- `arkel-update.path` espera a que el panel deje una petición en `~/arkel-data/update` y entonces hace lo mismo que las órdenes de arriba. La petición es una palabra: no puede elegir qué se instala, siempre es la última versión publicada del repositorio.

Si mueves o borras la carpeta dejan de funcionar; vuelve a ejecutar el instalador desde la nueva. Si has cambiado algo en ella, el botón no lo pisa: te avisa y no hace nada. Lo que pasó la última vez está en `~/arkel-data/update/log`.

## Copia del propio panel

Las copias de cada mundo se hacen desde la web. Para guardar el panel entero (usuarios, tareas, ajustes), páralo y copia su carpeta sin el juego, que se vuelve a descargar:

```bash
systemctl --user stop arkel
podman unshare tar -C ~/arkel-data -czf ~/arkel.tar.gz --exclude=./server .
systemctl --user start arkel
```

Para el servidor antes desde la web si quieres incluir el mundo tal como está. El archivo contiene la clave que cifra los secretos: guárdalo en un sitio privado.

## Con compose

Para tener también el panel en un contenedor, construido en tu máquina, está `deploy/compose.yaml`. No se actualiza desde la web. Copia `deploy/.env.example` a `deploy/.env` y sigue los pasos del principio del archivo.

## Variables

| Variable | Por defecto | |
| --- | --- | --- |
| `ARKEL_LISTEN` | `0.0.0.0:8080` | Dirección y puerto |
| `ARKEL_DATA_DIR` | `/data` | Carpeta de los datos |
| `ARKEL_HOST_DATA_DIR` | igual | Si el panel está en un contenedor, los mismos datos como los ve Podman |
| `ARKEL_BACKUP_DIR` | | Otro disco o NAS para las copias |
| `ARKEL_PODMAN_SOCKET` | el del usuario | Socket de Podman |
| `ARKEL_IMAGE` | `localhost/arkel-server:latest` | Imagen de los mapas |
| `ARKEL_NETWORK` | `arkel` | Red privada, o `host` |
| `ARKEL_HTTPS` | `true` | Cifrar la conexión con el navegador |
| `ARKEL_SECURE_COOKIES` | `false` | `true` detrás de un proxy con HTTPS que no manda `X-Forwarded-Proto` |
| `ARKEL_TRUST_PROXY` | `false` | Fiarse de `X-Forwarded-For` |
| `ARKEL_LOG` | `info` | Detalle del registro |
