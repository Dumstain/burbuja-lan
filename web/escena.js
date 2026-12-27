// La escena viva: acomoda las burbujas, las mueve y las pinta. No sabe nada de redes ni de textos.
import { TAN, MAX_ESFERAS, VERTICE_LLENO, FRAG_MUNDO, FRAG_PASO, VERTICE_ESFERA, FRAG_ESFERA, VERTICE_HILO, FRAG_HILO } from './escena-luz.js';

const INCLINA = Math.atan(0.118);      // la cámara mira un poco hacia arriba: el horizonte queda abajo del centro
const ALTURA = 0.36;                   // ojos casi al ras del agua
const CENTRO = 'yo';
const CALIDADES = { alta: { fondo: .75, max: 1.5 }, media: { fondo: .5, max: 1.25 }, baja: { fondo: .34, max: 1 } };

const mezcla = (a, b, t) => a + (b - a) * t;
const limita = (v, a, b) => Math.min(b, Math.max(a, v));
const suave = t => { t = limita(t, 0, 1); return t * t * (3 - 2 * t); };
const hacia = (v, meta, vel, dt) => mezcla(v, meta, 1 - Math.exp(-vel * dt));

export class Escena {
  constructor(lienzo, { calidad = 'media', quieta = false } = {}) {
    this.lienzo = lienzo;
    const gl = this.gl = lienzo.getContext('webgl2', { alpha: false, antialias: false, powerPreference: 'low-power', preserveDrawingBuffer: false });
    if (!gl) throw new Error('Esta computadora no pudo encender los gráficos (WebGL2).');
    this.calidad = calidad; this.quieta = quieta;
    this.t = 0; this.noche = 0; this.metaNoche = 0;
    this.anillo = 0; this.metaAnillo = 0;
    this.velo = 0; this.metaVelo = 0;
    this.abierta = 0; this.metaAbierta = 0; this.velAbierta = 0;
    this.membrana = { aro: [.35, .85, 1], fuerza: 0, meta: 0 };
    this.golpes = []; this.salpica = { fuerza: 0, edad: 9 };
    this.raton = { x: 0, y: 0, sx: 0, sy: 0 };
    this.burbujas = new Map();
    this.hilos = new Map();
    this.alPintar = null;
    this._preparar();
  }

