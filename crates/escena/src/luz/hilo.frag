in float vLado; in float vLargo;
uniform float uT; uniform vec3 uColor; uniform float uFuerza; uniform float uTrafico; uniform float uNoche;
uniform vec4 uLetreros[24]; // centro y medios lados de cada nombre, en pixeles
uniform float uPunto;
out vec4 sale;
// Detras de un nombre el hilo queda tenue, para que se lea y se vea que sigue; a 4 puntos ya va entero.
float libre(){
  float l = 1.;
  for(int i=0;i<24;i++){
    vec4 c = uLetreros[i]; if(c.z <= 0.) break;
    l = min(l, smoothstep(0., 4., length(max(abs(gl_FragCoord.xy-c.xy)-c.zw, 0.))/uPunto));
  }
  return mix(.22, 1., l);
}
void main(){
  float nucleo = exp(-vLado*vLado*26.), velo = exp(-vLado*vLado*3.6);
  float punta = smoothstep(0.,.16,vLargo)*smoothstep(1.,.84,vLargo);
  float va = pow(.5+.5*cos((vLargo*2.6 - uT*.62)*6.28318), 26.);
  float viene = pow(.5+.5*cos((vLargo*2.6 + uT*.47 + .37)*6.28318), 26.);
  float luz = nucleo*(.42 + 1.6*(va+viene*.8)*uTrafico) + velo*(.13 + .5*(va+viene)*uTrafico);
  // Un color cálido sumado al azul del fondo se vuelve gris: para que el ámbar se lea, tapa más y blanquea menos.
  float calido = clamp((uColor.r - uColor.b)*2., 0., 1.);
  vec3 tono = uColor*mix(vec3(1.), mix(vec3(1.,.80,.42), vec3(1.,.90,.62), uNoche), calido);
  vec3 c = mix(tono, vec3(1.), nucleo*(.45+.5*(va+viene)*uTrafico)*mix(1., .5, calido));
  luz *= mix(1.75, 1., uNoche);
  c = mix(mix(c, vec3(1.), .25*(1.-calido)), c, uNoche);
  float al = clamp(luz*punta*uFuerza, 0., 1.);
  vec4 claro = vec4(c*al, al*mix(.96, mix(.30,.85,calido), uNoche));

  // Sobre el cielo de día la luz clara no se ve: el hilo directo es agua honda, y lo claro son las cuentas.
  // Entre cristal y cristal hay poco trecho: las puntas se apagan en menos de lo que ocupan de noche.
  float corta = smoothstep(0.,.05,vLargo)*smoothstep(1.,.95,vLargo);
  vec2 paso = fract(vec2(vLargo*2.6 - uT*.62, vLargo*2.6 + uT*.47 + .37) + .5) - .5;
  vec2 lejos = paso*paso*90. + vLado*vLado*8.;
  float cuenta = max(smoothstep(1.,.3,lejos.x), smoothstep(1.,.3,lejos.y))*(.75+.25*uTrafico);
  float aVelo = .40*smoothstep(1.,.45,abs(vLado));
  float aNucleo = .92*smoothstep(.36,.20,abs(vLado));
  float aCuenta = clamp(cuenta, 0., 1.)*smoothstep(0.,.02,uTrafico);
  vec4 honda = vec4(vec3(.220,.741,.941)*aVelo, aVelo);
  honda = vec4(vec3(.043,.463,.671)*aNucleo, aNucleo) + honda*(1.-aNucleo);
  honda = vec4(vec3(aCuenta), aCuenta) + honda*(1.-aCuenta);
  honda *= corta*min(uFuerza, 1.);
  sale = mix(claro, honda, (1.-uNoche)*(1.-calido))*libre();
}
