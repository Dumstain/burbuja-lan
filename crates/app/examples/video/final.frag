// El último paso: el fundido, y la imagen de cabeza para que al leerla el primer renglón sea el de arriba. El grano, menor a un
// nivel de color y siempre en el mismo sitio, evita que el cielo haga escalones al guardarse en ocho bits.
uniform sampler2D uImagen;
uniform vec4 uVelo;
uniform float uAlto;
out vec4 sale;
void main() {
    ivec2 en = ivec2(gl_FragCoord.x, uAlto - gl_FragCoord.y);
    vec3 c = mix(texelFetch(uImagen, en, 0).rgb, uVelo.rgb, uVelo.a);
    float g = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
    sale = vec4(c + (g - 0.5) / 255.0, 1.0);
}
