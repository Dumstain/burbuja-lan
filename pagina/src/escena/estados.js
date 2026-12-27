// Los momentos del recorrido: quién está, dónde y con qué luz. Los resortes de la escena hacen el movimiento.
// Los lugares van en radios de la burbuja, desde su centro: así todo se acomoda solo en cualquier pantalla.
import { TAN } from './escena-luz.js';
import { traerFigura } from './figuras.js';
import { suena } from '../cliente/suena.js';

// Los mismos de los videos: Camila, Marisol, Diego, Valentina, Bruno e Inés.
const FIGURAS = { yo: 'tortuga', a: 'margarita', b: 'pez', c: 'mariposa', d: 'rana', f: 'catarina' };
// Quién sale en el momento que sigue: su foto se pide cuando ya llegaron las de hoy.
const SIGUEN = { portada: ['yo'], paso3: ['d', 'f'] };

const arco = (ids, dist, radio) => Object.fromEntries(ids.map((id, i) => {
  const g = Math.PI * (1.06 - 1.12 * i / (ids.length - 1));
  return [id, [Math.cos(g) * dist, Math.sin(g) * dist, radio]];
}));
const SALA = { yo: [0, -.15, .267], a: [-.52, .20, .195], b: [.54, .15, .195], c: [.03, .58, .175] };
const fuera = angosta => angosta
  ? { a: [-1.02, 1.04, .24, 10], b: [.98, 1.12, .24, 10], c: [.04, 1.50, .20, 11] }
  : { a: [-1.52, .40, .20, 10], b: [1.78, -.16, .20, 10], c: [1.36, .66, .17, 11] };
// En ms: lo que tarda el recado en salir de mí y llegar con quien está afuera, lo que tarda alguien en cruzar, lo que hay entre uno y el siguiente y lo que espera para aparecer quien nace afuera.
// Quien ya esperaba a la vista entra más seguido: en el paso 2 los tres están adentro antes de 1.8 s, mientras todavía se lee.
const DURA_RECADO = 800, CRUZA = 620, TURNO = 460, TURNO_SEGUIDO = 220, NACE = 400;
// En ms: cuánto se espera para volver a pedir la foto de alguien que se está viendo y no llegó.
const OTRA_VEZ = 15000;
const DESDE_MI = [['yo', 'a'], ['yo', 'b'], ['yo', 'c']];

const RUEDA = arco(['a', 'd', 'c', 'f', 'b'], .63, .165);

// `dentro` va en el orden en que entran: nadie pasa por encima de quien ya llegó.
// En vertical el texto de la portada va abajo, así que adentro cabemos todos.
const POSES = {
  portada: angosta => angosta
    ? { llena: .94, ola: 1, sobre: -.24, abierta: 1, anillo: 1, dentro: { c: SALA.c, ...SALA }, hilos: DESDE_MI, trafico: .5 }
    : { llena: .955, abierta: 1, anillo: 1, niebla: .56, dentro: { c: [0, .79, .115], a: [-.55, .60, .115], b: [.55, .60, .115] }, hilos: [['a', 'c'], ['c', 'b']], trafico: .5 },
  solo: angosta => ({ llena: angosta ? .74 : .90, sobre: angosta && .60, dentro: { yo: [0, 0, .34] }, fuera: fuera(angosta), hilos: [] }),
  paso1: angosta => ({ llena: angosta ? .74 : .90, sobre: angosta && .60, abierta: 1, anillo: 1, dentro: { yo: [0, -.03, .29] }, fuera: fuera(angosta), hilos: [] }),
  paso2: angosta => ({ llena: angosta ? .84 : .90, sobre: angosta && .54, abierta: 1, anillo: 1, dentro: SALA, hilos: DESDE_MI, trafico: .15, recado: 1 }),
  paso3: angosta => ({ llena: angosta ? .84 : .90, sobre: angosta && .54, abierta: 1, anillo: 1, dentro: SALA, hilos: DESDE_MI, trafico: 1 }),
  cierre: () => ({ llena: .92, abierta: 1, anillo: 1, noche: 1, dentro: { yo: [0, -.17, .25], c: RUEDA.c, a: RUEDA.a, b: RUEDA.b, ...RUEDA }, hilos: [...DESDE_MI, ['yo', 'd'], ['yo', 'f']], trafico: .7 }),
  sola: angosta => ({ llena: angosta ? .94 : .955, ola: angosta, abierta: 1, anillo: 1, niebla: angosta ? 0 : .56, dentro: { c: angosta ? [0, 0, .42] : [0, .70, .17] }, hilos: [] }),
};

