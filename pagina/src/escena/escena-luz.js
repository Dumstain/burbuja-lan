// Los sombreadores de la escena: cielo, anillo, mar y burbujas. Todo se calcula; no hay imágenes ni bibliotecas.
// Las medidas "de pantalla" van en tangentes: 0 es el centro y TAN es el borde de arriba.

export const TAN = 0.364;        // tangente de medio campo de visión vertical (40 grados)
export const MAX_ESFERAS = 10;
export const MAX_ANILLOS = 8;    // ondas chicas que dejan las gotas al caer

const CABEZA = `#version 300 es
precision highp float;
precision highp int;
uniform vec2 uRes;
uniform float uT;
uniform float uNoche;
uniform vec3 uCam;
uniform mat3 uBase;
uniform float uAnillo;
uniform float uRadioAnillo;
uniform sampler2D uRuido;
const float TAN = ${TAN.toFixed(4)};
const float PI = 3.14159265;

vec3 rayo(vec2 px){
  vec2 p = (px*2. - uRes)/uRes.y*TAN;
  return normalize(uBase*vec3(p, 1.));
}
float azar(vec2 p){
  vec2 i = floor(p), f = fract(p);
  f = f*f*f*(f*(f*6.-15.)+10.);
  return texture(uRuido, (i+f+.5)/256.).r;
}
float fbm(vec2 p, int n){
  float s = 0., a = .5;
  for(int i=0;i<n;i++){ s += a*azar(p); p = mat2(1.6,1.2,-1.2,1.6)*p + 11.7; a *= .5; }
  return s;
}
vec3 solDir(){ return normalize(vec3(.262*uRadioAnillo/.4, .322*uRadioAnillo/.4, 1.)); }
`;

