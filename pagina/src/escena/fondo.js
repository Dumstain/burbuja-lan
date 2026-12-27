// El agua por dentro: luz, burbujas, perlas y peces detrás de las partes del mar. Solo suma encima de los colores de la página.
// Todo se calcula en px desde el principio de `.mar`; el lienzo se mueve con la página y va un poco más alto que la ventana,
// así nada se despega de su sitio aunque el navegador desplace antes de que llegue el cuadro siguiente.
import { LUZ, RED, PASO, VIDRIO, PEZ, PUNTOS, ARO, TEXTOS_MAX, PUNTOS_ORILLA } from './fondo-luz.js';
import { dibujarIconos, traerHoja } from './fondo-figuras.js';
import { Vida } from './fondo-vida.js';
import { Peces } from './fondo-peces.js';
import { compilar, tamano } from './lienzo.js';

/** Cuánto sobra del lienzo arriba y abajo de la ventana, en px. */
export const SOBRA = 120;
const CALIDADES = [{ luz: .5, max: 1.5, peces: 64, burbujas: 1 }, { luz: .4, max: 1.25, peces: 54, burbujas: .8 }, { luz: .3, max: 1, peces: 42, burbujas: .6 }];
const LUCES = 1500, LARGO_LUCES = 7000;   // luces de lo hondo y en cuántos px se reparten
const LUGARES = 340;
const OTRA_VEZ = 15000;   // ms hasta volver a pedir las hojas de los peces que no llegaron

const limita = (v, a, b) => Math.min(b, Math.max(a, v));
const dados = s => () => { s = (s + 0x6d2b79f5) | 0; let t = Math.imul(s ^ (s >>> 15), 1 | s); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };

export class Fondo {
  /** Compila sin congelar la página y devuelve el agua lista, o null si esta computadora no puede con ella. */
  static async encender(lienzo, opciones = {}) {
    const gl = lienzo.getContext('webgl2', { alpha: true, premultipliedAlpha: true, antialias: false, depth: false, powerPreference: 'low-power', failIfMajorPerformanceCaveat: true });
    if (!gl) return null;
    const f = new Fondo(lienzo, gl, opciones);
    await compilar(gl, f.programas);
    f._dibujarRed();
    return f;
  }

  constructor(lienzo, gl, { calidad = 0, semilla = Math.random() * 1e9 } = {}) {
    Object.assign(this, { lienzo, gl, calidad, t: 0, baja: 0, bajaAntes: 0, y0: 0, raton: { x: 0, y: 0, cuando: -9 } });
    this._css = tamano(lienzo);
    const azar = dados(semilla | 0);
    this.vida = new Vida(azar); this.peces = new Peces(azar);
    this._preparar(azar);
  }

  // ---------- Lo que la página le dice ----------
  /** Medidas de `.mar`: ancho, alto, orilla (alturas de la curva), caida, obstaculos, textos y aguas. */
  medir(m) {
    const antes = this.mar?.obstaculos ?? [];
    m.obstaculos.forEach((o, i) => { o.golpes = antes[i]?.golpes ?? []; });
    m.orilla = this._curva(m.alturas);
    this.mar = m; this.mar.vista = { arriba: 0, abajo: 0 };
    // Las perlas en camino siguen a su ventana si cambió de sitio o de tamaño.
    this.vida.perlas = this.vida.perlas.filter(p => {
      const o = m.obstaculos[antes.indexOf(p.o)]; if (!o) return false;
      const piso = p.o.y + p.o.alto;
      p.y += p.y > piso ? o.y + o.alto - piso : o.y - p.o.y;
      p.x = o.x + (p.x - p.o.x) * o.ancho / p.o.ancho; p.o = o;
      return true;
    });
    this._verVentana(); this._repartir();
  }
  /** Cuánto se ha bajado dentro de `.mar`, en px; negativo si todavía no se llega. */
  desplazar(y) { this.baja = y; }
  rafaga(ventana) { this.vida.rafaga(ventana); }
  /** Las gotas de una burbuja de la página que acaba de reventar. */
  salpicar(x, y, r) { this.vida.reventar({ x, y: y + this.baja, r }); }
  mover(x, y) {
    if (!this.mar) return;
    const R = this.raton, my = y + this.baja, dx = x - R.x, dy = my - R.y, seguido = this.t - R.cuando < .2;
    if (seguido) this.vida.empujar(x, my, dx, dy);
    if (seguido && Math.hypot(dx, dy) > 34 && this.t - (R.solto ?? -9) > .3 && my > this.mar.orilla(x)) { R.solto = this.t; this.vida.chiquitas(x, my, 3); }
    Object.assign(R, { x, y: my, cuando: this.t });
    this.peces.raton = { x, y: my };
  }
  /** Revienta la burbuja que esté bajo el dedo y devuelve cómo suena: entre más chica, más agudo y más quedo. En el agua sola salen burbujitas. */
  tocar(x, y) {
    if (!this.mar || y + this.baja < this.mar.orilla(x)) return;
    const r = this.vida.tocar(x, y + this.baja), grande = limita(r / 30, 0, 1);
    if (r) return { nombre: 'reventar', tono: 1.9 - .7 * grande, fuerza: .35 + .45 * grande };
    this.vida.chiquitas(x, y + this.baja, 4);
  }
  bajarCalidad() {
    if (this.calidad === CALIDADES.length - 1) return false;
    this.calidad++; if (this.mar) this._repartir();
    return true;
  }

