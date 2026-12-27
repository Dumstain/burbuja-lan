uniform sampler2D uMundo; uniform vec2 uOrigen; uniform vec2 uRes; uniform float uT; uniform float uVelo; uniform vec3 uColorVelo;
out vec4 sale;
void main(){
  vec2 uv = (gl_FragCoord.xy - uOrigen)/uRes;
  vec3 c = texture(uMundo, uv).rgb;
  if(uVelo > .001){
    // Igual de borroso con cualquier calidad; cuatro muestras para que no se vean los cuadros de una copia tan chica.
    vec2 tam = vec2(textureSize(uMundo, 0));
    float nivel = max(log2(tam.y/36.), 0.);
    vec2 d = .5*exp2(nivel)/tam;
    vec3 b = textureLod(uMundo, uv + d, nivel).rgb + textureLod(uMundo, uv - d, nivel).rgb
           + textureLod(uMundo, uv + vec2(d.x,-d.y), nivel).rgb + textureLod(uMundo, uv + vec2(-d.x,d.y), nivel).rgb;
    c = mix(c, b*.25*.55 + uColorVelo*.45, uVelo);
  }
  float g = fract(sin(dot(gl_FragCoord.xy + fract(uT)*61., vec2(12.9898,78.233)))*43758.5453);
  sale = vec4(c + (g-.5)/255.*1.6, 1.);
}
