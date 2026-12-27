// Achica la imagen en un solo sentido con un filtro de Lanczos del ancho justo: cada píxel del video promedia los del lienzo que
// le tocan, esté donde esté la cámara. Se usa dos veces, una a lo ancho y otra a lo alto.
uniform sampler2D uImagen;
uniform vec2 uEje;
uniform vec3 uTramo; // dónde empieza el recorte, cuántos píxeles del lienzo por píxel del video, y dónde acaba el dibujo
out vec4 sale;

const float PI = 3.14159265;
const float VUELTAS = 2.0;

float peso(float x) {
    x = abs(x);
    if (x < 1e-4) return 1.0;
    if (x >= VUELTAS) return 0.0;
    return VUELTAS * sin(PI * x) * sin(PI * x / VUELTAS) / (PI * PI * x * x);
}

void main() {
    ivec2 aqui = ivec2(gl_FragCoord.xy);
    bool acostado = uEje.x > 0.5;
    float centro = uTramo.x + (acostado ? gl_FragCoord.x : gl_FragCoord.y) * uTramo.y;
    float paso = max(uTramo.y, 1.0);
    int desde = int(ceil(centro - VUELTAS * paso - 0.5));
    int hasta = int(floor(centro + VUELTAS * paso - 0.5));
    int tope = int(uTramo.z + 0.5) - 1;
    vec3 suma = vec3(0.0);
    float total = 0.0;
    for (int i = desde; i <= hasta; i++) {
        float k = peso((float(i) + 0.5 - centro) / paso);
        int j = clamp(i, 0, tope);
        suma += k * texelFetch(uImagen, acostado ? ivec2(j, aqui.y) : ivec2(aqui.x, j), 0).rgb;
        total += k;
    }
    sale = vec4(clamp(suma / total, 0.0, 1.0), 1.0);
}
