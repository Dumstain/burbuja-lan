# Quitar Burbuja

*In English at the end.*

En Windows, la primera vez Burbuja ofrece dejarse en el menú Inicio (la opción viene encendida): es lo que hace que los enlaces de tus amigos
la abran. Si la apagas, tendrás que pegar esos enlaces dentro; la puedes encender después en **Tú**.

Para quitarla: **Tú → Más ajustes → Quitar Burbuja de esta PC**, o desde Aplicaciones instaladas, en Windows, que abre esa misma pregunta. Se va del menú Inicio, si la dejaste ahí, y se lleva el controlador de la
tarjeta, si lo puso Burbuja y ningún otro programa lo usa (para eso pide permiso). Puedes borrar también tu perfil y tus amigos. Borrar a mano
el `Burbuja-LAN.exe` que descargaste no quita nada de eso.

Si no la dejaste en el menú Inicio, ese botón sale cuando quedó algo suyo en Windows, como el controlador. Si no sale, **Borrar mi perfil y mis
amigos** se lleva tus datos. En los dos casos, borra después el archivo que descargaste.

En Linux: `sudo apt remove burbuja-lan`, o `sudo sh /usr/local/share/doc/burbuja-lan/instalar.sh --quitar` si la instalaste desde el `.tar.gz`. Tus
amigos y ajustes quedan en `~/.local/share/burbuja-lan`.

## In English

On Windows, the first time Burbuja offers to stay in the Start menu (the option is on): that's what lets your friends' links open it. If you turn
it off, paste the links inside the app; you can turn it on later from **You**.

To remove it: **You → More settings → Remove Burbuja from this PC**, or Installed apps in Windows, which opens that same question. It leaves the Start menu, if you kept it there, and takes the adapter's
driver with it, if Burbuja installed it and no other program uses it (that needs permission). You can delete your profile and friends too.
Deleting the `Burbuja-LAN.exe` you downloaded by hand removes none of that.

If you didn't keep it in the Start menu, that button shows up when something of Burbuja's is left in Windows, such as the driver. If it doesn't,
**Delete my profile and my friends** takes your data away. Either way, delete the file you downloaded afterwards.

On Linux: `sudo apt remove burbuja-lan`, or `sudo sh /usr/local/share/doc/burbuja-lan/instalar.sh --quitar` if you installed from the `.tar.gz`. Your
friends and settings stay in `~/.local/share/burbuja-lan`.