  // ---------- Movimiento ----------
  paso(dt) {
    if (!this.mar) return;
    dt = Math.min(dt, .05); this.t += dt;
    this._verVentana();
    this.vida.paso(dt);
    // Las hojas de los peces se piden cuando falta ventana y media para la caída.
    const { caida, vista: { arriba, abajo } } = this.mar;
    if (!this.trayendo && caida.y - abajo < (abajo - arriba) * 1.5) this._traerPeces();
    if (this.hojas?.listas) this.peces.paso(dt, this.baja - this.bajaAntes);
    this.asoman = this.peces.visible ? Math.min(1, (this.asoman ?? 0) + dt * 2) : 0;
    this.bajaAntes = this.baja;
    // El que llegó tarde va echando burbujitas.
    const p = this.peces.tarde;
    if (this.peces.visible && (this.resuello = (this.resuello ?? 0) - dt) < 0 && p.x > -80 && p.x < this.mar.ancho + 40) {
      this.resuello = .16 + .22 * Math.abs(Math.sin(this.t * 1.7));
      this.vida.chiquitas(p.x + this.peces.anchoTarde * .42, p.y, 1);
    }
  }
  _verVentana() { const alto = this._css().h - SOBRA * 2; Object.assign(this.mar.vista, { arriba: this.baja, abajo: this.baja + alto }); }
  _repartir() {
    const { ancho, vista: { arriba, abajo } } = this.mar, cal = CALIDADES[this.calidad];
    this.vida.medir(this.mar, Math.round(limita(16 * ancho * (abajo - arriba + 180) / 1296e3, 8, 34) * cal.burbujas * 1.2));
    this.peces.medir(this.mar, ancho < 700 ? Math.min(cal.peces, 46) : cal.peces);
  }
  _curva(h) { const n = h.length - 1; return x => { const k = limita(x / this.mar.ancho, 0, 1) * n, i = Math.min(Math.floor(k), n - 1); return h[i] + (h[i + 1] - h[i]) * (k - i); }; }
  /** Color del agua a una altura, y qué tan clara está. */
  _agua(y) {
    const a = this.mar.aguas; let i = 1;
    while (i < a.length - 1 && a[i].y < y) i++;
    const b = a[i - 1], c = a[i], k = limita((y - b.y) / (c.y - b.y || 1), 0, 1), v = b.color.map((n, j) => n + (c.color[j] - n) * k);
    return [...v, limita((v[1] - .30) / .45, 0, 1)];
  }
  /** Las burbujas y las perlas pasan detrás de los textos a un tercio de su fuerza; en lo hondo, donde la letra es clara, casi se apagan. Cuenta desde su orilla. */
  _trasTexto({ x, y, r }) {
    let lejos = 1;
    for (const [x0, y0, x1, y1] of this.textos) lejos = Math.min(lejos, Math.max(0, Math.hypot(Math.max(x0 - x, x - x1, 0), Math.max(y0 - y, y - y1, 0)) - r) / 60);
    const minimo = y > this.mar.caida.y + this.mar.caida.alto ? .1 : .3;
    return minimo + (1 - minimo) * lejos;
  }

