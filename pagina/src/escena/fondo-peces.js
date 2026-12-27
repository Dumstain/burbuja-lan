// El banco que cruza la caída y el que llegó tarde. En px desde el principio de `.mar`; siempre van de izquierda a derecha.

const PASO = 120;         // px por segundo cuando nadie baja, en una ventana de 1440
const DESCANSO = 1;       // segundos entre que sale el último y vuelve el primero
const COLETAZOS = 2.2, COLETAZOS_TARDE = 1.7;   // por segundo, a paso normal: el cardumen y el que llegó tarde
const DERECHO = 2 / 16;   // en esta parte de su hoja, y media vuelta después, el que llegó tarde lleva la cola en medio
const GIRO = .022;        // radianes (un grado y cuarto) que gira su cuerpo entero al revés de la cola
const PIVOTE = .14;       // alrededor de dónde: del centro de su cuadro hacia el hocico, en anchos de cuadro. Queda a un tercio del pez

const limita = (v, a, b) => Math.min(b, Math.max(a, v));
const hacia = (v, meta, vel, dt) => v + (meta - v) * (1 - Math.exp(-vel * dt));

export class Peces {
  constructor(azar) {
    this.azar = azar; this.t = 0; this.raton = { x: -9999, y: -9999 };
    this.cardumen = []; this.tarde = { x: 0, y: 0, vx: 0, vy: 0, dx: 0, dy: 0, ang: 0, nado: DERECHO, f: 0 };
    this.brio = this.ganas = 0; this._tanda(); this.listo = false;
  }
  medir(mar, cuantos) {
    const antes = this.mar; this.mar = mar;
    const e = this.escala = limita(mar.ancho / 1440, .62, 1.2), alto = mar.caida.alto;
    this.anchoTarde = Math.max(232 * e, 172);
    this.largo = Math.max(mar.ancho * .40, 260); this.grueso = Math.min(alto * .20, 170 * e + 20);
    if (this.listo && antes.ancho !== mar.ancho) { const k = mar.ancho / antes.ancho; this.va *= k; this.vaTarde *= k; }
    if (this.cardumen.length === cuantos) return;
    // Repartidos como semillas de girasol dentro de una gota, y luego separados un poco para que no se encimen.
    this.cardumen = Array.from({ length: cuantos }, (_, i) => {
      const r = Math.sqrt((i + .5) / cuantos), a = i * 2.39996 + this.azar() * .5, u = .5 - .5 * r * Math.cos(a);
      return { u, l: r * Math.sin(a) * (.62 + .75 * Math.sin(Math.PI * Math.min(1, u * 1.15 + .12))), capa: this.azar(), tam: .85 + this.azar() * .4, f: this.azar() * 40, dx: 0, dy: 0, vx: 0, vy: 0, ang: 0, nado: this.azar() };
    }).sort((a, b) => a.capa - b.capa);
    for (let vuelta = 0; vuelta < 30; vuelta++) for (const p of this.cardumen) for (const q of this.cardumen) {
      const x = (p.u - q.u) * 9, y = (p.l - q.l) * 5.2, d = Math.hypot(x, y);
      if (p !== q && d < .85) { p.u += (x / d || 0) * (.85 - d) * .03; p.l += (y / d || 0) * (.85 - d) * .05; }
    }
  }
  /** Por dónde pasa el banco: baja al entrar y sube al salir. */
  _camino(s) {
    const { ancho, caida } = this.mar, k = 3.9 / ancho, A = Math.min(caida.alto * .13, ancho * .085), w = s * k - .75;
    return { y: caida.y + caida.alto * .5 + A * Math.sin(w), m: A * k * Math.cos(w) };
  }
  /** `desde`: en qué parte del ancho va el primero. */
  empezar(desde) {
    const { ancho } = this.mar;
    this.va = desde * ancho; this.vaTarde = this.va - this.largo - Math.max(ancho * .15, 170);
    this.descanso = 0; this.listo = true;
  }