const CIELO = `
// Distancia (en tangentes) al anillo gigante que está de pie sobre el horizonte.
vec2 polarAnillo(vec3 rd){
  vec2 q = rd.xy/max(rd.z,.02) - vec2(0.,.018);
  return vec2(length(q*vec2(1.,1.)), atan(q.x,q.y));
}

vec3 bajoCielo(vec3 rd){
  float h = max(rd.y, 0.);
  vec3 dia = mix(vec3(.925,.972,.972), vec3(.655,.868,.955), smoothstep(0.,.17,h));
  dia = mix(dia, vec3(.345,.665,.880), smoothstep(.12,.52,h));
  dia = mix(dia, vec3(.215,.520,.790), smoothstep(.45,1.,h));
  vec3 noche = mix(vec3(.180,.440,.520), vec3(.070,.215,.345), smoothstep(0.,.14,h));
  noche = mix(noche, vec3(.028,.085,.185), smoothstep(.10,.48,h));
  noche = mix(noche, vec3(.012,.036,.095), smoothstep(.40,1.,h));
  return mix(dia, noche, uNoche);
}

vec3 cintas(vec3 rd, vec3 c){
  // Velos de luz: de día son seda blanca; de noche, aurora.
  float az = rd.x/max(rd.z,.05), h = rd.y*.4/uRadioAnillo;   // bajan junto con el anillo
  vec3 suma = vec3(0.);
  for(int i=0;i<3;i++){
    float k = float(i);
    float onda = .215 + .075*k
      + .045*sin(az*(2.1+k*.7) + uT*(.045+.012*k) + k*2.1)
      + .022*sin(az*(4.7-k*.6) - uT*(.06+.01*k) + k*4.);
    float d = h - onda;
    float cuerpo = smoothstep(-.004,.012,d)*exp(-max(d,0.)*(13.-2.*k));
    float hebra = .72 + .28*azar(vec2(az*22. + k*31. + uT*.12, uT*.05 + k*9.));
    vec3 dia = vec3(1.);
    vec3 noc = mix(vec3(.22,.95,.72), vec3(.42,.48,1.), clamp(d*7.+k*.22,0.,1.));
    suma += mix(dia*.115, noc*.42*hebra, uNoche)*cuerpo;
  }
  return c + suma*(1.-.35*c);
}

vec3 nubes(vec3 rd, vec3 c, int oct){
  float h = rd.y;
  if(h > .42) return c;
  float az = rd.x/max(rd.z,.05);
  vec2 p = vec2(az*4.2 + uT*.004, h*11.5);
  float n = fbm(p + .55*fbm(p*.8+7., 2), oct);
  float m = fbm(p + vec2(.10,.42), max(oct-2,2));
  float banco = 1. - smoothstep(.015,.26,h);
  float d = smoothstep(.50,.86, n + .40*banco - .03);
  vec3 luz = mix(vec3(1.), vec3(.30,.47,.58), uNoche);
  vec3 sombra = mix(vec3(.80,.905,.955), vec3(.075,.170,.260), uNoche);
  vec3 col = mix(sombra, luz, clamp(.42 + (n-m)*3.1 + h*.9, 0., 1.));
  return mix(c, col, d*(1.-smoothstep(.26,.42,h))*mix(.88,.55,uNoche));
}

vec3 estrellas(vec3 rd, vec3 c){
  if(uNoche < .02) return c;
  vec2 p = rd.xy/max(rd.z,.1)*95.;
  vec2 i = floor(p), f = fract(p)-.5;
  float r = texelFetch(uRuido, ivec2(mod(i,256.)), 0).g;
  float r2 = texelFetch(uRuido, ivec2(mod(i+37.,256.)), 0).b;
  vec2 o = (vec2(r2, fract(r*37.))-.5)*.6;
  float s = smoothstep(.985,1.,r)*smoothstep(.10,.0,length(f-o))*(.65+.35*sin(uT*(1.+r2*2.)+r2*40.));
  return c + s*uNoche*smoothstep(.05,.30,rd.y)*vec3(.85,.95,1.);
}

vec3 sol(vec3 rd, vec3 c){
  float m = max(dot(rd, solDir()), 0.);
  vec3 tibio = mix(vec3(1.,.965,.86), vec3(.72,.90,1.), uNoche);
  float disco = smoothstep(.99972,.99988,m);
  float cerca = pow(m, 2600.)*mix(.42,.75,uNoche) + pow(m, 190.)*mix(.16,.30,uNoche) + pow(m, 14.)*.13;
  c += tibio*cerca*mix(1.,.55,uNoche)*(1.-.62*c);
  return mix(c, mix(vec3(1.), vec3(.93,.98,1.), uNoche), disco);
}

vec3 anillo(vec3 rd, vec3 c, float suave){
  if(rd.z < .05) return c;
  vec2 a = polarAnillo(rd);
  float R = uRadioAnillo, g = .0088*R/.4;
  float x = (a.x - R)/g;                         // -1..1 dentro del aro principal
  float w = max(fwidth(a.x)/g, .06) + suave;
  float aro = smoothstep(1.+w,1.-w,abs(x));
  float xi = (a.x - R + g*2.15)/(g*.30);         // filamento interior: el puente
  float wi = max(fwidth(a.x)/(g*.30), .2) + suave*3.;
  float fil = smoothstep(1.+wi,1.-wi,abs(xi));
  float haciaSol = .5 + .5*cos(a.y - .683);      // 0.683 rad: donde asoma el sol
  float tubo = sqrt(max(1.-x*x, 0.));
  float juntas = smoothstep(.0,.035,abs(fract(a.y*18./PI)-.5)) ;
  vec3 claro = mix(vec3(1.), vec3(.62,.78,.88), uNoche);
  vec3 oscuro = mix(vec3(.56,.755,.865), vec3(.075,.155,.235), uNoche);
  vec3 cuerpo = mix(oscuro, claro, clamp(tubo*(.30+.60*haciaSol) + .22*smoothstep(.2,-.9,x),0.,1.));
  cuerpo *= mix(.90,1.,juntas);
  float bruma = mix(.60,.10, smoothstep(.0,.30,rd.y));
  vec3 fondo = bajoCielo(vec3(rd.x, .02, rd.z));
  c = mix(c, mix(cuerpo, fondo, bruma), aro*.97);
  float pulso = pow(.5+.5*cos(abs(a.y)*2. - uT*1.35), 10.);
  vec3 encendido = mix(vec3(.20,.80,.98), vec3(.45,1.,.95), uNoche);
  vec3 apagado = mix(c*.93, c*1.25, uNoche);
  vec3 cf = mix(apagado, mix(encendido, vec3(1.), .30+.70*pulso), uAnillo);
  c = mix(c, cf, fil*mix(.55,1.,uAnillo));
  float halo = exp(-abs(a.x-R+g*2.15)*mix(60.,34.,uNoche)/(R/.4));
  c += encendido*halo*uAnillo*(.16+.30*pulso)*mix(.62,1.05,uNoche)*(1.-.5*c);
  // Donde el sol asoma detrás del aro, un destello.
  vec2 q = rd.xy/rd.z - solDir().xy/solDir().z;
  float cruz = exp(-abs(q.x)*230.)*exp(-abs(q.y)*24.) + exp(-abs(q.y)*230.)*exp(-abs(q.x)*24.);
  c += mix(vec3(1.,.97,.86), vec3(.75,.92,1.), uNoche)*(cruz*.42 + exp(-dot(q,q)*6400.)*.8)*mix(.80,.7,uNoche)*(1.-.35*c);
  return c;
}

float alturaIsla(float x){
  float R = uRadioAnillo;
  float e = 0.;
  float a = (x + R*1.02)/.150, b = (x - R*1.03)/.120, d = (x + R*1.52)/.10;
  e = max(e, .0265*exp(-a*a*1.7));
  e = max(e, .0205*exp(-b*b*1.7));
  e = max(e, .0120*exp(-d*d*1.7));
  float borde = smoothstep(.0018,.010,e);
  float copa = azar(vec2(x*330.,3.))*.55 + azar(vec2(x*760.,9.))*.45;
  return e*borde + borde*copa*.0040 - .0005;
}
vec3 islas(vec3 rd, vec3 c, float suave){
  if(rd.z < .2) return c;
  float x = rd.x/rd.z, y = rd.y/rd.z;
  if(y > .045) return c;
  float h = alturaIsla(x);
  float w = fwidth(y)*1.2 + suave*.004 + .0003;
  float m = smoothstep(-w, w, h - y)*step(.0008,h);
  if(m <= 0.) return c;
  float v = clamp(y/max(h,.001), 0., 1.);
  float mota = azar(vec2(x*420., y*560.));
  float ladera = clamp((alturaIsla(x-.004)-h)*70. + .5, 0., 1.);
  vec3 dia = mix(vec3(.330,.585,.330), vec3(.620,.815,.380), clamp(v*.75+ladera*.45+mota*.25-.15,0.,1.));
  dia = mix(dia, vec3(.93,.95,.86), smoothstep(.16,.04,v)*.8);
  vec3 noc = mix(vec3(.030,.095,.110), vec3(.085,.220,.200), clamp(v*.7+mota*.3,0.,1.));
  // Cúpulas blancas diminutas: dan la escala del anillo.
  float dom = 0.;
  for(int i=0;i<3;i++){
    float k = float(i);
    vec2 pc = vec2(-uRadioAnillo*1.02 + (k-1.)*.021 + .006, .0098 + .0035*k);
    if(i==2) pc = vec2(uRadioAnillo*1.03 - .012, .0125);
    dom = max(dom, smoothstep(w,-w, length((vec2(x,y)-pc)*vec2(1.,1.15)) - .0046));
  }
  float luces = step(.93, azar(vec2(floor(x*520.),5.)))*smoothstep(.35,.10,v)*smoothstep(.02,.08,v);
  vec3 col = mix(dia, noc + luces*vec3(1.,.82,.45), uNoche);
  col = mix(col, mix(vec3(.97,.995,1.), vec3(.62,.93,.92), uNoche), dom*.92);
  col = mix(col, bajoCielo(vec3(rd.x,.015,rd.z)), mix(.30,.18,uNoche));
  return mix(c, col, m);
}
`;

