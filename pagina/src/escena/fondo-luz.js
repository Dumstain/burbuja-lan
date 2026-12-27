// Los sombreadores del agua por dentro. Las posiciones van en px desde el principio de `.mar`; todo sale con alfa premultiplicada.

export const TEXTOS_MAX = 10;
export const PUNTOS_ORILLA = 33;

const LLENO = `#version 300 es
void main(){ gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1)*4. - 1., 0., 1.); }`;
// uCss: tamaño del lienzo en px de la página; uY0: a qué altura del mar empieza.
const CABEZA = `#version 300 es
precision highp float;
precision highp int;
uniform vec2 uCss;
uniform float uY0;
uniform float uT;
`;
const A_PANTALLA = `
vec4 aPantalla(vec2 p){ return vec4(p.x/uCss.x*2. - 1., 1. - (p.y - uY0)/uCss.y*2., 0., 1.); }`;

// 1 dentro de un texto y 0 a 60 px de él.
const LEE = `
uniform vec4 uTextos[${TEXTOS_MAX}];
uniform int uNTextos;
float seLee(vec2 p){
  float m = 0.;
  for(int i=0;i<uNTextos;i++){ vec4 t = uTextos[i]; vec2 d = max(max(t.xy - p, p - t.zw), 0.); m = max(m, 1. - smoothstep(0., 60., length(d))); }
  return m;
}`;

/** La red de luz de una alberca, repetible, dibujada una sola vez. */
export const RED = [LLENO, `#version 300 es
precision highp float;
out vec4 sale;
const float LADO = 512.;
vec2 al(vec2 i){ vec3 p = fract(vec3(i.xyx)*vec3(.1031,.1030,.0973)); p += dot(p, p.yzx+33.33); return fract((p.xx+p.yz)*p.zy); }
float celdas(vec2 p, float n){
  vec2 i = floor(p), f = fract(p); float a = 8., b = 8.;
  for(int y=-1;y<=1;y++) for(int x=-1;x<=1;x++){
    vec2 g = vec2(x,y), d = g + .12 + .76*al(mod(i+g, n)+n) - f; float r = length(d);
    if(r < a){ b = a; a = r; } else b = min(b, r);
  }
  return b - a;
}
void main(){
  vec2 u = gl_FragCoord.xy/LADO, w = u*6.28318;
  u += .022*vec2(sin(w.y*2.+1.) + .6*sin(w.x*3.+w.y), cos(w.x*2.) + .6*cos(w.y*3.-w.x*2.));
  float a = celdas(u*7., 7.), b = celdas(u*13. + 3.7, 13.);
  float hilo = exp(-a*10.) + .5*exp(-a*3.2) + .22*exp(-b*8.);
  sale = vec4(clamp(hilo*.72, 0., 1.), 0., 0., 1.);
}`];

/** Superficie, rayos de sol y red de luz; `uCaida` es dónde empieza y dónde acaba la caída. Primero se ahonda el agua para que haya contraste y encima va la luz.
 *  - rayos: salen de un sol muy alto, a la derecha; se abren apenas y cada uno llega a su propia hondura.
 *  - malla: la red del fondo, lejana.
 *  - espejo: la superficie vista desde abajo, que se aleja hacia un horizonte `hz`.
 *  - lee: donde hay texto manda el texto; la luz baja y se topa. */