  // ---------- Lo que la interfaz le pide ----------
  poner(id, d) {
    let b = this.burbujas.get(id);
    if (!b) {
      b = { id, x: d.x ?? 0, y: d.y ?? 0, vx: 0, vy: 0, prof: d.prof ?? 9, r: 0, vr: 0, brillo: 0, alfa: 0, aro: [.35, .85, 1], aroF: 0, aroMeta: 0, resalte: 0, metaResalte: 0, fase: Math.random() * 50, foto: null, tinte: [.8, .93, .97], metaX: 0, metaY: 0, metaR: .06, metaBrillo: 1, metaAlfa: 1, metaProf: d.prof ?? 9, estira: [0, 0], golpes: [], tomada: false };
      this.burbujas.set(id, b);
    }
    if (d.metaX !== undefined) b.metaX = d.metaX;
    if (d.metaY !== undefined) b.metaY = d.metaY;
    for (const [de, a] of [['radio', 'metaR'], ['brillo', 'metaBrillo'], ['alfa', 'metaAlfa'], ['prof', 'metaProf'], ['aroFuerza', 'aroMeta']]) if (d[de] !== undefined) b[a] = d[de];
    if (d.aro) b.aro = d.aro;
    if (d.fija !== undefined) b.fija = d.fija;
    if (this.quieta) this._asentar(b);
    return b;
  }
  quitar(id) { const b = this.burbujas.get(id); if (b) { b.metaAlfa = 0; b.metaR = b.r * .4; b.sale = true; } }
  resaltar(id) { for (const b of this.burbujas.values()) b.metaResalte = b.id === id ? 1 : 0; }
  foto(id, imagen) {
    const b = this.burbujas.get(id); if (!b) return;
    const gl = this.gl;
    if (b.foto) gl.deleteTexture(b.foto);
    b.foto = null; b.tinte = [.80, .93, .97];
    if (!imagen) return;
    const lado = 256, c = this._borrador || (this._borrador = Object.assign(document.createElement('canvas'), { width: lado, height: lado }));
    const x = c.getContext('2d', { willReadFrequently: true });
    const an = imagen.naturalWidth || imagen.width, al = imagen.naturalHeight || imagen.height, m = Math.min(an, al);
    x.clearRect(0, 0, lado, lado);
    x.drawImage(imagen, (an - m) / 2, (al - m) / 2, m, m, 0, 0, lado, lado);
    const px = x.getImageData(64, 64, 128, 128).data; let r = 0, g = 0, a = 0;
    for (let i = 0; i < px.length; i += 64) { r += px[i]; g += px[i + 1]; a += px[i + 2]; }
    const n = px.length / 64 * 255; b.tinte = [r / n, g / n, a / n];
    b.foto = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, b.foto);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, c);
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  }
  abrir() { this.metaAbierta = 1; this.salpica = { fuerza: 1, edad: 0 }; if (this.quieta) this.abierta = 1; }
  cerrar() { this.metaAbierta = 0; if (this.quieta) this.abierta = 0; }
  puente(encendido) { this.metaAnillo = encendido; if (this.quieta) this.anillo = encendido; }
  hora(noche) { this.metaNoche = noche; if (this.quieta) this.noche = noche; }
  velar(v) { this.metaVelo = v; if (this.quieta) this.velo = v; }
  avisoMembrana(color, fuerza) { this.membrana.aro = color; this.membrana.meta = fuerza; if (this.quieta) this.membrana.fuerza = fuerza; }
  /** Hilo de luz entre dos burbujas; trafico de 0 a 1. */
  hilo(id, desde, hasta, { fuerza = 1, trafico = 0, color = [.35, .88, 1] } = {}) {
    const h = this.hilos.get(id) || { fuerza: 0, trafico: 0 };
    Object.assign(h, { desde, hasta, metaF: fuerza, metaT: trafico, color });
    if (this.quieta) { h.fuerza = fuerza; h.trafico = trafico; }
    this.hilos.set(id, h);
  }
  soltarHilo(id) { const h = this.hilos.get(id); if (h) h.metaF = 0; }
  /** Golpe en la membrana grande, en la dirección (x, y) de la pantalla. */
  golpear(x, y, id = CENTRO) {
    const l = Math.hypot(x, y) || 1, z = -.35, m = Math.hypot(x / l, y / l, z);
    const g = { d: [x / l / m, y / l / m, z / m], edad: 0 };
    if (id === CENTRO) { this.golpes.unshift(g); this.golpes.length = Math.min(this.golpes.length, 4); }
    else { const b = this.burbujas.get(id); if (b) { b.golpes.unshift(g); b.golpes.length = Math.min(b.golpes.length, 4); } }
  }
  mover(xpx, ypx) { const { w, h } = this._css(); this.raton.x = (xpx * 2 - w) / h; this.raton.y = -(ypx * 2 - h) / h; }
  /** Pone una burbuja bajo el cursor mientras se arrastra. */
  tomar(id, xpx, ypx) { const b = this.burbujas.get(id); if (!b) return; b.tomada = true; const p = this.aEscena(xpx, ypx); b.manoX = p.x; b.manoY = p.y; }
  soltar(id) { const b = this.burbujas.get(id); if (b) b.tomada = false; }
  aEscena(xpx, ypx) { const { w, h } = this._css(); return { x: (xpx * 2 - w) / h * TAN, y: -(ypx * 2 - h) / h * TAN }; }
  aPantalla(x, y) { const { w, h } = this._css(); return { x: (x / TAN * h + w) / 2, y: (h - y / TAN * h) / 2 }; }
  lugar(id) { const b = this.burbujas.get(id); if (!b) return null; const { h } = this._css(); return { ...this.aPantalla(b.px ?? b.x, b.py ?? b.y), r: b.r / TAN * h / 2, alfa: b.alfa }; }
  radioMembrana() { return this.radioAbierta() * this.abierta; }
  radioAbierta() { return .292 * Math.min(1, this.aspecto() / 1.25); }
  aspecto() { const { w, h } = this._css(); return w / h; }
  dentro(xpx, ypx) { const p = this.aEscena(xpx, ypx); return Math.hypot(p.x, p.y - this.centroY()) < this.radioAbierta() * Math.max(this.abierta, .42); }
  centroY() { return mezcla(.030, .020, this.abierta); }
  tocada(xpx, ypx) {
    const p = this.aEscena(xpx, ypx); let mejor = null, d0 = 1;
    for (const b of this.burbujas.values()) { if (b.sale || b.metaAlfa < .1) continue; const d = Math.hypot(p.x - (b.px ?? b.x), p.y - (b.py ?? b.y)) / Math.max(b.r, .026); if (d < d0) { d0 = d; mejor = b.id; } }
    return mejor;
  }

  // ---------- Movimiento ----------
  _asentar(b) { Object.assign(b, { x: b.metaX, y: b.metaY, r: b.metaR, brillo: b.metaBrillo, alfa: b.metaAlfa, prof: b.metaProf, aroF: b.aroMeta, vx: 0, vy: 0 }); }
  paso(dt) {
    dt = Math.min(dt, .05); this.t += dt;
    const R = this.raton; R.sx = hacia(R.sx, R.x, 2.2, dt); R.sy = hacia(R.sy, R.y, 2.2, dt);
    this.noche = hacia(this.noche, this.metaNoche, 1.1, dt);
    this.anillo = hacia(this.anillo, this.metaAnillo, 1.7, dt);
    this.velo = hacia(this.velo, this.metaVelo, 6, dt);
    this.membrana.fuerza = hacia(this.membrana.fuerza, this.membrana.meta, 4, dt);
    // Inflar: un resorte con poco rebote, como una burbuja de verdad.
    const k = this.metaAbierta ? 34 : 60, am = this.metaAbierta ? 7.6 : 14;
    this.velAbierta += ((this.metaAbierta - this.abierta) * k - this.velAbierta * am) * dt;
    this.abierta = Math.max(0, this.abierta + this.velAbierta * dt);
    this.salpica.edad += dt;
    for (const g of this.golpes) g.edad += dt;
    for (const [id, b] of this.burbujas) {
      const flota = b.fija ? .25 : 1;
      const f = b.fase, t = this.t;
      const ox = (Math.sin(t * .43 + f) * .0052 + Math.sin(t * .81 + f * 2.3) * .0020) * flota;
      const oy = (Math.sin(t * .57 + f * 1.7) * .0068 + Math.sin(t * 1.07 + f) * .0022) * flota;
      const mx = b.tomada ? b.manoX : b.metaX, my = b.tomada ? b.manoY : b.metaY;
      const kk = b.tomada ? 210 : 26, aa = b.tomada ? 24 : 8.6;
      b.vx += ((mx - b.x) * kk - b.vx * aa) * dt; b.vy += ((my - b.y) * kk - b.vy * aa) * dt;
      b.x += b.vx * dt; b.y += b.vy * dt;
      b.px = b.x + (b.tomada ? 0 : ox) - R.sx * .0035 * (12 / b.prof); b.py = b.y + (b.tomada ? 0 : oy) - R.sy * .0025 * (12 / b.prof);
      const meta = b.metaR * (1 + b.resalte * .07);
      b.vr += ((meta - b.r) * 90 - b.vr * 13) * dt; b.r = Math.max(0, b.r + b.vr * dt);
      b.brillo = hacia(b.brillo, b.metaBrillo, 2.6, dt); b.alfa = hacia(b.alfa, b.metaAlfa, b.sale ? 6 : 4, dt);
      b.prof = hacia(b.prof, b.metaProf, 2.4, dt); b.aroF = hacia(b.aroF, b.aroMeta, 5, dt);
      b.resalte = hacia(b.resalte, b.metaResalte, 12, dt);
      b.estira[0] = hacia(b.estira[0], limita(b.vx * .55, -.16, .16), 10, dt); b.estira[1] = hacia(b.estira[1], limita(b.vy * .55, -.16, .16), 10, dt);
      for (const g of b.golpes) g.edad += dt;
      if (b.sale && b.alfa < .01) { if (b.foto) this.gl.deleteTexture(b.foto); this.burbujas.delete(id); }
    }
    for (const [id, h] of this.hilos) { h.fuerza = hacia(h.fuerza, h.metaF, 3, dt); h.trafico = hacia(h.trafico, h.metaT, 3, dt); if (h.metaF === 0 && h.fuerza < .01) this.hilos.delete(id); }
  }

  // ---------- Pintura ----------
  _css() { return { w: this.lienzo.clientWidth || 1, h: this.lienzo.clientHeight || 1 }; }
  _camara() {
    const R = this.raton, g = this.quieta ? 0 : 1;
    const gy = R.sx * .006 * g, gi = INCLINA + R.sy * .004 * g;
    const cy = Math.cos(gy), sy = Math.sin(gy), cp = Math.cos(gi), sp = Math.sin(gi);
    const der = [cy, 0, -sy], fre = [sy * cp, sp, cy * cp], arr = [-sy * sp, cp, -cy * sp];
    return { pos: [R.sx * .05 * g, ALTURA, 0], der, arr, fre, base: new Float32Array([...der, ...arr, ...fre]) };
  }
  _mundo(cam, x, y, prof, r) {
    const p = [0, 1, 2].map(i => cam.pos[i] + (cam.der[i] * x + cam.arr[i] * y + cam.fre[i]) * prof);
    return [...p, r * prof];
  }
  pintar() {
    const gl = this.gl, { w, h } = this._css(), cal = CALIDADES[this.calidad] || CALIDADES.media;
    const dpr = Math.min(window.devicePixelRatio || 1, cal.max);
    const W = Math.max(2, Math.round(w * dpr)), H = Math.max(2, Math.round(h * dpr));
    if (this.lienzo.width !== W || this.lienzo.height !== H) { this.lienzo.width = W; this.lienzo.height = H; }
    const fw = Math.max(2, Math.round(W * cal.fondo)), fh = Math.max(2, Math.round(H * cal.fondo));
    if (!this.fondo || this.fondo.w !== fw || this.fondo.h !== fh) this._crearFondo(fw, fh);
    const cam = this._camara(), asp = W / H;
    const radioAnillo = .400 * Math.min(1, asp / 1.36);
    const lista = [...this.burbujas.values()].filter(b => b.alfa > .01 && b.r > .001).sort((a, b) => b.prof - a.prof);
    for (const b of lista) { b.mundo = this._mundo(cam, b.px ?? b.x, b.py ?? b.y, b.prof, b.r); }
    const yo = this.burbujas.get(CENTRO);
    const rm = this.radioAbierta() * this.abierta, pm = 8.2;
    const mundoM = this._mundo(cam, 0 - this.raton.sx * .002, this.centroY(), pm, Math.max(rm, .0001));

    // 1. El mundo, en un lienzo más chico.
    gl.disable(gl.BLEND);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.fondo.marco); gl.viewport(0, 0, fw, fh);
    let p = this._usar(this.pMundo);
    this._comunes(p, cam, fw, fh, radioAnillo);
    const esf = new Float32Array(MAX_ESFERAS * 4), tin = new Float32Array(MAX_ESFERAS * 4); let n = 0;
    if (this.abierta > .02) { esf.set(mundoM, 0); tin.set([1, 1, 1, 0], 0); n = 1; }
    for (const b of lista) { if (n >= MAX_ESFERAS) break; esf.set(b.mundo, n * 4); tin.set([...b.tinte, b.foto ? b.alfa * mezcla(.4, 1, b.brillo) : 0], n * 4); n++; }
    gl.uniform4fv(p.u('uEsf[0]'), esf); gl.uniform4fv(p.u('uTinte[0]'), tin); gl.uniform1i(p.u('uN'), n);
    const base = yo ? yo.mundo : mundoM;
    gl.uniform4f(p.u('uOnda'), base ? base[0] : 0, base ? base[2] : 8, this.salpica.fuerza, Math.min(this.salpica.edad, 9));
    this._lleno();
    gl.bindTexture(gl.TEXTURE_2D, this.fondo.tex); gl.generateMipmap(gl.TEXTURE_2D);

    // 2. A la pantalla.
    gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.viewport(0, 0, W, H);
    p = this._usar(this.pPaso);
    gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, this.fondo.tex); gl.uniform1i(p.u('uMundo'), 1);
    gl.uniform2f(p.u('uRes'), W, H); gl.uniform1f(p.u('uT'), this.t); gl.uniform1f(p.u('uVelo'), this.velo);
    gl.uniform3fv(p.u('uColorVelo'), [mezcla(.96, .03, this.noche), mezcla(.99, .10, this.noche), mezcla(1, .16, this.noche)]);
    this._lleno();
    gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);

    // 3. Burbujas de atrás, membrana, hilos y burbujas de adelante.
    const atras = lista.filter(b => b.prof >= pm + 1.2), adelante = lista.filter(b => b.prof < pm + 1.2);
    for (const b of atras) this._esfera(cam, W, H, radioAnillo, b);
    if (this.abierta > .02) this._membrana(cam, W, H, radioAnillo, mundoM);
    this._hilos(W, H);
    for (const b of adelante) this._esfera(cam, W, H, radioAnillo, b);
    if (this.alPintar) this.alPintar();
  }
  _comunes(p, cam, W, H, ra) {
    const gl = this.gl;
    gl.uniform2f(p.u('uRes'), W, H); gl.uniform1f(p.u('uT'), this.t); gl.uniform1f(p.u('uNoche'), this.noche);
    gl.uniform3fv(p.u('uCam'), cam.pos); gl.uniformMatrix3fv(p.u('uBase'), false, cam.base);
    gl.uniform1f(p.u('uAnillo'), this.anillo); gl.uniform1f(p.u('uRadioAnillo'), ra);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, this.tRuido); gl.uniform1i(p.u('uRuido'), 0);
  }
  _caja(p, W, H, x, y, r, margen) { const asp = W / H; this.gl.uniform4f(p.u('uCaja'), x / TAN / asp, y / TAN, r * margen / TAN / asp, r * margen / TAN); }
  _golpesA(p, golpes) { const v = new Float32Array(16).fill(-1); golpes.slice(0, 4).forEach((g, i) => v.set([...g.d, g.edad], i * 4)); this.gl.uniform4fv(p.u('uOndas[0]'), v); }
  _esfera(cam, W, H, ra, b) {
    const gl = this.gl, p = this._usar(this.pEsfera);
    this._comunes(p, cam, W, H, ra);
    gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, this.fondo.tex); gl.uniform1i(p.u('uMundo'), 1);
    gl.activeTexture(gl.TEXTURE2); gl.bindTexture(gl.TEXTURE_2D, b.foto || this.tRuido); gl.uniform1i(p.u('uFoto'), 2);
    this._caja(p, W, H, b.px ?? b.x, b.py ?? b.y, b.r, 1.5);
    gl.uniform4fv(p.u('uP'), b.mundo); gl.uniform1i(p.u('uModo'), 0);
    // Estirar en la dirección del movimiento sin cambiar de volumen.
    const [ex, ey] = b.estira, e = Math.hypot(ex, ey), a = 1 / (1 + e), c = 1 + e * .5, ux = e > 1e-4 ? ex / e : 1, uy = e > 1e-4 ? ey / e : 0;
    const eje = [0, 1, 2].map(i => cam.der[i] * ux + cam.arr[i] * uy), m = [];
    for (let co = 0; co < 3; co++) for (let fi = 0; fi < 3; fi++) m.push((fi === co ? c : 0) + (a - c) * eje[fi] * eje[co]);
    gl.uniformMatrix3fv(p.u('uDef'), false, new Float32Array(m));
    gl.uniform1f(p.u('uHayFoto'), b.foto ? 1 : 0); gl.uniform1f(p.u('uBrillo'), b.brillo); gl.uniform1f(p.u('uAlfa'), b.alfa);
    gl.uniform1f(p.u('uResalte'), b.resalte); gl.uniform3fv(p.u('uAro'), b.aro); gl.uniform1f(p.u('uAroFuerza'), b.aroF);
    gl.uniform2f(p.u('uMirada'), this.raton.sx, this.raton.sy);
    this._golpesA(p, b.golpes); this._lleno();
  }
  _membrana(cam, W, H, ra, mundo) {
    const gl = this.gl, p = this._usar(this.pEsfera);
    this._comunes(p, cam, W, H, ra);
    gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, this.fondo.tex); gl.uniform1i(p.u('uMundo'), 1);
    gl.activeTexture(gl.TEXTURE2); gl.bindTexture(gl.TEXTURE_2D, this.tRuido); gl.uniform1i(p.u('uFoto'), 2);
    this._caja(p, W, H, 0 - this.raton.sx * .002, this.centroY(), this.radioMembrana(), 1.14);
    gl.uniform4fv(p.u('uP'), mundo); gl.uniform1i(p.u('uModo'), 1);
    const v = limita(this.velAbierta * .018, -.05, .05), res = Math.sin(this.t * .9) * .0045;
    gl.uniformMatrix3fv(p.u('uDef'), false, new Float32Array([1 / (1 + v + res), 0, 0, 0, 1 / (1 - v - res), 0, 0, 0, 1]));
    gl.uniform1f(p.u('uHayFoto'), 0); gl.uniform1f(p.u('uBrillo'), 1); gl.uniform1f(p.u('uAlfa'), suave(this.abierta * 3)); gl.uniform1f(p.u('uResalte'), 0);
    gl.uniform3fv(p.u('uAro'), this.membrana.aro); gl.uniform1f(p.u('uAroFuerza'), this.membrana.fuerza); gl.uniform2f(p.u('uMirada'), 0, 0);
    this._golpesA(p, this.golpes); this._lleno();
  }
  _hilos(W, H) {
    if (!this.hilos.size) return;
    const gl = this.gl, asp = W / H, p = this._usar(this.pHilo);
    for (const h of this.hilos.values()) {
      const a = this.burbujas.get(h.desde), b = this.burbujas.get(h.hasta); if (!a || !b || h.fuerza < .01) continue;
      const ax = a.px ?? a.x, ay = a.py ?? a.y, bx = b.px ?? b.x, by = b.py ?? b.y, dx = bx - ax, dy = by - ay, l = Math.hypot(dx, dy) || 1;
      const x0 = ax + dx / l * a.r * .97, y0 = ay + dy / l * a.r * .97, x1 = bx - dx / l * b.r * .97, y1 = by - dy / l * b.r * .97;
      const cx = (x0 + x1) / 2 - dy / l * l * .10 * Math.sign(dx || 1), cy = (y0 + y1) / 2 + Math.abs(dx) / l * l * .10;
      const N = 28, an = .0062, datos = new Float32Array((N + 1) * 2 * 4);
      for (let i = 0; i <= N; i++) {
        const t = i / N, u = 1 - t, x = u * u * x0 + 2 * u * t * cx + t * t * x1, y = u * u * y0 + 2 * u * t * cy + t * t * y1;
        let tx = 2 * u * (cx - x0) + 2 * t * (x1 - cx), ty = 2 * u * (cy - y0) + 2 * t * (y1 - cy); const m = Math.hypot(tx, ty) || 1; tx /= m; ty /= m;
        for (const [k, s] of [[0, 1], [1, -1]]) datos.set([(x - ty * an * s) / TAN / asp, (y + tx * an * s) / TAN, s, t], (i * 2 + k) * 4);
      }
      gl.bindVertexArray(this.vaoHilo); gl.bindBuffer(gl.ARRAY_BUFFER, this.bHilo); gl.bufferData(gl.ARRAY_BUFFER, datos, gl.DYNAMIC_DRAW);
      gl.uniform1f(p.u('uT'), this.t); gl.uniform3fv(p.u('uColor'), h.color); gl.uniform1f(p.u('uFuerza'), h.fuerza); gl.uniform1f(p.u('uTrafico'), h.trafico); gl.uniform1f(p.u('uNoche'), this.noche);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, (N + 1) * 2);
    }
  }

  // ---------- Tubería ----------
  _preparar() {
    const gl = this.gl;
    this.pMundo = this._programa(VERTICE_LLENO, FRAG_MUNDO); this.pPaso = this._programa(VERTICE_LLENO, FRAG_PASO);
    this.pEsfera = this._programa(VERTICE_ESFERA, FRAG_ESFERA); this.pHilo = this._programa(VERTICE_HILO, FRAG_HILO);
    this.vaoLleno = gl.createVertexArray(); gl.bindVertexArray(this.vaoLleno);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    this.vaoHilo = gl.createVertexArray(); gl.bindVertexArray(this.vaoHilo); this.bHilo = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, this.bHilo);
    gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 16, 0); gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 1, gl.FLOAT, false, 16, 12);
    const n = 256, d = new Uint8Array(n * n * 4); let s = 90210;
    for (let i = 0; i < d.length; i++) { s = (s * 1103515245 + 12345) & 0x7fffffff; d[i] = s >> 16 & 255; }
    this.tRuido = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, this.tRuido);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, n, n, 0, gl.RGBA, gl.UNSIGNED_BYTE, d);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.REPEAT], [gl.TEXTURE_WRAP_T, gl.REPEAT]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
  }
  _programa(vs, fs) {
    const gl = this.gl, p = gl.createProgram();
    for (const [tipo, codigo] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]]) {
      const s = gl.createShader(tipo); gl.shaderSource(s, codigo); gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error('Sombreador: ' + gl.getShaderInfoLog(s));
      gl.attachShader(p, s);
    }
    gl.bindAttribLocation(p, 0, vs.includes('aPunto') ? 'aPunto' : 'aPos'); if (vs.includes('aLargo')) gl.bindAttribLocation(p, 1, 'aLargo');
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error('Enlace: ' + gl.getProgramInfoLog(p));
    const sitios = new Map();
    return { p, u: n => { if (!sitios.has(n)) sitios.set(n, gl.getUniformLocation(p, n)); return sitios.get(n); } };
  }
  _usar(p) { this.gl.useProgram(p.p); return p; }
  _lleno() { const gl = this.gl; gl.bindVertexArray(this.vaoLleno); gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4); }
  _crearFondo(w, h) {
    const gl = this.gl; if (this.fondo) { gl.deleteTexture(this.fondo.tex); gl.deleteFramebuffer(this.fondo.marco); }
    const tex = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texStorage2D(gl.TEXTURE_2D, Math.floor(Math.log2(Math.max(w, h))) + 1, gl.RGBA8, w, h);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    const marco = gl.createFramebuffer(); gl.bindFramebuffer(gl.FRAMEBUFFER, marco);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    this.fondo = { tex, marco, w, h };
  }
}
