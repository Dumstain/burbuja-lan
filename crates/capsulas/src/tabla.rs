//! Lectura de `capsule.toml` campo por campo, para que cada error diga exactamente dónde está.
use crate::{Falla, Resultado, texto};
use toml::{Table, Value};

pub(crate) struct Tabla<'a> {
    /// Su campo, como `steps[1]`. Vacía si es la raíz.
    pub ruta: String,
    datos: &'a Table,
}

fn tipo(campo: &str, es: &str, en: &str) -> Falla {
    Falla::nueva(campo, format!("debe ser {es}"), format!("must be {en}"))
}

impl<'a> Tabla<'a> {
    pub fn raiz(datos: &'a Table) -> Self {
        Tabla {
            ruta: String::new(),
            datos,
        }
    }
    pub fn de(campo: String, valor: &'a Value) -> Resultado<Self> {
        match valor.as_table() {
            Some(datos) => Ok(Tabla { ruta: campo, datos }),
            None => Err(tipo(&campo, "una tabla", "a table")),
        }
    }
    pub fn campo(&self, clave: &str) -> String {
        if self.ruta.is_empty() {
            clave.into()
        } else {
            format!("{}.{clave}", self.ruta)
        }
    }
    pub fn claves(&self) -> impl Iterator<Item = &'a str> {
        self.datos.keys().map(String::as_str)
    }
    pub fn tiene(&self, clave: &str) -> bool {
        self.datos.contains_key(clave)
    }
    /// Error si hay una llave que no se conoce: casi siempre es una falta de ortografía.
    pub fn solo(&self, conocidas: &[&str]) -> Resultado<()> {
        match self.claves().find(|c| !conocidas.contains(c)) {
            Some(c) => {
                let lista = conocidas.join(", ");
                let c: String = c.chars().take(40).collect();
                Err(Falla::nueva(
                    self.campo(&c),
                    format!("no se conoce este campo; aquí van: {lista}"),
                    format!("unknown field; expected: {lista}"),
                ))
            }
            None => Ok(()),
        }
    }
    pub fn tabla(&self, clave: &str) -> Resultado<Option<Tabla<'a>>> {
        self.datos
            .get(clave)
            .map(|v| Tabla::de(self.campo(clave), v))
            .transpose()
    }
    pub fn opcional(&self, clave: &str, tope: usize) -> Resultado<Option<&'a str>> {
        let Some(v) = self.datos.get(clave) else {
            return Ok(None);
        };
        let campo = self.campo(clave);
        let s = v
            .as_str()
            .ok_or_else(|| tipo(&campo, "un texto entre comillas", "a quoted string"))?;
        texto::limpio(&campo, s, tope)?;
        Ok(Some(s))
    }
    pub fn obligatorio(&self, clave: &str, tope: usize) -> Resultado<&'a str> {
        self.opcional(clave, tope)?.ok_or_else(|| self.falta(clave))
    }
    pub fn falta(&self, clave: &str) -> Falla {
        Falla::nueva(
            self.campo(clave),
            "falta este campo",
            "this field is missing",
        )
    }
    pub fn entero(&self, clave: &str) -> Resultado<Option<i64>> {
        let Some(v) = self.datos.get(clave) else {
            return Ok(None);
        };
        v.as_integer()
            .map(Some)
            .ok_or_else(|| tipo(&self.campo(clave), "un número entero", "a whole number"))
    }
    /// Si falta, no.
    pub fn si_o_no(&self, clave: &str) -> Resultado<bool> {
        let Some(v) = self.datos.get(clave) else {
            return Ok(false);
        };
        let mal = || tipo(&self.campo(clave), "true o false", "true or false");
        v.as_bool().ok_or_else(mal)
    }
    /// Los elementos de una lista, cada uno con su campo (`network.ports[2]`). Si falta, vacía.
    pub fn lista(
        &self,
        clave: &str,
        tope: usize,
    ) -> Resultado<impl Iterator<Item = (String, &'a Value)>> {
        let campo = self.campo(clave);
        let v = match self.datos.get(clave) {
            None => &[][..],
            // `[steps]` en vez de `[[steps]]`.
            Some(v) if v.is_table() => {
                return Err(tipo(
                    &campo,
                    &format!("una lista: escribe [[{campo}]]"),
                    &format!("a list: write [[{campo}]]"),
                ));
            }
            Some(v) => v
                .as_array()
                .ok_or_else(|| tipo(&campo, "una lista entre corchetes", "a list in brackets"))?,
        };
        if v.len() > tope {
            return Err(Falla::nueva(
                campo,
                format!("tiene más de {tope} elementos"),
                format!("has more than {tope} items"),
            ));
        }
        Ok(v.iter()
            .enumerate()
            .map(move |(i, v)| (format!("{campo}[{i}]"), v)))
    }
    pub fn textos(
        &self,
        clave: &str,
        cuantos: usize,
        tope: usize,
    ) -> Resultado<Vec<(String, &'a str)>> {
        self.lista(clave, cuantos)?
            .map(|(campo, v)| {
                let s = v
                    .as_str()
                    .ok_or_else(|| tipo(&campo, "un texto entre comillas", "a quoted string"))?;
                texto::limpio(&campo, s, tope)?;
                Ok((campo, s))
            })
            .collect()
    }
}
