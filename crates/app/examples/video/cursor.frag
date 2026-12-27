// El cursor: una flecha blanca de esquinas redondas con filo de agua, su sombra y la onda de un clic. En píxeles del video, con
// la punta en el centro de la caja y la «y» hacia abajo.
uniform vec3 uCursor; // opacidad, escala y medio lado de la caja
uniform vec4 uOnda;   // dónde fue el clic respecto a la punta, radio y fuerza
in vec2 vEn;
out vec4 sale;

const float ALTO = 34.0;
const float REDONDO = 2.2;

// Distancia al polígono de la flecha.
float flecha(vec2 p) {
    vec2 v[4];
    v[0] = vec2(0.075, 0.075);
    v[1] = vec2(0.215, 0.925);
    v[2] = vec2(0.420, 0.600);
    v[3] = vec2(0.815, 0.500);
    p /= ALTO;
    float d = dot(p - v[0], p - v[0]);
    float s = 1.0;
    for (int i = 0, j = 3; i < 4; j = i, i++) {
        vec2 e = v[j] - v[i];
        vec2 w = p - v[i];
        vec2 b = w - e * clamp(dot(w, e) / dot(e, e), 0.0, 1.0);
        d = min(d, dot(b, b));
        bvec3 c = bvec3(p.y >= v[i].y, p.y < v[j].y, e.x * w.y > e.y * w.x);
        if (all(c) || all(not(c))) s = -s;
    }
    return s * sqrt(d) * ALTO - REDONDO;
}
void encima(inout vec4 abajo, vec3 color, float alfa) {
    abajo = vec4(color * alfa, alfa) + abajo * (1.0 - alfa);
}

void main() {
    vec2 q = (vec2(vEn.x, 1.0 - vEn.y) * 2.0 - 1.0) * uCursor.z;
    vec4 c = vec4(0.0);
    if (uOnda.w > 0.0) {
        float d = abs(length(q - uOnda.xy) - uOnda.z);
        encima(c, vec3(0.09, 0.52, 0.71), uOnda.w * 0.55 * smoothstep(5.0, 0.0, d));
        encima(c, vec3(1.0), uOnda.w * smoothstep(2.4, 0.6, d));
    }
    vec2 p = q / uCursor.y;
    vec4 f = vec4(0.0);
    float sombra = flecha(p - vec2(0.0, 3.5));
    encima(f, vec3(0.02, 0.16, 0.26), 0.42 * smoothstep(9.0, -5.0, sombra));
    float d = flecha(p) * uCursor.y;
    encima(f, vec3(0.05, 0.42, 0.61), clamp(0.5 - (d - 1.1), 0.0, 1.0));
    vec3 blanco = mix(vec3(1.0), vec3(0.86, 0.95, 0.985), clamp(p.y / ALTO, 0.0, 1.0));
    encima(f, blanco, clamp(0.5 - (d + 0.5), 0.0, 1.0));
    f *= uCursor.x;
    sale = f + c * (1.0 - f.a);
}
