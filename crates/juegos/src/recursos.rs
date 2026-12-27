//! Los recursos de un ejecutable de Windows (PE): de ahí salen su icono y su nombre. Se lee solo lo que se pide, así
//! que no importa cuánto pese el programa, y ningún número del archivo se cree sin comprobarlo.
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

pub const ICONO: u32 = 3;
pub const GRUPO_DE_ICONOS: u32 = 14;
pub const VERSION: u32 = 16;

/// Lo más grande que se acepta de un solo recurso.
const TOPE: usize = 4 << 20;

pub struct Pe {
    archivo: File,
    /// Por sección: dirección en memoria, largo en el archivo y posición en el archivo.
    secciones: Vec<(u32, u32, u32)>,
    /// Posición en el archivo del directorio raíz de recursos.
    raiz: u64,
}

pub fn u16_en(d: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        d.get(i..i.checked_add(2)?)?.try_into().ok()?,
    ))
}
pub fn u32_en(d: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        d.get(i..i.checked_add(4)?)?.try_into().ok()?,
    ))
}

fn leer(archivo: &mut File, desde: u64, largo: usize) -> Option<Vec<u8>> {
    if largo > TOPE {
        return None;
    }
    let mut datos = vec![0; largo];
    archivo.seek(SeekFrom::Start(desde)).ok()?;
    archivo.read_exact(&mut datos).ok()?;
    Some(datos)
}

fn posicion(secciones: &[(u32, u32, u32)], direccion: u32) -> Option<u64> {
    secciones.iter().find_map(|&(va, largo, pos)| {
        let dentro = direccion.checked_sub(va).filter(|&d| d < largo)?;
        Some(u64::from(pos) + u64::from(dentro))
    })
}

impl Pe {
    /// `None` si no es un PE o no trae recursos.
    pub fn abrir(ruta: &Path) -> Option<Pe> {
        let mut archivo = File::open(ruta).ok()?;
        let dos = leer(&mut archivo, 0, 64)?;
        if !dos.starts_with(b"MZ") {
            return None;
        }
        let inicio = u64::from(u32_en(&dos, 0x3c)?);
        let cabecera = leer(&mut archivo, inicio, 24)?;
        if !cabecera.starts_with(b"PE\0\0") {
            return None;
        }
        let cuantas = usize::from(u16_en(&cabecera, 6)?).min(96);
        let largo_opcional = usize::from(u16_en(&cabecera, 20)?);
        let opcional = leer(&mut archivo, inicio + 24, largo_opcional)?;
        // Los directorios de datos empiezan en otro sitio según sea de 32 o de 64 bits; los recursos son el tercero.
        let directorios = match u16_en(&opcional, 0)? {
            0x10b => 96,
            0x20b => 112,
            _ => return None,
        };
        let recursos = u32_en(&opcional, directorios + 16)?;
        let tabla = leer(
            &mut archivo,
            inicio + 24 + largo_opcional as u64,
            cuantas * 40,
        )?;
        let secciones: Vec<_> = tabla
            .as_chunks::<40>()
            .0
            .iter()
            .filter_map(|s| Some((u32_en(s, 12)?, u32_en(s, 16)?, u32_en(s, 20)?)))
            .collect();
        let raiz = posicion(&secciones, recursos).filter(|_| recursos != 0)?;
        Some(Pe {
            archivo,
            secciones,
            raiz,
        })
    }

    /// Las entradas de un directorio de recursos: `(nombre o número, a dónde lleva)`.
    fn entradas(&mut self, desde: u32) -> Option<Vec<(u32, u32)>> {
        let desde = self.raiz + u64::from(desde & 0x7fff_ffff);
        let cabecera = leer(&mut self.archivo, desde, 16)?;
        let cuantas = usize::from(u16_en(&cabecera, 12)?) + usize::from(u16_en(&cabecera, 14)?);
        let datos = leer(&mut self.archivo, desde + 16, cuantas.min(4096) * 8)?;
        Some(
            datos
                .as_chunks::<8>()
                .0
                .iter()
                .filter_map(|e| Some((u32_en(e, 0)?, u32_en(e, 4)?)))
                .collect(),
        )
    }

    /// El recurso de ese tipo y número; sin número, el primero, que es el que usa el Explorador.
    pub fn recurso(&mut self, tipo: u32, numero: Option<u32>) -> Option<Vec<u8>> {
        let subdirectorio = |(_, a): &(u32, u32)| (a & 0x8000_0000 != 0).then_some(*a);
        let de_tipo = self
            .entradas(0)?
            .iter()
            .find(|e| e.0 == tipo)
            .and_then(subdirectorio)?;
        let nombres = self.entradas(de_tipo)?;
        let idiomas = nombres
            .iter()
            .find(|e| numero.is_none_or(|n| e.0 == n))
            .and_then(subdirectorio)?;
        // Tercer nivel: el idioma. Vale el primero.
        let (_, hoja) = *self.entradas(idiomas)?.first()?;
        if hoja & 0x8000_0000 != 0 {
            return None;
        }
        let ficha = leer(&mut self.archivo, self.raiz + u64::from(hoja), 16)?;
        let desde = posicion(&self.secciones, u32_en(&ficha, 0)?)?;
        leer(&mut self.archivo, desde, u32_en(&ficha, 4)? as usize)
    }
}

