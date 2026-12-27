// Lo que flota: burbujas que suben, las que revientan y las perlas que chocan con el Escudo.
// Todo en px desde el principio de `.mar`, con la y hacia abajo.

const AIRE = 90;          // lo que se simula por fuera de la ventana, arriba y abajo
const PASO = 1.5;         // lo que mide cada paso del camino de la corriente
const LIBRA = 50;         // lo que baja junto al texto antes de cruzar
const CADA_PERLA = 1.3, PERLAS_MAX = 18;
const JUEGO = 2, OTROS = [3, 4, 5, 6];   // el lugar de cada ícono, contado desde 2 (0 es burbuja y 1 es aro)

const limita = (v, a, b) => Math.min(b, Math.max(a, v));
const suave = (a, b, v) => { const t = limita((v - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };

export class Vida {
  constructor(azar) {
    this.azar = azar; this.t = 0;
    this.burbujas = []; this.corriente = []; this.sueltas = []; this.perlas = []; this.aros = [];
    this.turno = 0; this.lanzadas = 0;
  }
  entre(a, b) { return a + this.azar() * (b - a); }

  medir(mar, cuantas) {
    // Al cambiar de ancho cada quien guarda su lugar.
    const k = this.mar ? mar.ancho / this.mar.ancho : 1;
    if (k !== 1) for (const b of [...this.burbujas, ...this.sueltas]) b.x *= k;
    this.mar = mar;
    const { arriba, abajo } = mar.vista;
    while (this.burbujas.length < cuantas) this.burbujas.push(this._nueva(this.entre(arriba, abajo)));
    this.burbujas.length = cuantas;
    this._trazar(mar.corriente);
  }
  _nueva(y) {
    const { ancho } = this.mar, lado = this.azar() < .5 ? -1 : 1, r = 3.5 + 12.5 * this.azar() ** 1.7;
    // Más cerca de las orillas: en medio están las ventanas y los textos.
    return { x: ancho * (.5 + lado * .49 * this.azar() ** .55), y, r, v: 24 + r * 5.6, fase: this.entre(0, 40), sx: 0, alfa: 0, raro: this.azar() };
  }

  // ---------- La corriente ----------
  /** Burbujitas que suben en S de un objeto a otro; en una sola columna, ondulan un poco. El de la izquierda tiene su texto en medio del cruce: ahí la corriente se va derecha hasta librarlo. */
  _trazar(puntos) {
    this.camino = [];
    if (!puntos.length) return;
    const x = y => {
      const i = limita(puntos.findIndex(p => p.y > y) - 1, 0, puntos.length - 2), a = puntos[i], b = puntos[i + 1];
      return a.x === b.x ? a.x + 16 * Math.sin(y / 46) : a.x + (b.x - a.x) * (a.x < b.x ? suave(a.y + LIBRA, b.y, y) : suave(a.y, b.y - LIBRA, y));
    };
    for (let y = puntos[0].y - 40; y < puntos.at(-1).y + 130;) {
      const dx = x(y + 1) - x(y), largo = Math.hypot(dx, 1);
      this.camino.push({ x: x(y), y, nx: 1 / largo, ny: -dx / largo });
      y += PASO / largo;
    }
    this.corriente.length = Math.round(this.camino.length * PASO / 12);
    for (let i = 0; i < this.corriente.length; i++) this.corriente[i] ??= { va: this.azar(), r: 2 + 6 * this.azar() ** 2.2, lado: this.entre(-1, 1) * this.azar(), fase: this.entre(0, 40) };
  }
  _llevar(b, dt) {
    const n = this.camino.length;
    b.va = (b.va - (16 + b.r * 5) * dt / PASO / n + 1) % 1;
    const p = this.camino[Math.floor(b.va * n)], fuera = b.lado * 28 + Math.sin(this.t * 1.3 + b.fase) * 4;
    b.x = p.x + p.nx * fuera; b.y = p.y + p.ny * fuera;
    b.alfa = suave(0, .05, b.va) * suave(1, .92, b.va);
  }

  /** Doce burbujas que salen por los lados de una ventana. */
  rafaga({ x, y, ancho, alto }) {
    for (let i = 0; i < 12; i++) {
      const lado = i % 2 ? 1 : -1, r = 3 + 8 * this.azar() ** 1.8;
      this._suelta(x + ancho / 2 + lado * (ancho / 2 + this.entre(2, 26)), y + alto * this.entre(.3, 1), r, lado * this.entre(12, 60), -this.entre(20, 90), i * .05);
    }
  }
  chiquitas(x, y, n) { for (let i = 0; i < n; i++) this._suelta(x + this.entre(-12, 12), y + this.entre(-10, 10), this.entre(2.2, 5), this.entre(-40, 40), this.entre(-50, 10), i * .04); }
  _suelta(x, y, r, sx, vy, espera = 0) { if (this.sueltas.length < 70) this.sueltas.push({ x, y, r, v: 24 + r * 5.6, vy, sx, fase: this.entre(0, 40), alfa: 0, raro: 1, espera, edad: 0 }); }

  /** Revienta la que esté bajo el dedo. Dice si había una. */
  tocar(x, y) {
    for (const lista of [this.perlas, this.sueltas, this.burbujas]) {
      const i = lista.findIndex(b => b.alfa > .3 && Math.hypot(b.x - x, b.y - y) < b.r + 9);
      if (i < 0) continue;
      const { r } = lista[i];
      this.reventar(lista[i]);
      if (lista === this.burbujas) lista[i] = this._nueva(this.mar.vista.abajo + AIRE); else lista.splice(i, 1);
      return r;
    }
    return 0;
  }
  reventar(b) {
    this.aros.push({ x: b.x, y: b.y, r: b.r, edad: 0 });
    const grande = b.r > 40, n = grande ? 34 : b.r > 7 ? 9 : 5;
    for (let i = 0; i < n; i++) {
      const a = (i + this.azar() * .7) / n * Math.PI * 2, v = grande ? this.entre(120, 420) : this.entre(50, 130) + b.r * 3;
      this.sueltas.push({ x: b.x + Math.cos(a) * b.r * .8, y: b.y + Math.sin(a) * b.r * .8, r: grande ? 1.6 + 7 * this.azar() ** 2.4 : limita(b.r * this.entre(.10, .24), 1.3, 4.5), v: 26, vy: Math.sin(a) * v, sx: Math.cos(a) * v, fase: a, alfa: 1, raro: 1, espera: 0, edad: 0, dura: this.entre(.45, .9) });
    }
  }
  /** El agua que mueve el ratón empuja lo que tiene cerca. */
  empujar(x, y, dx, dy) {
    for (const lista of [this.burbujas, this.sueltas, this.perlas]) for (const b of lista) {
      const cerca = 1 - Math.hypot(b.x - x, b.y - y) / (70 + b.r);
      if (cerca > 0) { b.sx += limita(dx, -30, 30) * cerca * 2.2; if ('vy' in b) b.vy += limita(dy, -30, 30) * cerca * 1.6; }
    }
  }

  paso(dt) {
    this.t += dt;
    const { vista: { arriba, abajo }, caida, orilla } = this.mar, banda = abajo - arriba + AIRE * 2;
    const mover = b => {
      b.vy = b.vy === undefined ? -b.v : b.vy + (-b.v - b.vy) * Math.min(1, 2.6 * dt);
      b.sx -= b.sx * Math.min(1, 1.9 * dt);
      b.y += b.vy * dt; b.x += (b.sx + Math.cos(this.t * (2.5 - b.r * .07) + b.fase) * (7 + b.r * .7)) * dt;
    };
    this.burbujas.forEach((b, i) => {
      mover(b); b.alfa += (1 - b.alfa) * Math.min(1, 3 * dt);
      if (b.y < orilla(b.x) + b.r + 3) { if (b.y > arriba) this.reventar(b); this.burbujas[i] = this._nueva(abajo + AIRE); return; }
      // La ventana se movió: quien quedó fuera entra por el otro lado, así siempre hay las mismas.
      if (b.y < arriba - AIRE || b.y > abajo + AIRE) Object.assign(b, this._nueva(b.y < arriba ? b.y + banda * Math.ceil((arriba - AIRE - b.y) / banda) : b.y - banda * Math.ceil((b.y - abajo - AIRE) / banda)), { alfa: 1 });
      b.hondo = b.raro < .55 ? 1 - suave(caida.y, caida.y + caida.alto, b.y) : 1;
    });
    for (const b of this.corriente) this._llevar(b, dt);
    this.sueltas = this.sueltas.filter(b => {
      if ((b.espera -= dt) > 0) return true;
      mover(b); b.edad += dt;
      b.alfa = b.dura ? 1 - (b.edad / b.dura) ** 2 : Math.min(1, b.edad * 5);
      return b.y > arriba - AIRE && b.y > orilla(b.x) + b.r && b.edad < (b.dura ?? 14);
    });
    this.aros = this.aros.filter(a => (a.edad += dt) < .32);
    this._lanzarPerlas(dt);
    for (let i = 0; i < 2; i++) this._moverPerlas(dt / 2);
  }

  // ---------- El Escudo ----------
  _lanzarPerlas(dt) {
    const { vista: { arriba, abajo }, obstaculos } = this.mar, alto = abajo - arriba;
    const o = obstaculos.find(o => o.y - alto * .5 < abajo && o.y + o.alto + 160 > arriba);
    if (!o) { this.turno = 0; return; }
    if ((this.turno -= dt) > 0 || this.perlas.length >= PERLAS_MAX) return;
    this.turno = CADA_PERLA;
    const juego = this.lanzadas % 3 === 1, r = limita(Math.min(o.x, this.mar.ancho - o.x - o.ancho) * .55, 12, 22), medio = o.x + o.ancho / 2;
    // Las que chocan se reparten: una cerca de cada esquina, para que se vea que rodean.
    const x = juego ? medio + this.entre(-.22, .22) * o.ancho : medio + (this.lanzadas % 2 ? 1 : -1) * o.ancho * this.entre(.16, .42);
    const tipo = juego ? JUEGO : OTROS[(this.lanzadas - Math.ceil((this.lanzadas - 1) / 3)) % 4];
    this.perlas.push({ x, y: o.y + o.alto + this.entre(120, 150), r, vx: 0, vy: -60, sx: 0, tipo, o, fase: this.entre(0, 9), alfa: 0, edad: 0, lado: Math.sign(x - medio) || 1, eje: 0, aplasta: 0, va: 0, sube: this.entre(84, 104) });
    this.lanzadas++;
  }
  _moverPerlas(dt) {
    for (const p of this.perlas) {
      p.edad += dt; p.alfa = suave(0, .5, p.edad);
      const { o } = p, k = Math.min(1, 3.2 * dt);
      p.vx += (Math.sin(this.t * 1.1 + p.fase) * 9 - p.vx) * k + p.sx; p.sx = 0;
      p.vy += (-p.sube - p.vy) * k;
      if (p.tipo === JUEGO) {
        // Una que ya va entrando no se desvía.
        if (!p.dentro && p.y < o.y + o.alto + 4) { p.dentro = true; o.golpes.push({ x: limita((p.x - o.x) / o.ancho * 2 - 1, -.9, .9), edad: 0 }); }
        if (p.y < o.y + o.alto - 90) p.fin = true;
      } else this._chocar(p, o, dt);
      p.x = limita(p.x + p.vx * dt, p.r + 1, this.mar.ancho - p.r - 1); p.y += p.vy * dt;
      p.va += (-p.aplasta * 420 - p.va * 13) * dt; p.aplasta = limita(p.aplasta + p.va * dt, -.18, .28);
      const lejos = o.y - 190 - p.y;
      if (lejos > 0) { p.alfa *= 1 - suave(0, 130, lejos); if (lejos > 130) p.fin = true; }
    }
    for (let i = 0; i < this.perlas.length; i++) for (let j = 0; j < i; j++) this._entreSi(this.perlas[i], this.perlas[j]);
    this.perlas = this.perlas.filter(p => !p.fin);
    for (const o of this.mar.obstaculos) o.golpes = o.golpes.filter(g => (g.edad += dt / 1.5) < 1);
  }
  _chocar(p, o, dt) {
    // Distancia al marco redondeado y hacia dónde queda afuera.
    const mx = o.ancho / 2 - o.radio, my = o.alto / 2 - o.radio, x = p.x - o.x - o.ancho / 2, y = p.y - o.y - o.alto / 2;
    const ax = Math.max(Math.abs(x) - mx, 0) * Math.sign(x), ay = Math.max(Math.abs(y) - my, 0) * Math.sign(y), l = Math.hypot(ax, ay) || 1;
    const nx = ax / l, ny = ay / l, hueco = l - o.radio - p.r;
    if (hueco > 7 || (!ax && !ay)) return;
    if (ny > .1) p.vx += (p.lado * 78 - p.vx) * Math.min(1, 2.2 * dt);      // el agua busca salida por el lado más cercano
    if (hueco > 0) return;
    p.x -= nx * hueco; p.y -= ny * hueco;
    const vn = p.vx * nx + p.vy * ny;
    if (vn >= 0) return;
    const rebote = vn < -30 ? 1.72 : 1;
    p.vx -= vn * nx * rebote; p.vy -= vn * ny * rebote;
    if (vn > -30) return;
    p.eje = Math.atan2(ny, nx); p.va = Math.max(p.va, -vn * .062);
    if (vn < -60) this.chiquitas(p.x - nx * p.r, p.y - ny * p.r, 2);
  }
  _entreSi(a, b) {
    const dx = a.x - b.x, dy = a.y - b.y, d = Math.hypot(dx, dy) || 1, mete = a.r + b.r - d;
    if (mete <= 0 || a.dentro || b.dentro) return;
    const nx = dx / d, ny = dy / d, vn = (a.vx - b.vx) * nx + (a.vy - b.vy) * ny;
    a.x += nx * mete / 2; a.y += ny * mete / 2; b.x -= nx * mete / 2; b.y -= ny * mete / 2;
    if (vn >= 0) return;
    const j = vn * .8;
    a.vx -= j * nx; a.vy -= j * ny; b.vx += j * nx; b.vy += j * ny;
    if (vn < -20) for (const p of [a, b]) { p.eje = Math.atan2(ny, nx); p.va = Math.max(p.va, -vn * .03); }
  }
}