// Lo que nadie debe tapar ni quedar tapado, en px: la barra de arriba, la cresta de la ola y un respiro a los lados.
const BARRA = 70, OLA = 44, ORILLAS = 6;
// Lo que separa del vidrio, en radios, a quien espera y a quien ya va a entrar.
const ESPERA = .16, TOCA = .05;
// Lo que la gente se mece alrededor de su lugar, en unidades de la escena.
const MECE = .009;

/**
 * Reparte la pantalla: la burbuja va en el espacio libre entre `arriba` y `abajo` (px) y el horizonte la cruza.
 * `sobre`: cuántos radios se guardan encima de ella, debajo de la barra, para quien espera ahí. Si es negativo, su techo sí puede pasar por
 * detrás de la barra, pero la gente que lleva adentro no. `ola`: el espacio libre termina en la cresta y no donde empieza el texto.
 */
export function encuadre({ ancho, alto, arriba = 0, abajo = alto }, { llena, sobre, ola }) {
  const u = 2 * TAN / alto, libre = abajo - (ola ? OLA : 0) - arriba;
  let r = Math.min(ancho / 2 - 10, libre / 2) * llena, centro = arriba + libre * .5;
  if (sobre) { r = Math.min(r, (abajo - OLA - BARRA) / (2 + sobre)); centro = Math.max(centro, BARRA + r * (1 + sobre)); }
  return { y: (alto / 2 - centro) * u, r: r * u, horizonte: (alto / 2 - arriba - libre * .68) * u, radioAnillo: r * u * 1.32 };
}
/** Quien está afuera cabe entero en la pantalla, debajo de la barra, y a `hueco` radios del vidrio, del lado que le toca. Si no hay lugar, se ve más chico. */
function asomar({ ancho, alto, abajo = alto }, e, [x, y, r, prof], hueco = ESPERA) {
  const u = 2 * TAN / alto, lado = Math.sign(x) || 1, entre = (v, a, b) => Math.min(b, Math.max(a, v));
  for (;; r *= .94) {
    const techo = (TAN - BARRA * u - MECE - e.y) / e.r - r, piso = (TAN - abajo * u - e.y) / e.r + r, orilla = ((ancho / 2 - ORILLAS) * u - MECE) / e.r - r, lejos = 1 + r + hueco;
    let px = entre(Math.abs(x), 0, orilla), py = entre(y, piso, techo);
    if (Math.hypot(px, py) < lejos) px = Math.min(orilla, Math.sqrt(Math.max(lejos ** 2 - py ** 2, 0)));
    if (Math.hypot(px, py) < lejos) py = entre(Math.sign(y) * Math.sqrt(lejos ** 2 - px ** 2), piso, techo);
    if (r < .08 || Math.hypot(px, py) > lejos - .01) return [px * lado, py, r, prof];
  }
}
/** Lugar de la cápsula del juego: dentro de la burbuja, debajo de mí. En px de la pantalla. */
export function sitioCapsula(marco) {
  const e = encuadre(marco, POSES.paso3(esAngosta(marco)));
  return { x: marco.ancho / 2, y: marco.alto / 2 * (1 - (e.y - e.r * .64) / TAN) };
}
const esAngosta = ({ ancho, alto }) => ancho < alto * .85;
const quienes = pose => Object.keys({ ...pose.dentro, ...pose.fuera });
/** Adelanta las fotos de quienes se van a ver, mientras la escena se prepara. `figuras`: las de quien no trae la de siempre. */
export function pedirGente(estado, marco, figuras) { for (const id of quienes(POSES[estado](esAngosta(marco)))) traerFigura({ ...FIGURAS, ...figuras }[id]).catch(() => {}); }

export class Escenario {
  /** `alMandar({ de, a, dura })`: sale un recado de mí hacia quien está afuera; lugares en px de la pantalla. `alJuntar()`: en el paso 3 ya están todos adentro. */
  constructor(escena, { alMandar, alJuntar, figuras } = {}) { Object.assign(this, { escena, alMandar, alJuntar, figuras: { ...FIGURAS, ...figuras } }); this.turnos = []; this.dentro = new Set(); this.retratos = {}; }

