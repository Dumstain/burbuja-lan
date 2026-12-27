in vec2 aPos;
uniform vec4 uCaja;   // centro y medio lado, en coordenadas de recorte
void main(){ gl_Position = vec4(uCaja.xy + aPos*uCaja.zw, 0., 1.); }
