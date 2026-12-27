// Un rectángulo sin vértices: `uCaja` va de 0 a 1 sobre el cuadro, desde abajo a la izquierda.
uniform vec4 uCaja;
out vec2 vEn;
void main() {
    vEn = vec2(gl_VertexID & 1, gl_VertexID >> 1);
    gl_Position = vec4(mix(uCaja.xy, uCaja.zw, vEn) * 2.0 - 1.0, 0.0, 1.0);
}