export const LUZ = [LLENO, CABEZA + `
uniform vec2 uRes;
uniform vec2 uCaida;
uniform float uOrilla[${PUNTOS_ORILLA}];
uniform sampler2D uRed;
out vec4 sale;
` + LEE + `
float al(float n){ return fract(sin(n*91.17)*4375.85); }
float onda(float x){ float i = floor(x), f = x - i; f = f*f*(3.-2.*f); return mix(al(i), al(i+1.), f); }
float orilla(float x){ float k = clamp(x/uCss.x, 0., 1.)*${PUNTOS_ORILLA - 1}.; int i = min(int(k), ${PUNTOS_ORILLA - 2}); return mix(uOrilla[i], uOrilla[i+1], k - float(i)); }
float red(vec2 p, float v){
  return min(texture(uRed, p + vec2(.013,.009)*uT*v).r, texture(uRed, p*1.17 + .37 - vec2(.011,.014)*uT*v).r);
}
void main(){
  vec2 p = gl_FragCoord.xy/uRes; float x = p.x*uCss.x, y = (1.-p.y)*uCss.y + uY0;
  float clara = 1. - smoothstep(uCaida.x - 300., mix(uCaida.x, uCaida.y, .8), y);

  float a = (x - uCss.x*.5 - 860.)/(y + 2500.)*2500.;
  float ancho = onda(a/190. + uT*.030 + 40.), medio = onda(a/74. - uT*.045 + 9.), fino = onda(a/27. + uT*.07);
  float r = smoothstep(.34, .90, ancho)*(.35 + .95*smoothstep(.15, .85, medio)) + .50*smoothstep(.50, .95, medio)*(.45 + .55*fino);
  r *= .82 + .18*sin(uT*.5 + a*.011);
  float llega = 900. + 1700.*onda(a/150. + 71.);
  float rayos = r*(.40*exp(-y/llega) + .20*exp(-y/420.) + .10)*clara;
  rayos = .46*(1. - exp(-rayos/.46));

  float lejos = red(vec2(x + .12*y, y*.86)/760., 1.);
  float malla = smoothstep(.16, .74, lejos)*clara*(.10 + .10*exp(-y/900.))*(.45 + .9*r);

  float bajo = y - orilla(x), hz = 250., dentro = smoothstep(-2., 3., bajo);
  float k = hz/max(hz - bajo, 9.), techo = smoothstep(1., .12, bajo/hz)*dentro;
  vec2 pt = vec2((x - uCss.x*.72)*k, k*560. + sin(x*.011 + uT*.7)*10.);
  float rizo = red(pt/vec2(620., 900.), 3.2);
  float espejo = (smoothstep(.12, .52, rizo)*.75 + .8*smoothstep(.40, .78, rizo))*techo*techo;
  float filo = exp(-abs(bajo - 5. - 2.5*sin(x*.021 + uT*1.3) - 1.8*sin(x*.047 - uT*1.9))/3.2)*dentro;
  vec2 ds = vec2(x - uCss.x*.72, bajo*1.5);
  float sol = exp(-dot(ds, ds)/(230.*230.))*dentro;

  vec3 luz = mix(vec3(.66,.97,1.), vec3(1.,.995,.96), exp(-y/900.))*rayos
    + vec3(.80,1.,1.)*malla + vec3(1.,1.,.98)*(espejo*(.46 + .4*sol) + filo*.8 + sol*.20);
  float honda = clara*dentro*(.42*techo*(1.-.6*sol) + (.34*exp(-y/800.) + .10)*(1. - min(r, 1.)));

  float lee = seLee(vec2(x,y));
  luz = mix(luz, min(luz*.5, vec3(mix(.04, .16, clara))), lee);
  honda *= 1. - .25*lee;
  float l = min(max(luz.r, luz.g), 1.);

  vec3 azul = mix(vec3(.10,.52,.72), vec3(.16,.68,.86), clara);
  float grano = (fract(sin(dot(gl_FragCoord.xy, vec2(12.9898,78.233)))*43758.5453) - .5)/255.;
  sale = max(vec4(azul*honda*(1.-l) + luz, honda*(1.-l) + l) + grano*step(.0005, honda + l), 0.);
}`];

export const PASO = [LLENO, `#version 300 es
precision mediump float;
uniform sampler2D uLuz; uniform vec2 uRes;
out vec4 sale;
void main(){ sale = texture(uLuz, gl_FragCoord.xy/uRes); }`];

/** Burbujas (tipo 0), el aro de una que revienta (1) y perlas con ícono (2 a 6).
 *  aSitio: x, y, radio, alfa. aForma: eje y fuerza de la aplastada, tipo, semilla. aAgua: color del agua de atrás y qué tan clara está.
 *  El vidrio voltea lo que tiene atrás: arriba se ve lo hondo y abajo la luz. */