export const VERTICE_LLENO = `#version 300 es
in vec2 aPos;
void main(){ gl_Position = vec4(aPos, 0., 1.); }`;

/** Fondo: cielo, anillo, islas y mar con reflejos de las burbujas. */
export const FRAG_MUNDO = CABEZA + `
uniform vec4 uEsf[${MAX_ESFERAS}];
uniform vec4 uTinte[${MAX_ESFERAS}];
uniform int uN;
uniform vec4 uOnda;      // x, z del centro; fuerza; edad
uniform vec4 uGotas[${MAX_ANILLOS}]; // x, z, fuerza, edad de cada gota que cayó
uniform int uNGotas;
out vec4 sale;
` + CIELO + `
vec3 cieloEntero(vec3 rd, int oct, float suave){
  vec3 c = bajoCielo(rd);
  c = estrellas(rd, c);
  c = cintas(rd, c);
  c = sol(rd, c);
  if(oct > 0) c = nubes(rd, c, oct);
  c = anillo(rd, c, suave);
  c = islas(rd, c, suave);
  return c;
}
float altura(vec2 p){
  float a = azar(p*.55 + vec2(uT*.10, uT*.16));
  float b = azar(p*1.35 + vec2(-uT*.22, uT*.18) + 40.);
  float c = azar(p*vec2(3.1,5.2) + vec2(uT*.34, -uT*.30) + 90.);
  float d = azar(p*vec2(7.5,15.) + vec2(-uT*.50, uT*.42) + 23.);
  return a*.56 + b*.25 + c*.125 + d*.065;
}
void main(){
  vec3 rd = rayo(gl_FragCoord.xy);
  vec3 c;
  if(rd.y > 0.){
    c = cieloEntero(rd, 5, 0.);
  } else {
    float t = uCam.y/max(-rd.y, 1e-4);
    vec3 pos = uCam + rd*t;
    float lejos = 1./(1. + t*.055);
    vec2 e = vec2(.035 + t*.012, 0.);
    float h0 = altura(pos.xz);
    vec2 gr = vec2(altura(pos.xz+e.xy)-h0, altura(pos.xz+e.yx)-h0)/e.x;
    // Ondas que nacen debajo de la burbuja principal.
    vec2 dv = pos.xz - uOnda.xy; float dl = length(dv)+1e-3;
    float ola = sin(dl*5.2 - uT*2.1)*exp(-dl*.62)*.16;
    float frente = exp(-pow((dl - uOnda.w*3.2)*1.5, 2.))*exp(-uOnda.w*.9)*uOnda.z;
    gr += dv/dl*(ola + frente*cos((dl-uOnda.w*3.2)*7.)*1.4);
    for(int i=0;i<uNGotas;i++){
      vec2 dg = pos.xz - uGotas[i].xy; float lg = length(dg)+1e-3, f = lg - .08 - uGotas[i].w*.85;
      gr += dg/lg*cos(f*15.)*exp(-f*f*34.)*exp(-uGotas[i].w*2.1)*uGotas[i].z;
    }
    float fuerza = mix(.085, .115, uNoche)*lejos;        // de día el mar está más tranquilo
    vec3 n = normalize(vec3(-gr.x*fuerza, 1., -gr.y*fuerza));
    vec3 r = reflect(rd, n); r.y = abs(r.y) + .002; r = normalize(r);
    float mu = max(dot(-rd, n), 0.);
    float F = .03 + .97*pow(1.-mu, 4.2);
    vec3 cr = cieloEntero(r, 3, .35);
    // Reflejo de cada burbuja.
    for(int i=0;i<uN;i++){
      vec3 oc = pos - uEsf[i].xyz; float R = uEsf[i].w;
      float b = dot(oc, r), q = b*b - dot(oc,oc) + R*R;
      if(q > 0. && b < 0.){
        float m = sqrt(q)/R;                             // 1 en el centro del reflejo, 0 en la orilla
        float entra = smoothstep(0., .34, m);
        float centro = smoothstep(.42,.86,m)*uTinte[i].a;
        vec3 vidrio = mix(vec3(.93,.985,1.), vec3(.42,.80,.82), uNoche);
        cr = mix(cr, vidrio, entra*(1.-m)*mix(.46,.34,uNoche));
        cr = mix(cr, mix(uTinte[i].rgb, vidrio, .35), centro*mix(.55,.62,uNoche));
      }
    }
    vec3 hondoDia = mix(vec3(.150,.590,.690), vec3(.335,.735,.835), smoothstep(1.,16.,t));
    vec3 hondoNoc = mix(vec3(.010,.085,.125), vec3(.030,.165,.225), smoothstep(1.,16.,t));
    vec3 hondo = mix(hondoDia, hondoNoc, uNoche);
    hondo += mix(vec3(.05,.10,.09), vec3(.0,.055,.055), uNoche)*(h0-.45);
    c = mix(hondo, cr, clamp(F,0.,1.));
    // Destellos del sol sobre el agua.
    // Camino de luz hacia el sol: se mide por separado de lado y de alto para que se alargue hacia el horizonte.
    vec3 sd = solDir();
    float deLado = (r.x/max(r.z,.05) - sd.x/sd.z)*7.5, deAlto = (r.y/max(r.z,.05) - sd.y/sd.z)*2.6;
    float chispa = smoothstep(.55,.80, azar(pos.xz*vec2(9.,22.)*lejos + vec2(uT*.7,-uT*.5)));
    float br = exp(-deLado*deLado - deAlto*deAlto)*(.10 + .62*chispa);
    c += mix(vec3(1.,.97,.88), vec3(.60,.92,1.), uNoche)*br*(1.-.35*c);
    c = mix(c, bajoCielo(vec3(rd.x,.01,rd.z)), smoothstep(26.,120.,t)*.55);
  }
  sale = vec4(c, 1.);
}`;

