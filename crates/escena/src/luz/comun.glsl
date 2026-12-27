uniform vec2 uOrigen;      // esquina de la zona, en píxeles
uniform vec2 uRes;
uniform float uT;
uniform float uNoche;
uniform vec3 uCam;
uniform mat3 uBase;
uniform float uAnillo;
uniform float uRadioAnillo;
uniform sampler2D uRuido;
const float TAN = .3640;
const float PI = 3.14159265;

vec2 pixel(){ return gl_FragCoord.xy - uOrigen; }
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
