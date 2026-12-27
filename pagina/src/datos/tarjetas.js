// La imagen que se ve al mandar un enlace. El nombre del archivo publicado lleva una huella de su contenido: si la imagen cambia, cambia el nombre,
// y WhatsApp, que guarda la que ya bajó, pide la nueva.
const TARJETAS = import.meta.glob('../compartir/*.jpg', { eager: true, import: 'default' });
/** `clase`: portada, u o a. */
export const tarjeta = (clase, idioma) => TARJETAS[`../compartir/${clase}-${idioma}.jpg`].src;