/** Pasa el fondo a la pantalla con un velo de grano para que los degradados no hagan bandas. */
export const FRAG_PASO = `#version 300 es
precision highp float;
uniform sampler2D uMundo; uniform vec2 uRes; uniform float uT;
out vec4 sale;
void main(){
  vec2 uv = gl_FragCoord.xy/uRes;
  vec3 c = texture(uMundo, uv).rgb;
  float g = fract(sin(dot(gl_FragCoord.xy + fract(uT)*61., vec2(12.9898,78.233)))*43758.5453);
  sale = vec4(c + (g-.5)/255.*1.6, 1.);
}`;

export const VERTICE_ESFERA = `#version 300 es
in vec2 aPos;
uniform vec4 uCaja;   // centro y medio lado, en coordenadas de recorte
void main(){ gl_Position = vec4(uCaja.xy + aPos*uCaja.zw, 0., 1.); }`;

/** Burbuja de cristal con una foto adentro, o membrana grande de jabón (uModo = 1). */
export const FRAG_ESFERA = CABEZA + `
uniform sampler2D uMundo;
uniform sampler2D uFoto;
uniform vec4 uP;          // centro y radio en el mundo
uniform mat3 uDef;        // deformación (estirar y aplastar), inversa
uniform int uModo;
uniform float uHayFoto;
uniform float uBrillo;    // 0 dormida .. 1 presente
uniform float uAlfa;
uniform float uNiebla;    // vapor dentro de la membrana: deja leer lo que va encima
uniform vec4 uRotura;     // por dónde se rompe la membrana y cuánto lleva abierto (0 = entera)
uniform vec3 uAro;        // color del aro de estado
uniform float uAroFuerza;
uniform vec4 uOndas[4];   // dirección y edad de cada golpe en la membrana
uniform vec2 uMirada;     // leve paralaje de la foto
out vec4 sale;

vec3 pelicula(float mu, float d){
  float ct = sqrt(1. - (1.-mu*mu)/1.7689);
  return .5 - .5*cos(6.28318*2.66*d*ct/vec3(650.,532.,450.));
}
float caja(vec2 p, vec2 b, float r){ vec2 q = abs(p)-b+r; return length(max(q,0.)) + min(max(q.x,q.y),0.) - r; }
// Reflejo de una ventana de luz: da el brillo curvo y nítido del cristal.
float ventana(vec3 r, vec3 L, vec2 lado, float borde){
  vec3 X = normalize(cross(vec3(0.,1.,0.), L)), Y = cross(L, X);
  float w = dot(r, L); if(w <= .05) return 0.;
  vec2 p = vec2(dot(r,X), dot(r,Y))/w;
  return smoothstep(borde, -borde, caja(p, lado, .16))*clamp(.55 + p.y*.9, 0., 1.);
}
void main(){
  vec3 rd = rayo(gl_FragCoord.xy);
  vec3 oc = uDef*(uCam - uP.xyz)/uP.w, d = uDef*rd/uP.w;
  float a = dot(d,d), b = dot(oc,d), q = b*b - a*(dot(oc,oc)-1.);
  float s = q/(a*1.);                                   // 1 en el centro, 0 en el borde
  float av = fwidth(s);
  // Halo de estado por fuera del cristal.
  float fuera = length(cross(normalize(d), oc)) - 1.;
  vec4 halo = vec4(uAro, 1.)*exp(-max(fuera,0.)*9.)*uAroFuerza*.55*step(0.,fuera);
  if(q <= 0.){ sale = vec4(halo.rgb*uAlfa, halo.a*uAlfa*.0 + max(halo.r,max(halo.g,halo.b))*uAlfa*.35); return; }
  float cubre = clamp(s/max(av,1e-5), 0., 1.);
  float t1 = (-b - sqrt(q))/a, t2 = (-b + sqrt(q))/a;
  vec3 l1 = oc + d*t1, l2 = oc + d*t2;                  // puntos de entrada y salida, en esfera unidad
  vec3 n = normalize(transpose(uDef)*l1), nb = normalize(transpose(uDef)*l2);
  vec3 p1 = uCam + rd*t1, p2 = uCam + rd*t2;

  // Ondas que recorren la piel tras un golpe.
  float mov = 0.;
  for(int i=0;i<4;i++){
    float edad = uOndas[i].w; if(edad < 0. || edad > 3.) continue;
    float ang = acos(clamp(dot(l1, uOndas[i].xyz), -1., 1.));
    float f = ang - edad*2.1;
    mov += sin(f*13.)*exp(-f*f*9.)*exp(-edad*1.25);
  }
  vec3 tangente = normalize(cross(n, vec3(.31,.93,.17)));
  n = normalize(n + tangente*mov*(uModo == 1 ? .16 : .05));

  float mu = clamp(dot(-rd, n), 0., 1.), mub = clamp(dot(rd, nb), 0., 1.);
  float F = pow(1.-mu, 3.2);
  vec2 nv = (transpose(uBase)*n).xy;
  vec2 uv = gl_FragCoord.xy/uRes;
  float asp = uRes.x/uRes.y;
  vec3 r = reflect(rd, n);
  vec3 S = solDir();
  vec3 blanco = mix(vec3(1.), vec3(.86,.97,1.), uNoche);

  vec3 L1 = normalize(uBase*vec3(-.62,.78,-.55));
  vec3 L2 = normalize(uBase*vec3(.55,-.80,-.42));

  if(uModo == 1){
    // ---------- La membrana: casi invisible en el centro, irisada en la orilla ----------
    float remolino = fbm(l1.xy*1.5 + vec2(uT*.025, -uT*.018) + l1.z, 4);
    float grueso = 250. + 230.*(.5-.5*l1.y) + 210.*(remolino-.5) + mov*150.;
    vec3 pf = pelicula(mu, grueso);
    float remB = fbm(l2.xy*1.7 - vec2(uT*.02, uT*.022) + 9., 3);
    vec3 pb = pelicula(mub, 280. + 210.*(.5-.5*l2.y) + 190.*(remB-.5));
    float orB = pow(1.-mub, 3.4);
    vec2 corre = -nv*pow(1.-mu, 2.6)*.085*vec2(1./asp,1.);
    vec3 fondo = textureLod(uMundo, uv + corre, 0.).rgb;
    vec3 c = fondo;
    // Lo que queda bajo el agua se ve a través de ella.
    float seca1 = smoothstep(-.05,.02, p1.y), seca2 = smoothstep(-.05,.02, p2.y);
    vec3 irisF = mix(vec3(1.), pf*1.45, mix(.62,.80,uNoche));
    vec3 irisB = mix(vec3(1.), pb*1.45, .70);
    float kf = (F*.72 + .035)*mix(.38,1.,seca1);
    float kb = (orB*.40 + .015)*mix(.25,1.,seca2);
    c = mix(c, c*mix(vec3(1.),irisB,.55) + irisB*mix(.10,.16,uNoche), kb);
    c = mix(c, mix(irisF, blanco, .22)*mix(.98,.80,uNoche), kf);
    float v1 = ventana(r, L1, vec2(.62,.40), .035);
    float v2 = ventana(reflect(rd,-nb), L1, vec2(.62,.40), .05);
    c += blanco*(v1*mix(.24,.30,uNoche)*seca1 + v2*mix(.035,.07,uNoche)*seca2)*mix(1.,.68,uNoche);
    c += mix(vec3(1.,.97,.88), vec3(.7,.95,1.), uNoche)*pow(max(dot(r,S),0.), 46.)*.62*seca1;
    // Línea donde la burbuja toca el agua, por delante y por detrás.
    float an1 = fwidth(p1.y), an2 = fwidth(p2.y);
    float raya = smoothstep(an1*2.6+.010,0.,abs(p1.y-.004))*.85 + smoothstep(an2*2.4+.008,0.,abs(p2.y-.004))*.45;
    c = mix(c, blanco, clamp(raya,0.,1.)*mix(.92,.55,uNoche));
    c += irisF*max(mov,0.)*.10;
    float borde = exp(-s*34.)*.55;
    c = mix(c, blanco, borde*mix(.75,.55,uNoche)*mix(.45,1.,seca1));
    c = mix(c, mix(vec3(.965,.99,1.), vec3(.03,.11,.18), uNoche), uNiebla*smoothstep(.02,.55,s));
    // Al reventar, el agujero crece desde un punto y la orilla se recoge brillando.
    if(uRotura.w > 0.){
      float falta = acos(clamp(dot(normalize(l1), uRotura.xyz), -1., 1.)) + (remolino-.5)*.7 - uRotura.w*3.9;
      c = mix(c, vec3(1.), exp(-falta*falta*260.)*.85);
      cubre *= smoothstep(-.03, .02, falta);
    }
    sale = vec4(c, 1.)*cubre*uAlfa;
    return;
  }

  // ---------- Burbuja con una persona adentro ----------
  vec3 alCentro = normalize(uP.xyz - uCam), derecha = normalize(cross(vec3(0.,1.,0.), alCentro));
  vec2 g = vec2(dot(n, derecha), dot(n, cross(alCentro, derecha)));   // -1..1 en la cara, de frente aunque esté en la orilla
  float rr = sqrt(max(1.-mu*mu, 0.));
  vec2 corre = -g*pow(rr, 3.)*.16*uP.w/length(uCam-uP.xyz)/TAN*vec2(1./asp,1.)*1.6;
  vec3 fondo = textureLod(uMundo, uv + corre, 1.2*rr).rgb;
  vec3 vidrio = mix(fondo, blanco, mix(.16,.07,uNoche));
  vidrio *= mix(vec3(1.), vec3(.86,.965,1.), .6*rr);
  vec3 c = vidrio;
  // La foto flota adentro, un poco agrandada por el cristal.
  vec2 gf = g*(.90+.16*rr*rr) + uMirada*.05*(1.-rr);
  float rf = length(gf);
  float limite = .91;
  float mf = smoothstep(limite+.018, limite-.018, rf);
  vec2 ft = gf/limite*.5 + .5;
  vec3 foto = texture(uFoto, vec2(ft.x, 1.-ft.y), -.5).rgb;
  float gris = dot(foto, vec3(.30,.55,.15));
  foto = mix(mix(vec3(gris), foto, .62)*.75 + fondo*.28, foto, uBrillo);
  foto *= mix(1.02,.88, smoothstep(.62,limite,rf));
  c = mix(c, foto, mf*uHayFoto*mix(.55,1.,uBrillo));
  // Canto del cristal: claro arriba, luz de agua abajo.
  float canto = smoothstep(limite-.01, 1., rr);
  float pulido = exp(-pow((rf-limite)*46., 2.));
  c = mix(c, blanco, pulido*.55*uHayFoto);
  vec3 iris = pelicula(mu, 330. + 160.*(.5-.5*g.y) + 90.*(azar(g*2.+uT*.05)-.5));
  c = mix(c, mix(blanco, iris*1.35, .45), F*mix(.70,.62,uNoche));
  vec2 s2 = normalize(vec2(.62,.78));
  float abajo = smoothstep(.35,1., dot(g, -s2));
  c += mix(vec3(.55,.93,1.), vec3(.30,.95,.90), uNoche)*abajo*canto*.55;
  c += blanco*abajo*smoothstep(.80,.97,rr)*.30;
  float v1 = ventana(r, L1, vec2(.52,.34), .03);
  float v2 = ventana(r, L2, vec2(.40,.16), .06);
  // Sobre la foto el reflejo apenas se nota: si no, tapa una cara.
  c = mix(c, blanco, v1*mix(.62,.42,uNoche)*(1. - .6*mf*uHayFoto));
  c += blanco*v2*.16;
  c += mix(vec3(1.,.97,.88), vec3(.7,.95,1.), uNoche)*pow(max(dot(r,S),0.), 38.)*.85;
  c = mix(c, blanco, exp(-s*26.)*.60);
  // Aro de estado, pegado al canto por dentro.
  float ar = exp(-pow((rr-.93)*17., 2.));
  c = mix(c, mix(uAro, vec3(1.), .25), ar*uAroFuerza*.85);
  float opaca = mix(.62, 1., uBrillo);
  sale = vec4(c, 1.)*cubre*uAlfa*mix(opaca, 1., canto*.6);
}`;

