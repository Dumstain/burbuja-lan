in vec2 vDentro; in vec2 vTipo; in vec2 vUv;
uniform sampler2D uMundo; uniform float uNoche;
out vec4 sale;
void main(){
  float r = length(vDentro);
  if(r >= 1.) discard;
  vec3 blanco = mix(vec3(1.), vec3(.80,.96,1.), uNoche);
  if(vTipo.x > .5){
    float x = (r - .80)/.13, y = (r - .46)/.10;
    float a = (exp(-x*x) + .45*exp(-y*y))*vTipo.y*mix(.85,.60,uNoche);
    sale = vec4(blanco*a, a);
    return;
  }
  // Una gota voltea lo que tiene detrás: cielo abajo y agua arriba.
  vec3 c = textureLod(uMundo, clamp(vUv - vDentro*vec2(.05,.11), .002, .998), 1.).rgb;
  c = mix(c, blanco, .20 + .55*pow(r, 5.));
  c = mix(c, c*vec3(.55,.80,.92), smoothstep(.1,.9,vDentro.y)*.55*(1.-uNoche*.5));
  c += blanco*exp(-dot(vDentro-vec2(-.30,.38), vDentro-vec2(-.30,.38))*16.)*.9;
  c += mix(vec3(.45,.85,1.), vec3(.30,.95,.90), uNoche)*smoothstep(.25,.95,-vDentro.y)*.35;
  sale = vec4(c, 1.)*smoothstep(1., .80, r)*vTipo.y;
}