  /** Lleva la escena a un momento del recorrido. Si solo cambió el tamaño de la pantalla, reacomoda sin contar nada. */
  ir(estado, marco, noche) {
    const { escena } = this, antes = this.estado, angosta = esAngosta(marco), pose = POSES[estado](angosta);
    const llegar = () => this._acomodar(pose, noche, estado !== antes);
    this.estado = estado; this.marco = marco;
    this._retratar(quienes(pose)).then(() => { if (!escena.quieta) this._retratar(SIGUEN[this.estado] ?? []); });
    if (estado === antes) { if (this.turnos.length) escena.encuadrar(encuadre(marco, this.pose)); else llegar(); return; }
    this.turnos.forEach(clearTimeout); this.turnos = [];
    if (!antes) this._llegada(pose, noche, angosta);
    if (escena.quieta || antes !== 'portada') { llegar(); return; }
    // De la portada se sale reventando: quedo yo solo un momento y luego se abre la mía.
    escena.reventar();
    suena('reventar');
    this._acomodar(POSES.solo(angosta), noche);
    this._luego(estado === 'paso1' ? 1150 : 900, llegar);
  }
  /** Le pone su foto a cada quien; a quien no se ve no se le pide nada. */
  _retratar(ids) {
    return Promise.all(ids.map(id => this.retratos[id] ??= this._foto(id, this.figuras[id])));
  }
  /** La foto que llega cuando ya se cambió por otra no se pone. La que no llegó se vuelve a pedir al rato si esa persona sigue a la vista, o cuando se vuelva a ver. */
  _foto(id, figura) {
    const suya = () => this.figuras[id] === figura;
    return traerFigura(figura).then(foto => { if (suya()) this.escena.foto(id, foto); }, () => {
      if (!suya()) return;
      delete this.retratos[id];
      setTimeout(() => { if (suya() && quienes(POSES[this.estado](esAngosta(this.marco))).includes(id)) this._retratar([id]); }, OTRA_VEZ);
    });
  }
  /** Alguien que ya está a la vista cambia de avatar. */
  cambiarFigura(id, figura) { if (this.figuras[id] === figura) return; this.figuras[id] = figura; this.retratos[id] = this._foto(id, figura); }
  /** Se cumple cuando ya tienen foto todos los que salieron. */
  get retratados() { return Promise.all(Object.values(this.retratos)); }
  _luego(ms, f) { const id = setTimeout(() => { this.turnos = this.turnos.filter(t => t !== id); f(); }, ms); this.turnos.push(id); }