/** Hilos de luz entre burbujas. */
export const VERTICE_HILO = `#version 300 es
in vec3 aPunto;    // x, y en recorte; lado
in float aLargo;
out float vLado; out float vLargo;
void main(){ vLado = aPunto.z; vLargo = aLargo; gl_Position = vec4(aPunto.xy, 0., 1.); }`;
export const FRAG_HILO = `#version 300 es
precision highp float;
in float vLado; in float vLargo;
uniform float uT; uniform vec3 uColor; uniform float uFuerza; uniform float uTrafico; uniform float uNoche;
out vec4 sale;
void main(){
  float nucleo = exp(-vLado*vLado*26.), velo = exp(-vLado*vLado*3.6);
  float punta = smoothstep(0.,.16,vLargo)*smoothstep(1.,.84,vLargo);
  float va = pow(.5+.5*cos((vLargo*2.6 - uT*.62)*6.28318), 26.);
  float viene = pow(.5+.5*cos((vLargo*2.6 + uT*.47 + .37)*6.28318), 26.);
  float luz = nucleo*(.42 + 1.6*(va+viene*.8)*uTrafico) + velo*(.13 + .5*(va+viene)*uTrafico);
  vec3 c = mix(uColor, vec3(1.), nucleo*(.45+.5*(va+viene)*uTrafico));
  // De día la luz blanca se perdería en el cielo: el hilo es claro y lo que corre es azul.
  float corre = clamp((va+viene)*uTrafico, 0., 1.);
  c = mix(mix(mix(uColor, vec3(1.), .42), vec3(.0,.50,.86), corre), c, uNoche);
  luz = mix(nucleo*.80 + velo*(.12 + .62*corre), luz, uNoche);
  float al = clamp(luz*punta*uFuerza, 0., 1.);
  sale = vec4(c*al, al*mix(1.,.30,uNoche));
}`;