/// Un nodo del recurso de versión: clave, dónde empieza su valor y dónde acaba.
struct Nodo {
    clave: String,
    valor: usize,
    largo_valor: usize,
    fin: usize,
}

fn texto_hasta_cero(datos: &[u8]) -> (String, usize) {
    let letras: Vec<u16> = datos
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| u16::from_le_bytes(*p))
        .take_while(|&c| c != 0)
        .collect();
    (String::from_utf16_lossy(&letras), (letras.len() + 1) * 2)
}

fn alinear(n: usize) -> usize {
    n.next_multiple_of(4)
}

fn nodo(datos: &[u8], desde: usize) -> Option<Nodo> {
    let largo = usize::from(u16_en(datos, desde)?);
    let fin = desde
        .checked_add(largo)
        .filter(|&f| largo >= 6 && f <= datos.len())?;
    let en_palabras = u16_en(datos, desde + 4)? == 1;
    let largo_valor = usize::from(u16_en(datos, desde + 2)?) * if en_palabras { 2 } else { 1 };
    let (clave, ocupa) = texto_hasta_cero(datos.get(desde + 6..fin)?);
    Some(Nodo {
        clave,
        valor: alinear(desde + 6 + ocupa).min(fin),
        largo_valor,
        fin,
    })
}

fn hijos(datos: &[u8], mut desde: usize, fin: usize) -> impl Iterator<Item = Nodo> {
    std::iter::from_fn(move || {
        let n = nodo(&datos[..fin.min(datos.len())], desde).filter(|_| desde < fin)?;
        desde = alinear(n.fin);
        Some(n)
    })
}

/// Los textos (`ProductName`, `FileDescription`…) del recurso de versión, en todos sus idiomas.
pub fn textos_de_version(datos: &[u8]) -> Vec<(String, String)> {
    let mut textos = Vec::new();
    let Some(raiz) = nodo(datos, 0).filter(|n| n.clave == "VS_VERSION_INFO") else {
        return textos;
    };
    for bloque in hijos(datos, alinear(raiz.valor + raiz.largo_valor), raiz.fin)
        .filter(|b| b.clave == "StringFileInfo")
    {
        for tabla in hijos(datos, bloque.valor, bloque.fin) {
            for t in hijos(datos, tabla.valor, tabla.fin).take(64) {
                let valor = texto_hasta_cero(&datos[t.valor..t.fin]).0;
                textos.push((t.clave, valor));
            }
        }
    }
    textos
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::apoyo::{self, Carpeta};

    #[test]
    fn lee_recursos_de_32_y_64_bits() {
        let c = Carpeta::nueva("pe");
        for de_64 in [false, true] {
            let pe = apoyo::pe(
                de_64,
                &[
                    (ICONO, 7, b"siete"),
                    (ICONO, 9, b"nueve"),
                    (VERSION, 1, b"ver"),
                ],
            );
            let ruta = c.escribir("a.exe", &pe);
            let mut pe = Pe::abrir(&ruta).unwrap();
            assert_eq!(pe.recurso(ICONO, Some(9)).unwrap(), b"nueve");
            assert_eq!(pe.recurso(ICONO, None).unwrap(), b"siete");
            assert_eq!(pe.recurso(VERSION, None).unwrap(), b"ver");
            assert_eq!(pe.recurso(ICONO, Some(8)), None);
            assert_eq!(pe.recurso(GRUPO_DE_ICONOS, None), None);
        }
    }

    #[test]
    fn un_ejecutable_roto_no_rompe() {
        let c = Carpeta::nueva("pe-roto");
        let bueno = apoyo::pe(
            true,
            &[
                (ICONO, 1, &[5; 100]),
                (VERSION, 1, &apoyo::version(&[("ProductName", "X")])),
            ],
        );
        let probar = |datos: &[u8]| {
            let ruta = c.escribir("r.bin", datos);
            if let Some(mut pe) = Pe::abrir(&ruta) {
                for tipo in [ICONO, GRUPO_DE_ICONOS, VERSION] {
                    if let Some(d) = pe.recurso(tipo, None) {
                        textos_de_version(&d);
                    }
                }
            }
        };
        for corte in (0..bueno.len()).step_by(23) {
            probar(&bueno[..corte]);
        }
        // Las cabeceras y el directorio, puestos a lo más grande de cuatro en cuatro bytes.
        for i in (0..bueno.len().min(700)).step_by(4) {
            let mut malo = bueno.clone();
            let fin = (i + 4).min(malo.len());
            malo[i..fin].fill(0xff);
            probar(&malo);
        }
        for semilla in 0..40 {
            let mut malo = apoyo::basura(semilla, 600);
            malo[..2].copy_from_slice(b"MZ");
            probar(&malo);
        }
    }

    #[test]
    fn textos_de_la_version() {
        let datos = apoyo::version(&[
            ("FileDescription", "Un juego"),
            ("ProductName", "Juegazo ñ"),
        ]);
        assert_eq!(
            textos_de_version(&datos),
            [
                ("FileDescription".into(), "Un juego".into()),
                ("ProductName".into(), "Juegazo ñ".into())
            ]
        );
        for corte in 0..datos.len() {
            textos_de_version(&datos[..corte]);
        }
        for semilla in 0..200 {
            textos_de_version(&apoyo::basura(semilla, 300));
        }
    }
}