  /** La primera vez, la gente nace fuera de la burbuja para poder entrar flotando. */
  _llegada(pose, noche = pose.noche ?? 0, angosta) {
    const lugares = { ...fuera(angosta), d: [-1.5, 1, .165], f: [1.5, 1, .165] }, e = encuadre(this.marco, pose);
    this.escena.empezar(e, { abierta: pose.abierta ?? 0, niebla: pose.niebla ?? 0, anillo: pose.anillo ?? 0, noche });
    for (const id of Object.keys(FIGURAS)) {
      const [x, y] = id === 'yo' ? [0, -.15] : asomar(this.marco, e, lugares[id]);
      this.escena.poner(id, { x: x * e.r, y: e.y + y * e.r, radio: 0, prof: 9, alfa: 0 });
    }
  }
  _acomodar(pose, noche = pose.noche ?? 0, entrando = false) {
    const { escena } = this, completa = pose;
    // De regreso a la portada en vertical, la burbuja le deja lugar a quien se ve afuera y crece cuando ya entraron todos: si no, los taparía.
    const esperan = entrando && pose.sobre < 0 && !escena.quieta && Object.keys(pose.dentro).some(id => !this.dentro.has(id) && escena.burbujas.get(id).alfa > .05);
    if (esperan) pose = { ...pose, sobre: .6 };
    this.pose = pose;
    escena.encuadrar(encuadre(this.marco, pose));
    if (pose.abierta) { if (!escena.metaAbierta && !escena.quieta) suena('inflar'); escena.abrir(); } else escena.cerrar();
    escena.puente(pose.anillo ?? 0); escena.hora(noche); escena.nublar(pose.niebla ?? 0);
    const lugar = ([x, y, r, prof = 8], cambios) => { const e = encuadre(this.marco, pose); return { x: x * e.r, y: e.y + y * e.r, radio: r * e.r, prof, ...cambios }; };
    // Primero les llega el enlace y luego entran.
    const mando = entrando && pose.recado && this._mandar(lugar(pose.dentro.yo));
    // El juego se abre con todos adentro: quien falte entra de inmediato, sin esperar turno.
    const deprisa = this.estado === 'paso3';
    let turno = 0;
    const quedan = new Set(pose.hilos.map(h => h.join('-')));
    for (const h of escena.hilos.values()) if (!quedan.has(h.desde + '-' + h.hasta)) escena.soltarHilo(h.desde, h.hasta);
    for (const id of new Set([...Object.keys(pose.dentro), ...Object.keys(FIGURAS)])) {
      const meta = pose.dentro[id], hilos = pose.hilos.filter(h => h[1] === id);
      const conectar = () => hilos.forEach(h => escena.hilo(...h, pose.trafico));
      if (!meta) {
        const afuera = pose.fuera?.[id], b = escena.burbujas.get(id);
        const sitio = afuera ? lugar(asomar(this.marco, encuadre(this.marco, pose), afuera)) : { x: b.metaX, y: b.metaY, radio: b.metaR * .5, prof: b.metaProf, alfa: 0 };
        // Quien todavía no se ve aparece ya donde va a esperar, cuando los demás terminaron de pasar: si viajara hasta ahí, se encimaría con ellos.
        const nace = afuera && !escena.quieta && b.alfa < .05;
        if (nace) { Object.assign(b, { x: sitio.x, y: sitio.y, vx: 0, vy: 0 }); this._luego(NACE, () => escena.poner(id, sitio)); }
        escena.poner(id, nace ? { ...sitio, radio: 0, alfa: 0 } : sitio);
        this.dentro.delete(id);
        continue;
      }
      if (escena.quieta || !entrando || id === 'yo' || this.dentro.has(id)) { escena.poner(id, lugar(meta)); conectar(); this.dentro.add(id); continue; }
      // Entra por el lado donde estaba esperando: se acerca, toca la membrana, cruza y se enciende su hilo.
      const espera = deprisa ? -CRUZA : turno * (pose.recado || esperan ? TURNO_SEGUIDO : TURNO) + (mando ? DURA_RECADO - 120 : 0);
      const cruzar = () => { escena.poner(id, lugar(meta)); this.dentro.add(id); if (!deprisa || !turno) suena('entrar', meta[0] * 1.6); };
      if (deprisa) cruzar(); else {
        this._luego(espera, () => {
          const e = encuadre(this.marco, pose), b = escena.burbujas.get(id), x = b.x / e.r, y = (b.y - e.y) / e.r, lejos = Math.hypot(x, y), toca = (1 + meta[2] + TOCA) / lejos;
          // A quien todavía va de salida no se le hace dar la vuelta.
          if (lejos > 1) escena.poner(id, lugar(asomar(this.marco, e, [x * toca, y * toca, meta[2]], TOCA), { aro: 1 }));
        });
        this._luego(espera + CRUZA, cruzar);
      }
      this._luego(espera + CRUZA + 530, conectar);
      turno++;
    }
    if (esperan) this._luego((turno - 1) * TURNO_SEGUIDO + CRUZA + 260, () => this._acomodar(completa, noche));
    if (!deprisa || !entrando) return;
    const juntos = () => { if (!escena.quieta) suena('jugar'); this.alJuntar?.(); };
    // Lo que tardan en llegar a su lugar los que venían tarde.
    if (turno) this._luego(CRUZA, juntos); else juntos();
  }
  /** El recado va de mí a quien está afuera, a la derecha. Si ya no hay nadie afuera a la vista, no sale. */
  _mandar(yo) {
    const { escena } = this, quien = escena.burbujas.get('b');
    if (!this.alMandar || escena.quieta || this.dentro.has('b') || quien.alfa < .4) return false;
    this.alMandar({ de: escena.aPantalla(yo.x, yo.y + yo.radio * .9), a: escena.aPantalla(quien.px, quien.py), dura: DURA_RECADO });
    return true;
  }
}
