# Seguridad

## Cómo avisar de una falla

**No abras una incidencia pública.** Usa los avisos privados de GitHub: en este repositorio, pestaña **Security → Report a
vulnerability** ([enlace directo](https://github.com/Dumstain/burbuja-lan/security/advisories/new)). Solo lo ven quienes mantienen
el proyecto. No hay correo para esto.

Ayuda mucho que digas la versión, el sistema, los pasos para repetirlo y qué puede lograr alguien con ello. Antes de adjuntar
registros, quita las direcciones IP, los enlaces de sala y los números de tus amigos. Prueba solo en tus computadoras o con
permiso de sus dueños.

Es un proyecto de una comunidad pequeña: respondemos en cuanto podemos, sin plazos garantizados ni recompensas. Publicamos el
aviso cuando haya una versión corregida, con tu nombre si quieres. Solo se corrige la versión más reciente.

## Qué nos interesa más

- Que alguien que no está en tu sala llegue a tu computadora o averigüe tu IP.
- Que alguien de la sala alcance algo que el Escudo promete cerrar.
- Hacerse pasar por otra persona o entrar a una sala sin permiso.
- Usar al ayudante con permisos para algo que no sea la tarjeta de red.
- Que una cápsula salga de su encierro.
- Que Burbuja se actualice con un programa que no firmó quien la publica.
- Que datos de otra persona cierren la aplicación o abran programas o archivos.

Lo que el diseño ya da por sabido (está en [docs/arquitectura.md](docs/arquitectura.md)): quienes comparten una sala pueden
llegar a ver las IP de los demás, los faros (las computadoras de internet que las presentan) ven direcciones aunque no el contenido, y Burbuja está pensada para jugar con
gente de confianza.

## Comprobar lo que descargas

```
gh attestation verify Burbuja-LAN.exe --repo Dumstain/burbuja-lan
```

Cada versión trae además `SHA256SUMS`. Los ejecutables no llevan firma de código de pago.

Cuando Burbuja se actualiza sola lo comprueba ella: `release.json` tiene que venir firmado (Ed25519) con la llave de quien publica, que no está en GitHub, y el
programa tiene que medir y sumar lo que dice ahí. Solo pasa a una versión mayor. Está en `crates/app/src/novedad`.

## In English

Please do not open a public issue. Report vulnerabilities privately through GitHub: **Security → Report a vulnerability**.
There is no security email. Include version, operating system, steps and impact, and remove IP addresses and room links
from logs. Only the latest release is fixed. No bounty and no guaranteed response time.
