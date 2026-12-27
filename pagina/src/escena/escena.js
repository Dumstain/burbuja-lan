// La escena viva: acomoda las burbujas, las mueve y las pinta. Adaptada de web/escena.js para la página:
// la membrana cambia de tamaño y de lugar, revienta en gotas, y la cámara se acomoda a pantallas verticales.
import { TAN, MAX_ESFERAS, MAX_ANILLOS, VERTICE_LLENO, FRAG_MUNDO, FRAG_PASO, VERTICE_ESFERA, FRAG_ESFERA, VERTICE_HILO, FRAG_HILO, VERTICE_GOTA, FRAG_GOTA } from './escena-luz.js';
import { compilar, tamano } from './lienzo.js';

const CALIDADES = [{ fondo: .75, max: 1.5 }, { fondo: .5, max: 1.25 }, { fondo: .4, max: 1 }, { fondo: .3, max: .8 }];
const ALTURA = 0.36;                   // ojos casi al ras del agua
const PROF_MEMBRANA = 8.2;
const DURA_ROTURA = .34;
const CENTRO = 'yo';

const mezcla = (a, b, t) => a + (b - a) * t;
const limita = (v, a, b) => Math.min(b, Math.max(a, v));
const suave = t => { t = limita(t, 0, 1); return t * t * (3 - 2 * t); };
const hacia = (v, meta, vel, dt) => mezcla(v, meta, 1 - Math.exp(-vel * dt));
const azar = (a, b) => a + Math.random() * (b - a);

export class Escena {
  /** Compila sin congelar la página y devuelve la escena lista, o null si esta computadora no puede con ella. */
  static async encender(lienzo, opciones = {}) {
    const gl = lienzo.getContext('webgl2', { alpha: false, antialias: false, depth: false, powerPreference: 'low-power', failIfMajorPerformanceCaveat: true });
    if (!gl) return null;
    const e = new Escena(lienzo, gl, opciones);
    await compilar(gl, e.programas);
    return e;
  }

  constructor(lienzo, gl, { calidad = 1, quieta = false } = {}) {
    this.lienzo = lienzo; this.gl = gl; this._css = tamano(lienzo);
    this.calidad = calidad; this.quieta = quieta;
    this.t = 0; this.noche = 0; this.metaNoche = 0;
    this.anillo = 0; this.metaAnillo = 0;
    this.niebla = 0; this.metaNiebla = 0;
    this.abierta = 0; this.metaAbierta = 0; this.velAbierta = 0;
    this.membrana = { y: .02, r: .292, vr: 0, metaY: .02, metaR: .292 };
    this.camara = { inclina: .118, radioAnillo: .4, metaInclina: .118, metaRadioAnillo: .4 };
    this.rotura = null;
    this.golpes = []; this.salpica = { fuerza: 0, edad: 9 };
    this.gotas = []; this.anillos = [];
    this.raton = { x: 0, y: 0, sx: 0, sy: 0, dentro: false };
    this.burbujas = new Map();
    this.hilos = new Map();
    this._preparar();
  }