/** Gotas sueltas: cuentas de agua que voltean lo que tienen detrás. */
export const VERTICE_GOTA = `#version 300 es
in vec4 aGota;     // x, y en recorte; tamaño en puntos; opacidad
out float vAlfa;
void main(){ vAlfa = aGota.w; gl_PointSize = aGota.z; gl_Position = vec4(aGota.xy, 0., 1.); }`;
export const FRAG_GOTA = `#version 300 es
precision highp float;
in float vAlfa;
uniform sampler2D uMundo; uniform vec2 uRes; uniform float uNoche;
out vec4 sale;
void main(){
  vec2 p = gl_PointCoord*2.-1.; float rr = dot(p,p);
  if(rr > 1.) discard;
  float canto = pow(rr, 2.2);
  vec2 uv = gl_FragCoord.xy/uRes + vec2(-p.x, p.y)*.045*vec2(uRes.y/uRes.x, 1.);
  vec3 c = textureLod(uMundo, uv, 1.5).rgb;
  vec3 blanco = mix(vec3(1.), vec3(.72,.95,1.), uNoche);
  c = mix(c, blanco, canto*.62);
  c *= 1. - .22*smoothstep(.2,.9,-p.y)*(1.-canto);
  c += blanco*exp(-dot(p-vec2(-.34,-.40),p-vec2(-.34,-.40))*16.)*.9;
  c += blanco*exp(-dot(p-vec2(.30,.46),p-vec2(.30,.46))*9.)*.28;
  float a = smoothstep(1.,.80,rr)*vAlfa;
  sale = vec4(c*a, a);
}`;