export const VIDRIO = [CABEZA + `
layout(location=0) in vec4 aSitio;
layout(location=1) in vec4 aForma;
layout(location=2) in vec4 aAgua;
uniform float uPx;
out vec2 vP; flat out vec4 vForma; flat out vec4 vAgua; flat out vec2 vR;` + A_PANTALLA + `
void main(){
  vec2 q = (vec2(gl_VertexID & 1, gl_VertexID >> 1)*2. - 1.)*(1.25 + 2./aSitio.z);
  float c = cos(aForma.x), s = sin(aForma.x); vec2 e = vec2(1. - aForma.y, 1. + aForma.y*.6);
  vec2 g = mat2(c,-s,s,c)*q*e;
  g = mat2(c,s,-s,c)*g;
  vP = vec2(q.x, -q.y); vForma = aForma; vAgua = aAgua; vR = vec2(aSitio.z*uPx, aSitio.w);
  gl_Position = aPantalla(aSitio.xy + g*aSitio.z);
}`, CABEZA + `
in vec2 vP; flat in vec4 vForma; flat in vec4 vAgua; flat in vec2 vR;
uniform sampler2D uIconos;
out vec4 sale;
vec4 c = vec4(0.);
void pon(vec3 col, float a){ a = clamp(a, 0., 1.); c = vec4(col*a, a) + c*(1.-a); }
vec3 pelicula(float mu, float d){
  float ct = sqrt(1. - (1.-mu*mu)/1.7689);
  return .5 - .5*cos(6.28318*2.66*d*ct/vec3(650.,532.,450.));
}
float caja(vec2 p, vec2 b, float r){ vec2 q = abs(p)-b+r; return length(max(q,0.)) + min(max(q.x,q.y),0.) - r; }
float ventana(vec3 r, vec3 L, vec2 lado, float borde){
  vec3 X = normalize(cross(vec3(0.,1.,0.), L)), Y = cross(L, X);
  float w = dot(r, L); if(w <= .05) return 0.;
  vec2 p = vec2(dot(r,X), dot(r,Y))/w;
  return smoothstep(borde, -borde, caja(p, lado, .16))*clamp(.55 + p.y*.9, 0., 1.);
}
void main(){
  vec2 p = vP; float rr = length(p), px = 1./vR.x, tipo = vForma.z;
  float cubre = smoothstep(1. + px*.5, 1. - px, rr), clara = vAgua.a;
  vec3 agua = vAgua.rgb, blanco = mix(vec3(.80,.97,1.), vec3(1.), clara);
  if(tipo > .5 && tipo < 1.5){
    float g = exp(-pow((rr - .9)*(9. + vR.x*.09), 2.));
    sale = vec4(blanco, .4)*g*vR.y*.8; return;
  }
  float z = sqrt(max(1. - rr*rr, 0.));
  vec3 n = vec3(p, z), r = vec3(2.*z*n.xy, 2.*z*z - 1.);
  float canto = pow(1. - z, 3.2), fino = clamp(vR.x/14., 0., 1.);
  vec2 sol = normalize(vec2(.62,.78));
  float media = smoothstep(.30, 1., dot(p, -sol));
  float luz1 = ventana(r, normalize(vec3(-.62,.78,.55)), vec2(.52,.34), mix(.22,.05,fino));
  vec3 iris = pelicula(z, 300. + 170.*(.5-.5*p.y) + 90.*vForma.w + 30.*sin(uT*.6 + vForma.w*40.));
  if(tipo < .5){
    pon(mix(agua*1.12 + .10, agua*.66, smoothstep(-.75, .95, p.y)), .10 + .34*rr*rr);
    pon(agua*mix(.62, .42, clara), smoothstep(.74, 1., rr)*mix(.30, .52, clara));
    pon(mix(blanco, iris*1.35, .5), canto*.85);
    pon(blanco, media*smoothstep(.52,.86,rr)*(1.-smoothstep(.93,1.,rr))*.80);
    pon(blanco, exp(-pow((rr - 1. + 1.6*px)/(1.1*px), 2.))*.55);
    pon(vec3(1.), luz1*.92);
    pon(vec3(1.), exp(-dot(p-vec2(.40,-.46), p-vec2(.40,-.46))*mix(26.,60.,fino))*.85);
  } else {
    float juego = step(tipo, 2.5);
    vec3 honda = mix(vec3(.235,.380,.480), vec3(.020,.330,.580), juego), medio = mix(vec3(.420,.575,.670), vec3(.085,.600,.865), juego), alta = mix(vec3(.780,.885,.930), vec3(.600,.960,1.), juego);
    float s = p.y*.5 + .5 + .10*(1.-z);
    vec3 b = mix(alta, medio, smoothstep(.02, .46, s)); b = mix(b, honda, smoothstep(.48, .96, s));
    b += alta*exp(-dot(p-vec2(-.10,-.72), p-vec2(-.10,-.72))*3.6)*.42;
    pon(b, mix(mix(.80, .93, juego), .97, rr));
    vec2 u = p*vec2(.5,-.5)/(.62 + .05*z) + .5;
    vec2 en = step(vec2(0.), u)*step(u, vec2(1.)); float dib = en.x*en.y;
    vec2 cel = vec2((clamp(u.x,0.,1.) + tipo - 2.)/5., u.y);
    pon(honda*.55, texture(uIconos, cel - vec2(0., .045)).r*dib*.45);
    pon(vec3(1.), texture(uIconos, cel).r*dib);
    float gota = smoothstep(px*2., -px*2., length((p - vec2(0.,.47))*vec2(.80,1.18)) - .56);
    pon(vec3(1.), gota*mix(.10,.62, smoothstep(.0,.95,p.y)));
    pon(mix(blanco, iris*1.35, .5), canto*.75);
    pon(blanco, media*smoothstep(.70,.92,rr)*(1.-smoothstep(.95,1.,rr))*.75);
    pon(vec3(1.), exp(-pow((rr - 1. + 2.2*px)/(1.3*px), 2.))*.85);
    pon(vec3(1.), luz1*.35);
  }
  sale = c*cubre*vR.y;
  if(tipo > 1.5){ float j = step(tipo, 2.5), h = exp(-max(rr-1.,0.)*mix(9.,5.,j))*step(1.,rr)*mix(.28,.75,j)*smoothstep(1.25,1.04,rr); sale += vec4(mix(agua*.30, vec3(.80,1.,1.), j)*h, h)*vR.y*(1.-sale.a); }
}`];

