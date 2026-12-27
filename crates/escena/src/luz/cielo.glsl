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
  float az = rd.x/max(rd.z,.05), h = rd.y;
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
  float banco = 1. - smoothstep(.015,.26,h);
  float d = smoothstep(.50,.86, n + .40*banco - .03);
  if(d <= 0.) return c;
  float m = fbm(p + vec2(.10,.42), max(oct-2,2));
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

// `px` es lo que mide un píxel en tangentes. No se usa fwidth: aquí se llega por ramas distintas en píxeles vecinos (cielo o
// mar) y ahí la derivada no está definida; en algunas gráficas salía una raya en el horizonte.
vec3 anillo(vec3 rd, vec3 c, float suave, float px){
  if(rd.z < .05) return c;
  vec2 a = polarAnillo(rd);
  float R = uRadioAnillo, g = .0088*R/.4;
  float x = (a.x - R)/g;                         // -1..1 dentro del aro principal
  float da = px*(abs(sin(a.y)) + abs(cos(a.y)));
  float w = max(da/g, .06) + suave;
  float aro = smoothstep(1.+w,1.-w,abs(x));
  float xi = (a.x - R + g*2.15)/(g*.30);         // filamento interior: el puente
  float wi = max(da/(g*.30), .2) + suave*3.;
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
vec3 islas(vec3 rd, vec3 c, float suave, float px){
  if(rd.z < .2) return c;
  float x = rd.x/rd.z, y = rd.y/rd.z;
  if(y > .045) return c;
  float h = alturaIsla(x);
  float w = px*1.2 + suave*.004 + .0003;
  // Donde la isla se acaba se desvanece, tanto como borroso va: cortada de golpe deja una raya en el reflejo.
  float m = smoothstep(-w, w, h - y)*smoothstep(.0004, .0012 + w, h);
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
