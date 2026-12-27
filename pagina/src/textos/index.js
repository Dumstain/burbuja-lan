import es from './es.js';
import en from './en.js';

// La palabrita que empieza una frase baja con la que sigue: «lo abren y entran. Si / no, el mismo enlace…» se leería al revés. Y un número no se separa de lo que cuenta.
const pegar = t => t.replace(/([.:;?!»”] )(\S{1,5}) (?=\S)/g, '$1$2\u00a0').replace(/ (?=\d)/g, '\u00a0');
// El inglés se escribe con ' y " y sale con su apóstrofo y sus comillas; el español ya trae las suyas.
const comillas = t => t.replace(/(^|[\s(])"/g, '$1“').replaceAll('"', '”').replaceAll("'", '’');
// Lo que se va a otro lado (buscadores, la pestaña, el mensaje que se comparte) se queda como está.
const AFUERA = ['descripcion', 'pestana', 'imagen', 'mandarTexto'];
const cuidar = (v, llave) => typeof v === 'string' ? (AFUERA.includes(llave) ? comillas(v) : pegar(comillas(v))) : Array.isArray(v) ? v.map(x => cuidar(x)) : Object.fromEntries(Object.entries(v).map(([k, x]) => [k, cuidar(x, k)]));
export const TEXTOS = { es: { ...cuidar(es), titulo: es.titulo }, en: { ...cuidar(en), titulo: en.titulo } };
export const llenar = (texto, datos) => texto.replace(/\{(\w+)\}/g, (_, k) => datos[k]);
// El español de la página es el de México: ahí el decimal va con punto.
const REGION = { es: 'es-MX', en: 'en-US' };
export const megas = (bytes, idioma) => `${(bytes / 1e6).toLocaleString(REGION[idioma], { maximumFractionDigits: 1 })} MB`;
export const fechaLarga = (fecha, idioma) => new Date(fecha).toLocaleDateString(REGION[idioma], { dateStyle: 'long', timeZone: 'UTC' });