/** Peces: un cuadro de su hoja; el cambio al siguiente va fundido, pero corto, para que no se vean dos peces.
 *  aSitio: x, y, ancho del cuadro, rumbo. aNado: cuadro (con fracción), cercanía. aAgua: color del agua y alfa. */
export const PEZ = [CABEZA + `
layout(location=0) in vec4 aSitio;
layout(location=1) in vec4 aNado;
layout(location=2) in vec4 aAgua;
uniform float uForma;
out vec2 vU; flat out vec4 vAgua; flat out vec2 vNado;` + A_PANTALLA + `
void main(){
  vec2 u = vec2(gl_VertexID & 1, gl_VertexID >> 1), q = (u - .5)*vec2(1., uForma);
  float c = cos(aSitio.w), s = sin(aSitio.w);
  vU = u; vAgua = aAgua; vNado = aNado.xy;
  gl_Position = aPantalla(aSitio.xy + mat2(c,s,-s,c)*q*aSitio.z);
}`, CABEZA + `
precision mediump sampler2DArray;
in vec2 vU; flat in vec4 vAgua; flat in vec2 vNado;
uniform sampler2DArray uHoja; uniform float uCuadros;
out vec4 sale;
void main(){
  float i = floor(vNado.x), k = smoothstep(.36, .64, vNado.x - i);
  vec4 t = mix(texture(uHoja, vec3(vU, mod(i, uCuadros))), texture(uHoja, vec3(vU, mod(i + 1., uCuadros))), k);
  // Los de atrás toman el color del agua que tienen enfrente.
  t.rgb = mix(vAgua.rgb*1.08*t.a, t.rgb, vNado.y);
  sale = t*vAgua.a;
}`];