  /** `bajo`: px que se movió la página desde el cuadro anterior. */
  paso(dt, bajo) {
    this.t += dt;
    const { ancho, caida, vista: { arriba, abajo } } = this.mar;
    this.visible = caida.y < abajo && caida.y + caida.alto > arriba;
    if (!this.visible) { this.listo = false; return; }
    // Al asomarse la caída el banco ya va cruzando: así el último alcanza a verse aunque nadie se detenga. En una ventana angosta el banco mide casi lo mismo que ella y va más adelante.
    if (!this.listo) this.empezar(ancho < 700 ? .62 : .46);
    // Bajar también los lleva, para que quien pasa rápido alcance a ver al último.
    const empuje = Math.min(Math.abs(bajo), 160) / (abajo - arriba) * ancho * .80 / Math.max(dt, .001);
    // Mientras la caída apenas se asoma debajo de lo que alguien lee, el banco casi se detiene: espera a que lo miren.
    const asoma = limita(((abajo - caida.y) / caida.alto - .55) / .3, 0, 1);
    this.vel = hacia(this.vel ?? PASO, PASO * this.escala * (.08 + .92 * asoma) + empuje, 6, dt);
    this.va += this.vel * dt;
    // Al de atrás, unos coletazos le dan vuelo y luego se deja llevar. Cerca del banco ya no gana terreno.
    const colea = this.coletazos.length > 0; this.brio = hacia(this.brio, colea ? 1 : 0, colea ? 2.4 : 1.6, dt);
    const prisa = .75 + .6 * this.brio, cola = this.va - this.largo - this.anchoTarde * .8;
    const falta = limita((cola - this.vaTarde) / (110 * this.escala), 0, 1), velTarde = this.vel * (Math.min(prisa, 1) * (1 - falta) + prisa * falta);
    this.vaTarde += velTarde * dt;
    for (const p of this.cardumen) this._nadar(p, dt, this.va - p.u * this.largo + Math.sin(this.t * .5 + p.f) * 11 * this.escala, (p.l + .05 * Math.sin(this.t * .8 + p.f * 1.7)) * this.grueso * (1 + .10 * Math.sin(this.t * .45)), this.vel * (1 + .12 * Math.sin(this.t * .5 + p.f)));
    this._nadar(this.tarde, dt, this.vaTarde, Math.sin(this.t * .7) * 11 * this.escala, velTarde);
    this._girar(this.tarde);
    if (this.vaTarde < ancho + 160) this.descanso = 0; else if ((this.descanso += dt) > DESCANSO) this.empezar(-.02);
  }
  /** De tres a cinco coletazos, ninguno a la misma velocidad que otro, y luego un rato sin colear. */
  _tanda() {
    this.coletazos = Array.from({ length: 3 + Math.floor(this.azar() * 3) }, () => .8 + this.azar() * .4);
    this.reposo = .5 + this.azar() * .5; this.media = false;
  }
  /** El que llegó tarde colea y se deja llevar. `ritmo`: coletazos por segundo. */
  _colear(p, ritmo, dt) {
    const falta = (DERECHO - p.nado + 1.5) % .5 || .5, ultimo = this.coletazos.length === 1 && this.media;
    // El último se va apagando hasta que la cola queda en medio: parar de golpe se vería como un tirón.
    this.ganas = hacia(this.ganas, !this.coletazos.length ? .02 : ultimo ? limita(falta / .25, .12, 1) : 1, 14, dt);
    const avance = ritmo * (this.coletazos[0] ?? 1) * this.ganas * dt; p.nado = (p.nado + avance) % 1;
    if (!this.coletazos.length) { if ((this.reposo -= dt) < 0) this._tanda(); }
    else if (avance >= falta) { this.media = !this.media; if (!this.media) this.coletazos.shift(); }   // una vuelta de la hoja es un coletazo a cada lado
  }
  /** Mientras la cola trabaja, el cuerpo le responde: si la cabeza fuera clavada parecería sujeta. Al dejarse llevar la cola queda en medio y no gira. */
  _girar(p) {
    const g = p.giro = GIRO * this.ganas * Math.sin((p.nado - DERECHO) * Math.PI * 2), d = PIVOTE * this.anchoTarde;
    p.x += d * (Math.cos(p.ang) - Math.cos(p.ang + g)); p.y += d * (Math.sin(p.ang) - Math.sin(p.ang + g));
  }
  _nadar(p, dt, s, lado, vel) {
    const c = this._camino(s), n = Math.hypot(1, c.m), R = this.raton;
    // El susto: se abren y regresan a su lugar.
    const x = s - c.m / n * lado, y = c.y + lado / n, dx = x + p.dx - R.x, dy = y + p.dy - R.y, d = Math.hypot(dx, dy) || 1, miedo = Math.max(0, 1 - d / (150 * this.escala + 30));
    p.vx += (dx / d * miedo * 1500 - p.dx * 9 - p.vx * 4.6) * dt; p.vy += (dy / d * miedo * 1900 - p.dy * 9 - p.vy * 4.6) * dt;
    p.dx += p.vx * dt; p.dy += p.vy * dt;
    // El cuerpo se inclina hacia donde va, también cuando se mueve hacia un lado.
    const deLado = (lado - (p.lado ?? lado)) / Math.max(dt, .001); p.lado = lado;
    p.ang = hacia(p.ang, Math.atan2(c.m * vel / n + deLado + p.vy * .8, Math.max(vel / n + p.vx, 45)), 6, dt);
    // Vueltas completas de la hoja: entre más corre, más rápido colea. Con susto nadie se deja llevar.
    const corre = .45 + .55 * Math.min(vel / (PASO * this.escala), 2.4);
    if (p !== this.tarde) p.nado = (p.nado + (COLETAZOS * corre + miedo * 2.6) * dt * (1 + .15 * Math.sin(p.f * 3))) % 1;
    else { if (miedo > .15 && !this.coletazos.length) this._tanda(); this._colear(p, COLETAZOS_TARDE * corre + miedo * 2.6, dt); }
    p.x = x + p.dx; p.y = y + p.dy;
  }
}
