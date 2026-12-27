in vec3 aPunto;    // x, y en recorte; lado
in float aLargo;
out float vLado; out float vLargo;
void main(){ vLado = aPunto.z; vLargo = aLargo; gl_Position = vec4(aPunto.xy, 0., 1.); }