/** Luces de lo hondo: cada vez más, hasta parecer las estrellas del cierre.
 *  aPunto: x de 0 a 1, px desde el fin de la caída, azar, tamaño. uHondo: fin de la caída y fin del mar. */
export const PUNTOS = [CABEZA + `
layout(location=0) in vec4 aPunto;
uniform vec2 uHondo;
uniform float uPx;
out vec4 vLuz;` + A_PANTALLA + LEE + `
void main(){
  float h = clamp(aPunto.y/max(uHondo.y - uHondo.x, 1.), 0., 1.), s = aPunto.z*61.;
  vec2 p = vec2(aPunto.x*uCss.x, uHondo.x + aPunto.y) + vec2(sin(uT*.17 + s)*16., cos(uT*.13 + s*1.7)*12.);
  float hay = smoothstep(fract(aPunto.z*17.), fract(aPunto.z*17.) + .12, .08 + 1.1*h*h);
  float late = pow(.5 + .5*sin(uT*(.35 + fract(aPunto.z*7.)*.75) + s), 1.6);
  vLuz = vec4(mix(vec3(.25,.98,.86), vec3(.72,.93,1.), clamp(fract(aPunto.z*29.) + h - .55, 0., 1.)), hay*(.16 + .84*late)*step(aPunto.y, uHondo.y - uHondo.x)*(1. - .88*seLee(p)));
  gl_PointSize = (9. + 20.*aPunto.w*aPunto.w*aPunto.w)*uPx;
  gl_Position = vLuz.a > .01 ? aPantalla(p) : vec4(2.,2.,0.,1.);
}`, `#version 300 es
precision mediump float;
in vec4 vLuz; out vec4 sale;
void main(){ vec2 q = gl_PointCoord*2. - 1.; float d = dot(q,q); float l = exp(-d*26.) + .26*exp(-d*5.)*(1.-smoothstep(.6,1.,d)); sale = vec4(mix(vLuz.rgb, vec3(1.), exp(-d*40.)*.7)*l*vLuz.a*.85, 0.); }`];

/** La luz que recorre el filo de una ventana cuando un juego entra.
 *  uMarco: centro y medio lado. uGolpe: radio de la esquina, x de la entrada, avance de 0 a 1. */
export const ARO = [CABEZA + `
uniform vec4 uMarco;
out vec2 vP;` + A_PANTALLA + `
void main(){ vP = (vec2(gl_VertexID & 1, gl_VertexID >> 1)*2. - 1.)*(uMarco.zw + 70.); gl_Position = aPantalla(uMarco.xy + vP); }`, CABEZA + `
in vec2 vP;
uniform vec4 uMarco; uniform vec3 uGolpe;
out vec4 sale;
void main(){
  vec2 q = abs(vP) - uMarco.zw + uGolpe.x; float d = length(max(q,0.)) + min(max(q.x,q.y),0.) - uGolpe.x;
  float ang = abs(atan(vP.x/uMarco.z - uGolpe.y*smoothstep(-1.,1.,vP.y/uMarco.w), vP.y/uMarco.w))/3.14159;
  float frente = uGolpe.z*1.25, atras = frente - ang;
  float corre = smoothstep(-.02,.03,atras)*exp(-max(atras,0.)*5.5)*(1.-smoothstep(.72,1.,uGolpe.z));
  float l = (exp(-abs(d)/2.6) + .50*exp(-abs(d)/15.)*step(-12.,d))*corre;
  l = min(l*1.15, 1.);
  sale = vec4(mix(vec3(.74,.98,1.), vec3(1.), exp(-abs(d)/4.))*l, l);
}`];
