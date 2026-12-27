// Un título ya escrito al doble de tamaño. Cuatro muestras: así puede moverse menos de un píxel sin que la letra tiemble.
uniform sampler2D uImagen;
uniform float uAlfa;
in vec2 vEn;
out vec4 sale;
void main() {
    vec2 d = 0.5 / vec2(textureSize(uImagen, 0));
    vec4 c = texture(uImagen, vEn + d) + texture(uImagen, vEn - d)
           + texture(uImagen, vEn + vec2(d.x, -d.y)) + texture(uImagen, vEn + vec2(-d.x, d.y));
    sale = c * 0.25 * uAlfa;
}