  // ---------- Pintura ----------
  pintar() {
    if (!this.mar) return;
    const gl = this.gl, L = this.lienzo, m = this.mar, cal = CALIDADES[this.calidad], { w, h } = this._css();
    const dpr = Math.min(window.devicePixelRatio || 1, cal.max), W = Math.max(2, Math.round(w * dpr)), H = Math.max(2, Math.round(h * dpr));
    if (L.width !== W || L.height !== H) { L.width = W; L.height = H; }
    this.y0 = Math.round(limita(this.baja - SOBRA, 0, Math.max(0, m.alto - h)) * dpr) / dpr;
    L.style.transform = `translateY(${this.y0}px)`;
    this.w = w; this.h = h; this.dpr = dpr;
    // Lo que de verdad se ve; lo que sobra solo se pinta mientras la página se mueve.
    const { arriba, abajo } = m.vista, corre = this.baja === this.pintada ? 0 : SOBRA; this.pintada = this.baja;
    const y1 = Math.max(arriba - corre, this.y0), y2 = Math.min(abajo + corre, this.y0 + h, m.alto);
    gl.disable(gl.SCISSOR_TEST); gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT);
    if (y2 <= y1) return;
    this.textos = m.textos.filter(t => t[1] < y2 + 60 && t[3] > y1 - 60).slice(0, TEXTOS_MAX);
    const recorta = (H2, k) => gl.scissor(0, Math.floor(H2 - (y2 - this.y0) * k), 1e5, Math.ceil((y2 - y1) * k) + 1);

