uniform sampler2D uMundo;
uniform sampler2D uFoto;
uniform vec4 uP;          // centro y radio en el mundo
uniform mat3 uDef;        // deformación (estirar y aplastar), inversa
uniform int uModo;
uniform float uHayFoto;
uniform float uBrillo;    // 0 dormida .. 1 presente
uniform float uAlfa;
uniform float uResalte;   // cursor encima
uniform vec3 uAro;        // color del aro de estado
uniform float uAroFuerza;
uniform vec4 uOndas[4];   // dirección y edad de cada golpe en la membrana
uniform vec2 uMirada;     // leve paralaje de la foto
uniform vec4 uRotura;     // desde dónde se rompe y hasta qué ángulo ya no hay película; negativo si está entera
uniform float uBoya;      // 1 si flota en el agua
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
// Cuánta película queda en este punto de la esfera, y qué tan cerca está de la orilla rota.
vec2 entera(vec3 l){
  if(uRotura.w < 0.) return vec2(1., 0.);
  float d = acos(clamp(dot(normalize(l), uRotura.xyz), -1., 1.)) - uRotura.w + azar(l.xy*4.5 + l.z*3.5)*.30;
  return vec2(smoothstep(0., .06, d), exp(-abs(d-.05)*16.));
}
void main(){
  vec3 rd = rayo(pixel());
  vec3 oc = uDef*(uCam - uP.xyz)/uP.w, d = uDef*rd/uP.w;
  float a = dot(d,d), b = dot(oc,d), q = b*b - a*(dot(oc,oc)-1.);
  float s = q/(a*1.);                                   // 1 en el centro, 0 en el borde
  float av = fwidth(s);
  // Halo de estado por fuera del cristal.
  float fuera = length(cross(normalize(d), oc)) - 1.;
  vec3 halo = uAro*exp(-max(fuera,0.)*9.)*uAroFuerza*.55;
  // De noche brilla; de día la luz sobre un cielo claro se haría blanca, así que tiñe.
  vec4 luz = vec4(halo, max(halo.r, max(halo.g, halo.b))*mix(.95,.35,uNoche))*uAlfa;
  if(q <= 0.){ sale = luz; return; }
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
  n = normalize(n + tangente*mov*.16);

  float mu = clamp(dot(-rd, n), 0., 1.), mub = clamp(dot(rd, nb), 0., 1.);
  float F = pow(1.-mu, 3.2);
  vec2 nv = (transpose(uBase)*n).xy;
  vec2 uv = pixel()/uRes;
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
    vec2 queda1 = entera(l1), queda2 = entera(l2);
    seca1 *= queda1.x; seca2 *= queda2.x;
    float kf = (F*.72 + .035)*mix(.38,1.,seca1)*queda1.x;
    float kb = (orB*.40 + .015)*mix(.25,1.,seca2)*queda2.x;
    c = mix(c, c*mix(vec3(1.),irisB,.55) + irisB*mix(.10,.16,uNoche), kb);
    c = mix(c, mix(irisF, blanco, .22)*mix(.98,.80,uNoche), kf);
    float v1 = ventana(r, L1, vec2(.62,.40), .035);
    float v2 = ventana(reflect(rd,-nb), L1, vec2(.62,.40), .05);
    c += blanco*(v1*mix(.24,.30,uNoche)*seca1 + v2*mix(.035,.07,uNoche)*seca2)*mix(1.,.68,uNoche);
    c += mix(vec3(1.,.97,.88), vec3(.7,.95,1.), uNoche)*pow(max(dot(r,S),0.), 46.)*.62*seca1;
    // Línea donde la burbuja toca el agua, por delante y por detrás.
    float an1 = fwidth(p1.y), an2 = fwidth(p2.y);
    float raya = smoothstep(an1*2.6+.010,0.,abs(p1.y-.004))*.85*queda1.x + smoothstep(an2*2.4+.008,0.,abs(p2.y-.004))*.45*queda2.x;
    c = mix(c, blanco, clamp(raya,0.,1.)*mix(.92,.55,uNoche));
    c += irisF*max(mov,0.)*.10;
    float borde = exp(-s*34.)*.55*queda1.x;
    c = mix(c, blanco, borde*mix(.75,.55,uNoche)*mix(.45,1.,seca1));
    c = mix(c, uAro, uAroFuerza*pow(1.-mu, 2.6)*.75*(1.-uNoche));
    c += uAro*uAroFuerza*pow(1.-mu, 5.)*.55*uNoche;
    c = mix(c, blanco, max(queda1.y, queda2.y*.6)*.85);
    sale = vec4(c, 1.)*cubre*uAlfa*max(max(queda1.x, queda2.x), max(queda1.y, queda2.y)*.8);
    return;
  }

  // ---------- Burbuja con una persona adentro ----------
  vec2 g = nv;                                           // -1..1 en la cara
  float rr = sqrt(max(1.-mu*mu, 0.));
  vec2 corre = -g*pow(rr, 3.)*.16*uP.w/length(uCam-uP.xyz)/TAN*vec2(1./asp,1.)*1.6;
  vec3 fondo = textureLod(uMundo, uv + corre, 1.2*rr).rgb;
  vec3 vidrio = mix(fondo, blanco, mix(.16,.07,uNoche));
  vidrio *= mix(vec3(1.), vec3(.86,.965,1.), .6*rr);
  vec3 c = vidrio;
  // La foto flota adentro, un poco agrandada por el cristal.
  vec2 gf = g*(.90+.16*rr*rr) + uMirada*.05*(1.-rr);
  float rf = length(gf);
  float limite = .80;
  float mf = smoothstep(limite+.018, limite-.018, rf);
  vec2 ft = gf/limite*.5 + .5;
  vec3 foto = texture(uFoto, vec2(ft.x, 1.-ft.y)).rgb;
  float gris = dot(foto, vec3(.30,.55,.15));
  // Quien duerme pierde color y luz, no cuerpo: si se apagara con transparencia, de dia el cielo se la comeria.
  foto = mix(mix(vec3(gris), foto, .58)*mix(.74,.60,uNoche), foto, uBrillo);
  foto *= mix(1.03,.80, smoothstep(.45,.82,rf));
  foto += vec3(.10,.13,.14)*smoothstep(.2,1.,g.y)*(1.-rf);
  c = mix(c, foto, mf*uHayFoto);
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
  c += blanco*uResalte*(.05 + .22*F);
  // Una boya se ve contra el agua movida: necesita un poco más de cuerpo.
  float hay = mf*uHayFoto;
  float opaca = mix(.62 + .14*uBoya, 1., max(uBrillo, hay));
  // La parte de una boya que queda bajo el agua casi no se ve; donde la corta el agua hay una línea clara.
  float hundida = smoothstep(.012, -.03, p1.y)*uBoya;
  float raya = smoothstep(fwidth(p1.y)*1.6 + .016, 0., abs(p1.y))*uBoya;
  c = mix(c, blanco, raya*mix(.75,.45,uNoche));
  sale = vec4(c, 1.)*cubre*uAlfa*mix(opaca, 1., canto*.6)*(1. - mix(.55,.25,hay)*hundida);
  // La orilla suavizada deja ver el halo, no un hilo oscuro entre los dos.
  sale += luz*(1. - cubre);
}
