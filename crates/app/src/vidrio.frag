// Una caja redondeada de vidrio, con todo lo que la rodea. Se calcula en puntos, con el origen en el centro de la caja
// y la «y» hacia abajo. Los colores llegan y salen con el alfa premultiplicado.
precision highp float;
uniform vec4 u_caja;      // centro x, y y medio tamaño, en píxeles desde arriba a la izquierda
uniform vec3 u_escala;    // píxeles por punto, alto del framebuffer, opacidad
uniform float u_radio;
uniform vec4 u_paradas;   // dónde va cada color, de 0 arriba a 1 abajo
uniform vec4 u_color[4];
uniform vec4 u_filo;      // línea interior
uniform vec4 u_brillo;    // luz que entra desde abajo
uniform vec4 u_linea;     // línea exterior
uniform vec4 u_luz;       // resplandor redondo desde abajo, para las gemas
uniform vec4 u_sombra[3];
uniform vec4 u_medidas;   // ancho del filo, separación y ancho de la línea, desplazamiento del brillo
uniform vec4 u_efectos;   // desenfoque del brillo, reflejo de arriba, claridad, 1 si la sombra va también por debajo
uniform vec2 u_caida[3];  // desplazamiento hacia abajo y desenfoque de cada sombra
out vec4 salida;

float caja(vec2 p, vec2 medio, float r) {
    vec2 q = abs(p) - medio + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}
// Cuánto cubre una sombra gaussiana a esa distancia del borde. El desenfoque se mide como en CSS: dos desviaciones.
float gauss(float d, float desenfoque) {
    float x = d / (max(desenfoque, 0.01) * 0.7071);
    float a = abs(x);
    float s = 1.0 + (0.278393 + (0.230389 + 0.078108 * a * a) * a) * a;
    s *= s;
    float mitad = 0.5 / (s * s);
    return x > 0.0 ? mitad : 1.0 - mitad;
}
void encima(inout vec4 abajo, vec4 arriba) {
    abajo = arriba + abajo * (1.0 - arriba.a);
}
float azar(vec2 p) {
    return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
}

void main() {
    float e = u_escala.x;
    vec2 medio = u_caja.zw / e;
    vec2 p = (vec2(gl_FragCoord.x, u_escala.y - gl_FragCoord.y) - u_caja.xy) / e;
    float r = min(u_radio, min(medio.x, medio.y));
    float d = caja(p, medio, r);
    float cubre = clamp(0.5 - d * e, 0.0, 1.0);

    vec4 c = vec4(0.0);
    for (int i = 0; i < 3; i++) {
        if (u_sombra[i].a > 0.0) {
            float s = gauss(caja(p - vec2(0.0, u_caida[i].x), medio, r), u_caida[i].y);
            encima(c, u_sombra[i] * s);
        }
    }
    c *= 1.0 - cubre * (1.0 - u_efectos.w);

    float l = d - u_medidas.y;
    encima(c, u_linea * clamp(0.5 + l * e, 0.0, 1.0) * clamp(0.5 - (l - u_medidas.z) * e, 0.0, 1.0));

    if (cubre > 0.0) {
        float y = clamp((p.y + medio.y) / (2.0 * medio.y), 0.0, 1.0);
        vec4 v = u_color[0];
        for (int i = 1; i < 4; i++) {
            v = mix(v, u_color[i], clamp((y - u_paradas[i - 1]) / max(u_paradas[i] - u_paradas[i - 1], 1e-4), 0.0, 1.0));
        }
        float lejos = length(p - vec2(0.0, 1.36 * medio.y)) / (1.486 * medio.y);
        encima(v, u_luz * clamp(1.0 - lejos, 0.0, 1.0));
        if (u_efectos.y > 0.0) {
            // Un óvalo recostado arriba, más intenso en el filo de arriba.
            vec2 o = (p + vec2(0.0, 0.48 * medio.y)) / (medio * vec2(0.82, 0.44));
            float borde = (length(o) - 1.0) * 0.44 * medio.y;
            float a = clamp(0.5 - borde * e, 0.0, 1.0) * mix(0.95, 0.12, clamp(o.y * 0.5 + 0.5, 0.0, 1.0)) * u_efectos.y;
            encima(v, vec4(a));
        }
        if (u_brillo.a > 0.0) {
            encima(v, u_brillo * (1.0 - gauss(caja(p + vec2(0.0, u_medidas.w), medio, r), u_efectos.x)));
        }
        encima(v, u_filo * clamp(0.5 + (d + u_medidas.x) * e, 0.0, 1.0));
        v.rgb = min(v.rgb * u_efectos.z, vec3(v.a));
        encima(c, v * cubre);
    }
    // Medio nivel de grano para que las sombras largas no hagan escalones.
    salida = c * u_escala.z + (azar(gl_FragCoord.xy) - 0.5) / 255.0 * step(0.002, c.a) * vec4(1.0, 1.0, 1.0, 0.0);
}