  // ---------- Lo que la página le pide ----------
  poner(id, d) {
    let b = this.burbujas.get(id);
    if (!b) {
      b = { id, x: d.x, y: d.y, px: d.x, py: d.y, vx: 0, vy: 0, prof: d.prof, r: 0, vr: 0, alfa: 0, aro: [.35, .88, 1], aroF: 0, metaAro: 0, fase: Math.random() * 50, foto: null, revela: 0, tinte: [.8, .93, .97], estira: [0, 0], golpes: [] };
      this.burbujas.set(id, b);
    }
    if (id === CENTRO && b.alfa < .02) Object.assign(b, { x: d.x, y: d.y, vx: 0, vy: 0 });
    Object.assign(b, { metaX: d.x, metaY: d.y, metaR: d.radio, metaProf: d.prof, metaAlfa: d.alfa ?? 1, metaAro: d.aro ?? 0 });
    if (this.quieta) Object.assign(b, { x: d.x, y: d.y, px: d.x, py: d.y, r: b.metaR, alfa: b.metaAlfa, prof: b.metaProf, aroF: b.metaAro, vx: 0, vy: 0 });
  }
  /** Foto cuadrada de una burbuja. Hasta que llega, la burbuja es de puro vidrio; luego se aclara adentro. */
  foto(id, imagen) {
    const b = this.burbujas.get(id), gl = this.gl, lado = imagen.width, L = 8;
    if (!b || gl.isContextLost()) return;
    // Su color, para el reflejo en el agua.
    const x = Object.assign(document.createElement('canvas'), { width: L, height: L }).getContext('2d', { willReadFrequently: true });
    x.drawImage(imagen, lado / 4, lado / 4, lado / 2, lado / 2, 0, 0, L, L);
    const px = x.getImageData(0, 0, L, L).data, suma = [0, 0, 0];
    for (let i = 0; i < px.length; i += 4) for (let k = 0; k < 3; k++) suma[k] += px[i + k];
    b.tinte = suma.map(v => v / (L * L * 255));
    if (this.quieta) b.revela = 1;
    gl.deleteTexture(b.foto);
    b.foto = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, b.foto);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, imagen);
    gl.generateMipmap(gl.TEXTURE_2D);
    this._textura(gl.LINEAR_MIPMAP_LINEAR, gl.CLAMP_TO_EDGE);
  }
  /** Lugar y tamaño de la membrana, y hacia dónde mira la cámara. */
  encuadrar({ y, r, horizonte, radioAnillo }) {
    const m = this.membrana, c = this.camara;
    Object.assign(m, { metaY: y, metaR: r });
    Object.assign(c, { metaInclina: -horizonte, metaRadioAnillo: radioAnillo });
    if (this.quieta || !this.t) Object.assign(c, { inclina: c.metaInclina, radioAnillo });
    if (this.quieta || this.abierta < .02) Object.assign(m, { y, r, vr: 0 });
  }
  abrir() {
    if (this.metaAbierta) return;
    if (this.rotura) this._terminarRotura();
    this.metaAbierta = 1; this.salpica = { fuerza: 1, edad: 0 };
    Object.assign(this.membrana, { y: this.membrana.metaY, r: this.membrana.metaR });
    if (this.quieta) this.abierta = 1;
  }
  /** El primer cuadro: la burbuja ya casi inflada para coincidir con la imagen fija, y desde ahí termina de crecer. */
  empezar(marco, { abierta, niebla, noche, anillo }) {
    this.encuadrar(marco);
    Object.assign(this, { abierta: abierta * .92, metaAbierta: abierta, niebla, noche, anillo, salpica: { fuerza: .5, edad: 0 } });
  }
  bajarCalidad() { if (this.calidad === CALIDADES.length - 1) return false; this.calidad++; return true; }
  cerrar() { this.metaAbierta = 0; if (this.quieta) this.abierta = 0; }
  puente(v) { this.metaAnillo = v; if (this.quieta) this.anillo = v; }
  hora(v) { this.metaNoche = v; if (this.quieta) this.noche = v; }
  nublar(v) { this.metaNiebla = v; if (this.quieta) this.niebla = v; }
  /** Hilo de luz entre dos burbujas; tráfico de 0 a 1. */
  hilo(desde, hasta, trafico) {
    const id = desde + '-' + hasta, h = this.hilos.get(id) || { desde, hasta, fuerza: 0, trafico: 0 };
    Object.assign(h, { metaF: 1, metaT: trafico });
    if (this.quieta) Object.assign(h, { fuerza: 1, trafico });
    this.hilos.set(id, h);
  }
  soltarHilo(desde, hasta) { const h = this.hilos.get(desde + '-' + hasta); if (h) { h.metaF = 0; if (this.quieta) h.fuerza = 0; } }
  /** Golpe en la membrana, desde la dirección (x, y) de la pantalla. */
  golpear(x, y, en = this) {
    const l = Math.hypot(x, y) || 1, m = Math.hypot(1, .35);
    en.golpes.unshift({ d: [x / l / m, y / l / m, -.35 / m], edad: 0 }); en.golpes.length = Math.min(en.golpes.length, 4);
  }
  /** Revienta: el agujero crece desde un punto y la piel se vuelve gotas que caen al mar. */
  reventar() {
    if (this.abierta < .1 || this.rotura) return;
    const cam = this._camara(), { y, r } = this.membrana, [cx, cy, cz, R] = this._mundo(cam, 0, y, PROF_MEMBRANA, r * this.abierta);
    const n = Math.hypot(.5, .72, .48), d0 = [-.5 / n, .72 / n, -.48 / n];
    this.rotura = { d: d0, edad: 0 }; this.metaAbierta = 0;
    for (let i = 0; i < 150; i++) {
      const h = azar(-1, 1), a = azar(0, Math.PI * 2), s = Math.sqrt(1 - h * h), d = [Math.cos(a) * s, h, Math.sin(a) * s];
      if (cy + h * R < .06) continue;
      const cos = d[0] * d0[0] + d[1] * d0[1] + d[2] * d0[2], huye = azar(.3, 1.5), sale = azar(.1, .9);
      this.gotas.push({
        p: [cx + d[0] * R, cy + h * R, cz + d[2] * R], v: d.map((v, k) => (v * cos - d0[k]) * huye + v * sale),
        r: R * (.006 + .020 * Math.random() ** 3), espera: Math.acos(limita(cos, -1, 1)) / 3.9 * DURA_ROTURA, edad: 0,
      });
    }
  }
  mover(xpx, ypx) {
    const { w, h } = this._css(), R = this.raton, antes = { x: R.x, y: R.y }, estaba = R.dentro;
    R.x = (xpx * 2 - w) / h; R.y = (h - ypx * 2) / h;
    const x = R.x * TAN, y = R.y * TAN, dx = limita((R.x - antes.x) * TAN, -.03, .03), dy = limita((R.y - antes.y) * TAN, -.03, .03);
    for (const b of this.burbujas.values()) {
      const cerca = 1 - Math.hypot(x - b.px, y - b.py) / (b.r * 1.6 || 1);
      if (cerca > 0) { b.vx += dx * cerca * 16; b.vy += dy * cerca * 16; }
    }
    const cy = this.membrana.y;
    R.dentro = Math.hypot(x, y - cy) < this.membrana.r;
    if (this.abierta > .9 && !this.rotura && R.dentro !== estaba && (this.golpes[0]?.edad ?? 9) > .35) this.golpear(x, y - cy);
  }
  /** Un toque. Si le dio a una burbuja, devuelve cómo suena. */
  tocar(xpx, ypx) {
    const { w, h } = this._css(), x = (xpx * 2 - w) / h * TAN, y = (h - ypx * 2) / h * TAN;
    for (const b of this.burbujas.values()) {
      const dx = b.px - x, dy = b.py - y, d = Math.hypot(dx, dy);
      if (b.metaAlfa && d < b.r) { this.golpear(-dx, -dy, b); b.vx += dx / (d || 1) * .5; b.vy += dy / (d || 1) * .5; return { nombre: 'gota' }; }
    }
    if (this.abierta > .9 && Math.hypot(x, y - this.membrana.y) < this.membrana.r) { this.golpear(x, y - this.membrana.y); return { nombre: 'gota' }; }
  }

  // ---------- Movimiento ----------
  paso(dt) {
    dt = Math.min(dt, .05); this.t += dt;
    const R = this.raton; R.sx = hacia(R.sx, R.x, 2.2, dt); R.sy = hacia(R.sy, R.y, 2.2, dt);
    this.noche = hacia(this.noche, this.metaNoche, 1.1, dt);
    this.anillo = hacia(this.anillo, this.metaAnillo, 1.7, dt);
    this.niebla = hacia(this.niebla, this.metaNiebla, 3, dt);
    const c = this.camara, m = this.membrana;
    c.inclina = hacia(c.inclina, c.metaInclina, 2.4, dt); c.radioAnillo = hacia(c.radioAnillo, c.metaRadioAnillo, 2.4, dt);
    m.y = hacia(m.y, m.metaY, 3, dt);
    m.vr += ((m.metaR - m.r) * 26 - m.vr * 7) * dt; m.r += m.vr * dt;
    if (this.rotura) {
      this.rotura.edad += dt;
      if (this.rotura.edad > DURA_ROTURA) this._terminarRotura();
    } else {
      // Inflar: un resorte con poco rebote, como una burbuja de verdad.
      const k = this.metaAbierta ? 34 : 60, am = this.metaAbierta ? 7.6 : 14;
      this.velAbierta += ((this.metaAbierta - this.abierta) * k - this.velAbierta * am) * dt;
      this.abierta = Math.max(0, this.abierta + this.velAbierta * dt);
    }
    this.salpica.edad += dt;
    for (const g of this.golpes) g.edad += dt;
    for (const b of this.burbujas.values()) this._moverBurbuja(b, dt);
    for (const [id, h] of this.hilos) { h.fuerza = hacia(h.fuerza, h.metaF, 3, dt); h.trafico = hacia(h.trafico, h.metaT, 3, dt); if (!h.metaF && h.fuerza < .01) this.hilos.delete(id); }
    this._moverGotas(dt);
  }
  _moverBurbuja(b, dt) {
    const f = b.fase, t = this.t, R = this.raton;
    const ox = Math.sin(t * .43 + f) * .0052 + Math.sin(t * .81 + f * 2.3) * .0020, oy = Math.sin(t * .57 + f * 1.7) * .0068 + Math.sin(t * 1.07 + f) * .0022;
    b.vx += ((b.metaX - b.x) * 26 - b.vx * 8.6) * dt; b.vy += ((b.metaY - b.y) * 26 - b.vy * 8.6) * dt;
    b.x += b.vx * dt; b.y += b.vy * dt;
    b.px = b.x + ox - R.sx * .0035 * (12 / b.prof); b.py = b.y + oy - R.sy * .0025 * (12 / b.prof);
    b.vr += ((b.metaR - b.r) * 90 - b.vr * 13) * dt; b.r = Math.max(0, b.r + b.vr * dt);
    b.alfa = hacia(b.alfa, b.metaAlfa, 4, dt); b.prof = hacia(b.prof, b.metaProf, 2.4, dt); b.aroF = hacia(b.aroF, b.metaAro, 5, dt);
    if (b.foto) b.revela = hacia(b.revela, 1, 6, dt);
    b.estira[0] = hacia(b.estira[0], limita(b.vx * .4, -.09, .09), 10, dt); b.estira[1] = hacia(b.estira[1], limita(b.vy * .4, -.09, .09), 10, dt);
    for (const g of b.golpes) g.edad += dt;
    // Quien cruza la membrana la hace ondular desde su lado.
    if (b.id === CENTRO || this.abierta < .85 || this.rotura) { b.dentro = undefined; return; }
    const dx = b.x, dy = b.y - this.membrana.y, dentro = Math.hypot(dx, dy) < this.membrana.r;
    if (b.dentro !== undefined && dentro !== b.dentro) { this.golpear(dx, dy); this.golpear(-dx, -dy, b); }
    b.dentro = dentro;
  }
  _moverGotas(dt) {
    for (const a of this.anillos) a.edad += dt;
    this.anillos = this.anillos.filter(a => a.edad < 2.6);
    const nuevas = [];
    for (const g of this.gotas) {
      if ((g.espera -= dt) > 0) continue;
      g.edad += dt; g.v[1] -= 4.6 * dt;
      for (let k = 0; k < 3; k++) { g.v[k] *= 1 - .5 * dt; g.p[k] += g.v[k] * dt; }
      if (g.p[1] > 0 || g.v[1] > 0) continue;
      g.muerta = true;
      if (g.chispa) continue;
      this.anillos.unshift({ x: g.p[0], z: g.p[2], fuerza: Math.min(.9, g.r * 11), edad: 0 });
      for (let i = 0; i < 2; i++) nuevas.push({ p: [g.p[0], .01, g.p[2]], v: [azar(-.35, .35), azar(.6, 1.3), azar(-.3, .3)], r: g.r * .38, espera: 0, edad: 0, chispa: true });
    }
    this.anillos.length = Math.min(this.anillos.length, MAX_ANILLOS);
    this.gotas = this.gotas.filter(g => !g.muerta && g.edad < 4).concat(nuevas);
  }
  _terminarRotura() { this.rotura = null; this.abierta = 0; this.velAbierta = 0; }

  // ---------- Pintura ----------
  /** De la escena a la pantalla, en px. */
  aPantalla(x, y) { const { w, h } = this._css(); return { x: (x / TAN * h + w) / 2, y: (h - y / TAN * h) / 2 }; }
  _camara() {
    const R = this.raton, g = this.quieta ? 0 : 1;
    const gy = R.sx * .006 * g, gi = Math.atan(this.camara.inclina) + R.sy * .004 * g;
    const cy = Math.cos(gy), sy = Math.sin(gy), cp = Math.cos(gi), sp = Math.sin(gi);
    const der = [cy, 0, -sy], fre = [sy * cp, sp, cy * cp], arr = [-sy * sp, cp, -cy * sp];
    return { pos: [R.sx * .05 * g, ALTURA, 0], der, arr, fre, base: new Float32Array([...der, ...arr, ...fre]) };
  }
  _mundo(cam, x, y, prof, r) {
    const p = [0, 1, 2].map(i => cam.pos[i] + (cam.der[i] * x + cam.arr[i] * y + cam.fre[i]) * prof);
    return [...p, r * prof];
  }
  pintar() {
    const gl = this.gl, { w, h } = this._css(), cal = CALIDADES[this.calidad];
    const dpr = Math.min(window.devicePixelRatio || 1, cal.max);
    const W = Math.max(2, Math.round(w * dpr)), H = Math.max(2, Math.round(h * dpr));
    if (this.lienzo.width !== W || this.lienzo.height !== H) { this.lienzo.width = W; this.lienzo.height = H; }
    const fw = Math.max(2, Math.round(W * cal.fondo)), fh = Math.max(2, Math.round(H * cal.fondo));
    if (this.fondo?.w !== fw || this.fondo?.h !== fh) this._crearFondo(fw, fh);
    const cam = this._camara();
    const lista = [...this.burbujas.values()].filter(b => b.alfa > .01 && b.r > .001).sort((a, b) => b.prof - a.prof);
    for (const b of lista) b.mundo = this._mundo(cam, b.px, b.py, b.prof, b.r);
    const m = this.membrana, hay = this.abierta > .02;
    // De cerca, una esfera se ve más ancha que su radio: se corrige para que su silueta mida justo lo pedido.
    const silueta = Math.max(m.r * this.abierta, .0001), mundoM = this._mundo(cam, 0, m.y, PROF_MEMBRANA, silueta / Math.hypot(1, silueta));

    // 1. El mundo, en un lienzo más chico.
    gl.disable(gl.BLEND);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.fondo.marco); gl.viewport(0, 0, fw, fh);
    let p = this._usar(this.pMundo);
    this._comunes(p, cam, fw, fh);
    const esf = new Float32Array(MAX_ESFERAS * 4), tin = new Float32Array(MAX_ESFERAS * 4); let n = 0;
    if (hay && !this.rotura) { esf.set(mundoM, 0); tin.set([1, 1, 1, 0], 0); n = 1; }
    for (const b of lista.slice(0, MAX_ESFERAS - n)) { esf.set(b.mundo, n * 4); tin.set([...b.tinte, b.alfa], n * 4); n++; }
    gl.uniform4fv(p.u('uEsf[0]'), esf); gl.uniform4fv(p.u('uTinte[0]'), tin); gl.uniform1i(p.u('uN'), n);
    const yo = this.burbujas.get(CENTRO), base = !hay && yo?.mundo || mundoM;
    gl.uniform4f(p.u('uOnda'), base[0], base[2], this.salpica.fuerza, Math.min(this.salpica.edad, 9));
    const an = new Float32Array(MAX_ANILLOS * 4); this.anillos.forEach((a, i) => an.set([a.x, a.z, a.fuerza, a.edad], i * 4));
    gl.uniform4fv(p.u('uGotas[0]'), an); gl.uniform1i(p.u('uNGotas'), this.anillos.length);
    this._lleno();
    gl.bindTexture(gl.TEXTURE_2D, this.fondo.tex); gl.generateMipmap(gl.TEXTURE_2D);

    // 2. A la pantalla.
    gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.viewport(0, 0, W, H);
    p = this._usar(this.pPaso);
    this._fondoEn(p); gl.uniform2f(p.u('uRes'), W, H); gl.uniform1f(p.u('uT'), this.t);
    this._lleno();
    gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);

    // 3. Burbujas de atrás, membrana, hilos, burbujas de adelante y gotas.
    const corte = PROF_MEMBRANA + 1.2;
    for (const b of lista) if (b.prof >= corte) this._esfera(cam, W, H, b);
    if (hay) this._pintarMembrana(cam, W, H, mundoM);
    this._hilos(W, H);
    for (const b of lista) if (b.prof < corte) this._esfera(cam, W, H, b);
    this._pintarGotas(cam, W, H);
  }
  _comunes(p, cam, W, H) {
    const gl = this.gl;
    gl.uniform2f(p.u('uRes'), W, H); gl.uniform1f(p.u('uT'), this.t); gl.uniform1f(p.u('uNoche'), this.noche);
    gl.uniform3fv(p.u('uCam'), cam.pos); gl.uniformMatrix3fv(p.u('uBase'), false, cam.base);
    gl.uniform1f(p.u('uAnillo'), this.anillo); gl.uniform1f(p.u('uRadioAnillo'), this.camara.radioAnillo);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, this.tRuido); gl.uniform1i(p.u('uRuido'), 0);
  }
  _fondoEn(p) { const gl = this.gl; gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, this.fondo.tex); gl.uniform1i(p.u('uMundo'), 1); }
  _caja(p, W, H, x, y, r, margen) { const asp = W / H; this.gl.uniform4f(p.u('uCaja'), x / TAN / asp, y / TAN, r * margen / TAN / asp, r * margen / TAN); }
  _golpesA(p, golpes) { const v = new Float32Array(16).fill(-1); golpes.forEach((g, i) => v.set([...g.d, g.edad], i * 4)); this.gl.uniform4fv(p.u('uOndas[0]'), v); }
  _vidrio(cam, W, H, mundo, modo, foto, revela = 0) {
    const gl = this.gl, p = this._usar(this.pEsfera);
    this._comunes(p, cam, W, H); this._fondoEn(p);
    gl.activeTexture(gl.TEXTURE2); gl.bindTexture(gl.TEXTURE_2D, foto || this.tRuido); gl.uniform1i(p.u('uFoto'), 2);
    gl.uniform4fv(p.u('uP'), mundo); gl.uniform1i(p.u('uModo'), modo); gl.uniform1f(p.u('uHayFoto'), revela); gl.uniform1f(p.u('uBrillo'), 1);
    return p;
  }
  _esfera(cam, W, H, b) {
    const gl = this.gl, p = this._vidrio(cam, W, H, b.mundo, 0, b.foto, b.revela);
    this._caja(p, W, H, b.px, b.py, b.r, 1.5);
    // Estirar en la dirección del movimiento sin cambiar de volumen.
    const [ex, ey] = b.estira, e = Math.hypot(ex, ey), a = 1 / (1 + e), c = 1 + e * .5, ux = e > 1e-4 ? ex / e : 1, uy = e > 1e-4 ? ey / e : 0;
    const eje = [0, 1, 2].map(i => cam.der[i] * ux + cam.arr[i] * uy), m = [];
    for (let co = 0; co < 3; co++) for (let fi = 0; fi < 3; fi++) m.push((fi === co ? c : 0) + (a - c) * eje[fi] * eje[co]);
    gl.uniformMatrix3fv(p.u('uDef'), false, new Float32Array(m));
    gl.uniform1f(p.u('uAlfa'), b.alfa); gl.uniform3fv(p.u('uAro'), b.aro); gl.uniform1f(p.u('uAroFuerza'), b.aroF);
    gl.uniform2f(p.u('uMirada'), this.raton.sx, this.raton.sy);
    this._golpesA(p, b.golpes); this._lleno();
  }
  _pintarMembrana(cam, W, H, mundo) {
    const gl = this.gl, m = this.membrana, p = this._vidrio(cam, W, H, mundo, 1), rota = this.rotura;
    this._caja(p, W, H, 0, m.y, m.r * this.abierta, 1.14);
    const v = limita((this.velAbierta + m.vr * 3) * .018, -.05, .05), res = this.quieta ? 0 : Math.sin(this.t * .9) * .0045;
    gl.uniformMatrix3fv(p.u('uDef'), false, new Float32Array([1 / (1 + v + res), 0, 0, 0, 1 / (1 - v - res), 0, 0, 0, 1]));
    gl.uniform1f(p.u('uAlfa'), suave(this.abierta * 3)); gl.uniform1f(p.u('uAroFuerza'), 0); gl.uniform1f(p.u('uNiebla'), this.niebla);
    gl.uniform4f(p.u('uRotura'), ...(rota?.d ?? [0, 1, 0]), rota ? rota.edad / DURA_ROTURA : 0);
    this._golpesA(p, this.golpes); this._lleno();
  }
  _hilos(W, H) {
    const gl = this.gl, asp = W / H;
    if (!this.hilos.size) return;
    const p = this._usar(this.pHilo);
    gl.uniform1f(p.u('uT'), this.t); gl.uniform3f(p.u('uColor'), mezcla(.10, .35, this.noche), mezcla(.70, .88, this.noche), mezcla(.97, 1, this.noche)); gl.uniform1f(p.u('uNoche'), this.noche);
    for (const h of this.hilos.values()) {
      const a = this.burbujas.get(h.desde), b = this.burbujas.get(h.hasta); if (!a || !b || h.fuerza < .01) continue;
      const dx = b.px - a.px, dy = b.py - a.py, l = Math.hypot(dx, dy) || 1;
      const x0 = a.px + dx / l * a.r * .97, y0 = a.py + dy / l * a.r * .97, x1 = b.px - dx / l * b.r * .97, y1 = b.py - dy / l * b.r * .97;
      const cx = (x0 + x1) / 2 - dy / l * l * .10 * Math.sign(dx || 1), cy = (y0 + y1) / 2 + Math.abs(dx) * .10;
      const N = 28, an = .0070, datos = new Float32Array((N + 1) * 2 * 4);
      for (let i = 0; i <= N; i++) {
        const t = i / N, u = 1 - t, x = u * u * x0 + 2 * u * t * cx + t * t * x1, y = u * u * y0 + 2 * u * t * cy + t * t * y1;
        let tx = 2 * u * (cx - x0) + 2 * t * (x1 - cx), ty = 2 * u * (cy - y0) + 2 * t * (y1 - cy); const m = Math.hypot(tx, ty) || 1; tx /= m; ty /= m;
        for (const [k, s] of [[0, 1], [1, -1]]) datos.set([(x - ty * an * s) / TAN / asp, (y + tx * an * s) / TAN, s, t], (i * 2 + k) * 4);
      }
      gl.bindVertexArray(this.vaoHilo); gl.bindBuffer(gl.ARRAY_BUFFER, this.bHilo); gl.bufferData(gl.ARRAY_BUFFER, datos, gl.DYNAMIC_DRAW);
      gl.uniform1f(p.u('uFuerza'), h.fuerza); gl.uniform1f(p.u('uTrafico'), h.trafico);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, (N + 1) * 2);
    }
  }
  _pintarGotas(cam, W, H) {
    const vivas = this.gotas.filter(g => g.espera <= 0); if (!vivas.length) return;
    const gl = this.gl, p = this._usar(this.pGota), datos = new Float32Array(vivas.length * 4);
    vivas.forEach((g, i) => {
      const rel = g.p.map((v, k) => v - cam.pos[k]), en = e => rel[0] * e[0] + rel[1] * e[1] + rel[2] * e[2], z = Math.max(en(cam.fre), .5);
      datos.set([en(cam.der) / z / TAN / (W / H), en(cam.arr) / z / TAN, Math.max(2, g.r / z / TAN * H), limita(g.edad * 18, 0, 1)], i * 4);
    });
    this._fondoEn(p); gl.uniform2f(p.u('uRes'), W, H); gl.uniform1f(p.u('uNoche'), this.noche);
    gl.bindVertexArray(this.vaoGota); gl.bindBuffer(gl.ARRAY_BUFFER, this.bGota); gl.bufferData(gl.ARRAY_BUFFER, datos, gl.DYNAMIC_DRAW);
    gl.drawArrays(gl.POINTS, 0, vivas.length);
  }

  // ---------- Tubería ----------
  _preparar() {
    const gl = this.gl;
    this.programas = [
      this.pMundo = this._programa(VERTICE_LLENO, FRAG_MUNDO, 'aPos'), this.pPaso = this._programa(VERTICE_LLENO, FRAG_PASO, 'aPos'),
      this.pEsfera = this._programa(VERTICE_ESFERA, FRAG_ESFERA, 'aPos'), this.pHilo = this._programa(VERTICE_HILO, FRAG_HILO, 'aPunto', 'aLargo'),
      this.pGota = this._programa(VERTICE_GOTA, FRAG_GOTA, 'aGota'),
    ];
    const lleno = this._arreglo([2]); this.vaoLleno = lleno.vao;
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    ({ vao: this.vaoHilo, b: this.bHilo } = this._arreglo([3, 1])); ({ vao: this.vaoGota, b: this.bGota } = this._arreglo([4]));
    const n = 256, d = new Uint8Array(n * n * 4); let s = 90210;
    for (let i = 0; i < d.length; i++) { s = (s * 1103515245 + 12345) & 0x7fffffff; d[i] = s >> 16 & 255; }
    this.tRuido = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, this.tRuido);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, n, n, 0, gl.RGBA, gl.UNSIGNED_BYTE, d);
    this._textura(gl.LINEAR, gl.REPEAT);
  }
  _arreglo(partes) {
    const gl = this.gl, vao = gl.createVertexArray(), b = gl.createBuffer(), total = partes.reduce((a, v) => a + v) * 4; let de = 0;
    gl.bindVertexArray(vao); gl.bindBuffer(gl.ARRAY_BUFFER, b);
    partes.forEach((n, i) => { gl.enableVertexAttribArray(i); gl.vertexAttribPointer(i, n, gl.FLOAT, false, total, de); de += n * 4; });
    return { vao, b };
  }
  _textura(chica, orilla) {
    const gl = this.gl;
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, chica], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, orilla], [gl.TEXTURE_WRAP_T, orilla]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
  }
  _programa(vs, fs, ...entradas) {
    const gl = this.gl, p = gl.createProgram(), sitios = new Map();
    entradas.forEach((e, i) => gl.bindAttribLocation(p, i, e));
    return { p, vs, fs, u: n => { if (!sitios.has(n)) sitios.set(n, gl.getUniformLocation(p, n)); return sitios.get(n); } };
  }
  _usar(p) { this.gl.useProgram(p.p); return p; }
  _lleno() { const gl = this.gl; gl.bindVertexArray(this.vaoLleno); gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4); }
  _crearFondo(w, h) {
    const gl = this.gl; if (this.fondo) { gl.deleteTexture(this.fondo.tex); gl.deleteFramebuffer(this.fondo.marco); }
    const tex = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texStorage2D(gl.TEXTURE_2D, Math.floor(Math.log2(Math.max(w, h))) + 1, gl.RGBA8, w, h);
    this._textura(gl.LINEAR_MIPMAP_LINEAR, gl.CLAMP_TO_EDGE);
    const marco = gl.createFramebuffer(); gl.bindFramebuffer(gl.FRAMEBUFFER, marco);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    this.fondo = { tex, marco, w, h };
  }
}
