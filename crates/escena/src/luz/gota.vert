in vec2 aPos;
in vec2 aDentro;
in vec2 aTipo;     // 0 gota, 1 anillo en el agua; fuerza
out vec2 vDentro; out vec2 vTipo; out vec2 vUv;
void main(){ vDentro = aDentro; vTipo = aTipo; vUv = aPos*.5 + .5; gl_Position = vec4(aPos, 0., 1.); }
