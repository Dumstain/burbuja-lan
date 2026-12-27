uniform vec4 uEsf[MAX_ESFERAS];
uniform vec4 uTinte[MAX_ESFERAS];
uniform int uN;
uniform vec4 uOnda;      // x, z del centro; fuerza; edad
out vec4 sale;
//CIELO

vec3 cieloEntero(vec3 rd, int oct, float suave, float px){
  vec3 c = bajoCielo(rd);
  c = estrellas(rd, c);
  c = cintas(rd, c);
  c = sol(rd, c);
  if(oct > 0) c = nubes(rd, c, oct);
  c = anillo(rd, c, suave, px);
  c = islas(rd, c, suave, px);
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
  vec3 rd = rayo(pixel());
  float px = 2.*TAN/uRes.y;
  vec3 c;
  if(rd.y > 0.){
    c = cieloEntero(rd, 5, 0., px);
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
    // De día el mar está más tranquilo.
    gr *= mix(.085, .115, uNoche)*lejos;
    vec3 n = normalize(vec3(-gr.x, 1., -gr.y));
    vec3 r = reflect(rd, n); r.y = abs(r.y) + .002; r = normalize(r);
    float mu = max(dot(-rd, n), 0.);
    float F = .03 + .97*pow(1.-mu, 4.2);
    vec3 cr = cieloEntero(r, 3, .35, px*5.);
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
    // Dos capas giradas en sentidos contrarios y movidas por la propia ola: con una sola, los destellos salían como ladrillos.
    vec2 pc = (pos.xz + gr*2.2)*vec2(10.,21.)*lejos;
    float ch = azar(mat2(.89,.46,-.46,.89)*pc + vec2(uT*.7,-uT*.5)) + azar(mat2(.92,-.39,.39,.92)*pc*1.37 + vec2(-uT*.6,uT*.4) + 57.);
    float chispa = smoothstep(1.02,1.50, ch);
    float br = exp(-deLado*deLado - deAlto*deAlto)*(.10 + .62*chispa);
    c += mix(vec3(1.,.97,.88), vec3(.60,.92,1.), uNoche)*br*(1.-.35*c);
    c = mix(c, bajoCielo(vec3(rd.x,.01,rd.z)), smoothstep(26.,120.,t)*.55);
  }
  sale = vec4(c, 1.);
}