    gl.enable(gl.SCISSOR_TEST);
    if (y1 < m.caida.y + m.caida.alto) {
      const lw = Math.max(2, Math.round(W * cal.luz)), lh = Math.max(2, Math.round(H * cal.luz));
      if (this.luz?.w !== lw || this.luz?.h !== lh) this._crearLuz(lw, lh);
      gl.disable(gl.BLEND); gl.bindFramebuffer(gl.FRAMEBUFFER, this.luz.marco); gl.viewport(0, 0, lw, lh); recorta(lh, lh / h);
      let p = this._usar(this.pLuz);
      gl.uniform2f(p.u('uRes'), lw, lh); gl.uniform2f(p.u('uCaida'), m.caida.y, m.caida.y + m.caida.alto);
      gl.uniform1fv(p.u('uOrilla[0]'), m.alturas);
      this._leidos(p);
      this._textura(this.tRed, p, 'uRed'); this._lleno();
      gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.viewport(0, 0, W, H); recorta(H, dpr);
      p = this._usar(this.pPaso); gl.uniform2f(p.u('uRes'), W, H); this._textura(this.luz.tex, p, 'uLuz'); this._lleno();
    }
    gl.viewport(0, 0, W, H); recorta(H, dpr);
    gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    if (y2 > m.caida.y + m.caida.alto) {
      const p = this._usar(this.pPuntos);
      gl.uniform2f(p.u('uHondo'), m.caida.y + m.caida.alto, m.alto); this._leidos(p);
      gl.bindVertexArray(this.vaoPuntos); gl.drawArrays(gl.POINTS, 0, LUCES);
    }
    for (const o of m.obstaculos) for (const g of o.golpes) this._aro(o, g);
    // El que llegó tarde va delante de todo, también de sus burbujitas.
    if (this.peces.visible) this._pintarPeces(this.peces.cardumen, this.hojas.pececito, p => [(48 + 54 * p.capa ** 1.6) * p.tam * this.peces.escala, .42 + .58 * p.capa, .55 + .45 * p.capa]);
    this._pintarVidrio();
    if (this.peces.visible) this._pintarPeces([this.peces.tarde], this.hojas.pez, () => [this.peces.anchoTarde, .9, 1]);
  }
  _leidos(p) { const gl = this.gl, n = this.textos.length; gl.uniform1i(p.u('uNTextos'), n); if (n) gl.uniform4fv(p.u('uTextos[0]'), this.textos.flat()); }
  _aro(o, g) {
    const gl = this.gl, p = this._usar(this.pAro);
    gl.uniform4f(p.u('uMarco'), o.x + o.ancho / 2, o.y + o.alto / 2, o.ancho / 2, o.alto / 2); gl.uniform3f(p.u('uGolpe'), o.radio, g.x, g.edad);
    this._lleno(4);
  }
  /** `como` da el ancho del cuadro, qué tan cerca está y su alfa. */
  _pintarPeces(peces, hoja, como) {
    const d = this.datos; let n = 0;
    for (const p of peces) {
      const [ancho, cerca, alfa] = como(p);
      if (p.x < -ancho || p.x > this.mar.ancho + ancho) continue;
      d.set([p.x, p.y, ancho, p.ang + (p.giro ?? 0), p.nado * hoja.cuadros, cerca, 0, 0], n * 12); d.set(this._agua(p.y), n * 12 + 8); d[n * 12 + 11] = alfa * this.asoman; n++;
    }
    this._tanda(this.pPez, n, 4, p => this._hoja(p, hoja));
  }
  _pintarVidrio() {
    const { burbujas, corriente, sueltas, perlas, aros } = this.vida, d = this.datos; let n = 0;
    const pon = (b, r, alfa, eje, aplasta, tipo) => {
      if (n === LUGARES || alfa < .01 || b.y < this.y0 - 40 || b.y > this.y0 + this.h + 40) return;
      d.set([b.x, b.y, r, alfa, eje, aplasta, tipo, ((b.fase ?? 0) * .37) % 1], n * 12); d.set(this._agua(b.y), n * 12 + 8); n++;
    };
    for (const lista of [burbujas, corriente, sueltas]) for (const b of lista) pon(b, b.r, b.alfa * (b.hondo ?? 1) * (b.va === undefined ? this._trasTexto(b) : limita((this._trasTexto(b) - .48) * 5, 0, 1)), 1.57 + Math.sin(this.t * 3 + b.fase) * .5, b.dura ? 0 : Math.min(b.r / 16, 1) * (.07 + .05 * Math.sin(this.t * 5.3 + b.fase)), 0);
    for (const p of perlas) pon(p, p.r * (.4 + .6 * Math.min(p.alfa * 1.3, 1)), p.alfa * this._trasTexto(p), p.eje, p.aplasta, p.tipo);
    for (const a of aros) pon(a, a.r * (1 + a.edad * 2.4), 1 - a.edad / .32, 0, 0, 1);
    this._tanda(this.pVidrio, n, 4, p => { this.gl.uniform1f(p.u('uPx'), this.dpr); this._textura(this.tIconos, p, 'uIconos'); });
  }

  // ---------- Tubería ----------
  _preparar(azar) {
    const gl = this.gl;
    this.programas = [this.pRed, this.pLuz, this.pPaso, this.pVidrio, this.pPez, this.pPuntos, this.pAro] = [RED, LUZ, PASO, VIDRIO, PEZ, PUNTOS, ARO].map(c => this._programa(...c));
    this.vacio = gl.createVertexArray();
    this.datos = new Float32Array(LUGARES * 12);
    [this.vaoTanda, this.bTanda] = this._arreglo(3, 1, this.datos, gl.DYNAMIC_DRAW);
    [this.vaoPuntos] = this._arreglo(1, 0, new Float32Array(LUCES * 4).map((_, i) => azar() * (i % 4 === 1 ? LARGO_LUCES : 1)), gl.STATIC_DRAW);
    this.tIconos = this._deLienzo(dibujarIconos());
  }
  /** `cuantos` atributos de cuatro números cada uno, seguidos. */
  _arreglo(cuantos, divisor, datos, uso) {
    const gl = this.gl, vao = gl.createVertexArray(), b = gl.createBuffer();
    gl.bindVertexArray(vao); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, datos, uso);
    for (let i = 0; i < cuantos; i++) { gl.enableVertexAttribArray(i); gl.vertexAttribPointer(i, 4, gl.FLOAT, false, cuantos * 16, i * 16); gl.vertexAttribDivisor(i, divisor); }
    return [vao, b];
  }
  _tanda(programa, n, vertices, ajustes) {
    const gl = this.gl; if (!n) return;
    ajustes(this._usar(programa));
    gl.bindVertexArray(this.vaoTanda); gl.bindBuffer(gl.ARRAY_BUFFER, this.bTanda); gl.bufferSubData(gl.ARRAY_BUFFER, 0, this.datos, 0, n * 12);
    gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, vertices, n);
  }
  _programa(vs, fs) {
    const gl = this.gl, p = gl.createProgram(), sitios = new Map();
    return { p, vs, fs, u: n => { if (!sitios.has(n)) sitios.set(n, gl.getUniformLocation(p, n)); return sitios.get(n); } };
  }
  _usar(p) {
    const gl = this.gl; gl.useProgram(p.p);
    gl.uniform2f(p.u('uCss'), this.w, this.h); gl.uniform1f(p.u('uY0'), this.y0); gl.uniform1f(p.u('uT'), this.t); gl.uniform1f(p.u('uPx'), this.dpr);
    return p;
  }
  _lleno(vertices = 3) { const gl = this.gl; gl.bindVertexArray(this.vacio); gl.drawArrays(gl.TRIANGLE_STRIP, 0, vertices); }
  _textura(t, p, nombre) { const gl = this.gl; gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, t); gl.uniform1i(p.u(nombre), 0); }
  _filtros(chica, orilla, tipo = this.gl.TEXTURE_2D) {
    const gl = this.gl;
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, chica], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, orilla], [gl.TEXTURE_WRAP_T, orilla]]) gl.texParameteri(tipo, k, v);
  }
  _deLienzo(c) {
    const gl = this.gl, t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, c);
    gl.generateMipmap(gl.TEXTURE_2D); this._filtros(gl.LINEAR_MIPMAP_LINEAR, gl.CLAMP_TO_EDGE);
    return t;
  }
  /** Una textura por hoja, con un cuadro en cada capa: así ninguno se mezcla con su vecino al achicarse. Suben de uno en uno para no detener la página. */
  async _traerPeces() {
    const gl = this.gl, hojas = this.hojas ??= {}; this.trayendo = true;
    try {
      await Promise.all(['pez', 'pececito'].filter(nombre => !hojas[nombre]).map(async nombre => {
        const h = {}, usar = () => gl.bindTexture(gl.TEXTURE_2D_ARRAY, h.t);
        await traerHoja(nombre, ({ cuadros, ancho, alto }) => {
          Object.assign(h, { t: gl.createTexture(), cuadros, forma: alto / ancho }); usar();
          gl.texStorage3D(gl.TEXTURE_2D_ARRAY, Math.floor(Math.log2(ancho)) + 1, gl.RGBA8, ancho, alto, cuadros);
          this._filtros(gl.LINEAR_MIPMAP_LINEAR, gl.CLAMP_TO_EDGE, gl.TEXTURE_2D_ARRAY);
        }, (cuadro, i) => { usar(); gl.texSubImage3D(gl.TEXTURE_2D_ARRAY, 0, 0, 0, i, cuadro.width, cuadro.height, 1, gl.RGBA, gl.UNSIGNED_BYTE, cuadro); });
        usar(); gl.generateMipmap(gl.TEXTURE_2D_ARRAY); hojas[nombre] = h;
      }));
      hojas.listas = true;
    } catch {
      // Sin red el agua sigue, sin peces, y al rato se vuelve a intentar.
      setTimeout(() => { this.trayendo = false; }, OTRA_VEZ);
    }
  }
  _hoja(p, { t, cuadros, forma }) { const gl = this.gl; gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D_ARRAY, t); gl.uniform1i(p.u('uHoja'), 0); gl.uniform1f(p.u('uCuadros'), cuadros); gl.uniform1f(p.u('uForma'), forma); }
  _enTextura(tex) {
    const gl = this.gl, marco = gl.createFramebuffer(); gl.bindFramebuffer(gl.FRAMEBUFFER, marco);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    return marco;
  }
  _dibujarRed() {
    const gl = this.gl, tex = this.tRed = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texStorage2D(gl.TEXTURE_2D, 10, gl.R8, 512, 512); this._filtros(gl.LINEAR_MIPMAP_LINEAR, gl.REPEAT);
    const marco = this._enTextura(tex); gl.viewport(0, 0, 512, 512); gl.useProgram(this.pRed.p); this._lleno();
    gl.generateMipmap(gl.TEXTURE_2D); gl.deleteFramebuffer(marco);
  }
  _crearLuz(w, h) {
    const gl = this.gl; if (this.luz) { gl.deleteTexture(this.luz.tex); gl.deleteFramebuffer(this.luz.marco); }
    const tex = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, w, h); this._filtros(gl.LINEAR, gl.CLAMP_TO_EDGE);
    this.luz = { tex, marco: this._enTextura(tex), w, h };
  }
}
export { PUNTOS_ORILLA };
