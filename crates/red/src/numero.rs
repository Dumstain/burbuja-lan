//! El número de 16 cifras que se dicta por teléfono, y la llave del directorio que sale de él.
use argon2::{Algorithm, Argon2, Params, Version};
use comun::Id;
use iroh::SecretKey;
use std::{
    collections::HashMap,
    fmt,
    str::FromStr,
    sync::{LazyLock, Mutex, PoisonError},
};
use tokio::sync::Semaphore;

const TOPE: u64 = 1_000_000_000_000_000;
// Cambiar cualquiera de estas dos sales, o el costo, le cambia el número a todo el mundo.
const SAL_NUMERO: &[u8] = b"burbuja/numero/1";
const SAL_DIRECTORIO: &[u8] = b"burbuja/directorio/1";
const MEMORIA_KIB: u32 = 64 * 1024;
const VUELTAS: u32 = 3;
/// Resultados que se recuerdan; al llenarse se empieza de cero.
const RECUERDOS: usize = 128;

/// 15 cifras que salen de la llave pública y una verificadora.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Numero(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumeroMalo {
    /// No son 16 cifras.
    Largo,
    /// Hay algo que no es cifra, espacio ni guion.
    Letra,
    /// La cifra verificadora no cuadra: hay un error al teclear.
    Verificadora,
}

impl Numero {
    /// El número de esa llave. Tarda décimas de segundo la primera vez; corre aparte y se recuerda.
    pub async fn de(id: &Id) -> Numero {
        let revuelto = amasar(SAL_NUMERO, id.0.to_vec()).await;
        let mut alto = [0u8; 16];
        alto.copy_from_slice(&revuelto[..16]);
        // 128 bits reducidos a menos de 50: el sesgo del resto no se nota.
        let quince = (u128::from_le_bytes(alto) % TOPE as u128) as u64;
        Numero(quince * 10 + luhn(quince))
    }

    /// Llave bajo la que se publica este número en el directorio esa semana. La puede sacar cualquiera que sepa el
    /// número. Cambia para que un registro pisado no quede así para siempre.
    pub(crate) async fn llave(self, semana: u64) -> SecretKey {
        let mut datos = amasar(SAL_DIRECTORIO, self.to_string().into_bytes())
            .await
            .to_vec();
        datos.extend_from_slice(&semana.to_le_bytes());
        SecretKey::from_bytes(&blake3::derive_key("burbuja directorio 1", &datos))
    }

    /// De cuatro en cuatro, para leerlo.
    pub fn separado(&self) -> String {
        let s = self.to_string();
        [&s[..4], &s[4..8], &s[8..12], &s[12..]].join(" ")
    }
}

/// Cifra que hay que añadir a `n` para que la suma de Luhn dé múltiplo de 10.
fn luhn(mut n: u64) -> u64 {
    let (mut suma, mut doble) = (0, true);
    while n > 0 {
        let mut c = n % 10;
        if doble {
            c *= 2;
            if c > 9 {
                c -= 9;
            }
        }
        suma += c;
        doble = !doble;
        n /= 10;
    }
    (10 - suma % 10) % 10
}

impl fmt::Display for Numero {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:016}", self.0)
    }
}
impl fmt::Debug for Numero {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Numero({self})")
    }
}
impl FromStr for Numero {
    type Err = NumeroMalo;
    /// Acepta espacios y guiones en cualquier sitio.
    fn from_str(s: &str) -> Result<Self, NumeroMalo> {
        let (mut n, mut cifras) = (0u64, 0);
        for c in s.chars() {
            match c {
                '0'..='9' if cifras == 16 => return Err(NumeroMalo::Largo),
                '0'..='9' => {
                    n = n * 10 + (c as u64 - '0' as u64);
                    cifras += 1;
                }
                '-' | '\u{2010}'..='\u{2015}' => {}
                c if c.is_whitespace() => {}
                _ => return Err(NumeroMalo::Letra),
            }
        }
        match cifras {
            16 if luhn(n / 10) == n % 10 => Ok(Numero(n)),
            16 => Err(NumeroMalo::Verificadora),
            _ => Err(NumeroMalo::Largo),
        }
    }
}
impl fmt::Display for NumeroMalo {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            NumeroMalo::Largo => "el número debe tener 16 cifras",
            NumeroMalo::Letra => "el número solo lleva cifras",
            NumeroMalo::Verificadora => "el número tiene una cifra equivocada",
        })
    }
}
impl std::error::Error for NumeroMalo {}

type Clave = (&'static [u8], Vec<u8>);
static RECORDADOS: LazyLock<Mutex<HashMap<Clave, [u8; 32]>>> = LazyLock::new(Default::default);
/// Cada cuenta pide 64 MiB: de una en una.
static TURNO: Semaphore = Semaphore::const_new(1);

fn recordado(clave: &Clave) -> Option<[u8; 32]> {
    RECORDADOS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(clave)
        .copied()
}

/// Argon2id fuera del hilo de red, con memoria de lo ya calculado.
async fn amasar(sal: &'static [u8], datos: Vec<u8>) -> [u8; 32] {
    let clave = (sal, datos);
    if let Some(r) = recordado(&clave) {
        return r;
    }
    let turno = TURNO
        .acquire()
        .await
        .expect("el semáforo no se cierra nunca");
    if let Some(r) = recordado(&clave) {
        return r;
    }
    tokio::task::spawn_blocking(move || {
        // El turno viaja con la cuenta: si cancelan la espera, la cuenta sigue y la siguiente aguarda.
        let _turno = turno;
        let costo = Params::new(MEMORIA_KIB, VUELTAS, 1, Some(32)).expect("costo fijo y válido");
        let mut r = [0u8; 32];
        Argon2::new(Algorithm::Argon2id, Version::V0x13, costo)
            .hash_password_into(&clave.1, clave.0, &mut r)
            .expect("largos fijos y válidos");
        let mut m = RECORDADOS.lock().unwrap_or_else(PoisonError::into_inner);
        if m.len() >= RECUERDOS {
            m.clear();
        }
        m.insert(clave, r);
        r
    })
    .await
    .expect("la cuenta no entra en pánico")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn luhn_conocido() {
        // 7992739871-3 es el ejemplo clásico; el otro es un número de tarjeta de prueba publicado.
        assert_eq!(luhn(7992739871), 3);
        assert_eq!(luhn(424242424242424), 2);
        assert_eq!("4242 4242-4242 4242".parse(), Ok(Numero(4242424242424242)));
    }

    #[test]
    fn lee_como_escribe_la_gente() {
        let n: Numero = "4242424242424242".parse().unwrap();
        for s in [
            "4242 4242 4242 4242",
            "4242-4242-4242-4242",
            " 42 42–4242 4242\u{a0}4242\n",
        ] {
            assert_eq!(s.parse(), Ok(n), "{s:?}");
        }
        assert_eq!(n.separado(), "4242 4242 4242 4242");
        assert_eq!(n.to_string(), "4242424242424242");
        // Con ceros delante no pierde cifras.
        let cero: Numero = "0000 0000 0000 0000".parse().unwrap();
        assert_eq!(cero.to_string().len(), 16);
    }

    #[test]
    fn rechaza_errores_de_dedo() {
        use NumeroMalo::*;
        for (s, e) in [
            ("", Largo),
            ("424242424242424", Largo),
            ("42424242424242424", Largo),
            ("99999999999999999999999999999999999999", Largo),
            ("4242x424242424242", Letra),
            ("４２４２424242424242", Letra),
            ("+4242424242424242", Letra),
        ] {
            assert_eq!(s.parse::<Numero>(), Err(e), "{s}");
        }
        // Cualquier cifra cambiada se nota.
        let bueno = "4242424242424242".to_string();
        for i in 0..16 {
            for c in '0'..='9' {
                let mut malo = bueno.clone();
                malo.replace_range(i..i + 1, &c.to_string());
                assert_eq!(malo.parse::<Numero>().is_ok(), malo == bueno, "{malo}");
            }
        }
    }

    #[tokio::test]
    async fn sale_siempre_igual() {
        let id = Id(std::array::from_fn(|i| i as u8));
        let n = Numero::de(&id).await;
        assert_eq!(n.to_string().parse(), Ok(n));
        // Valor fijo: si cambia, los números que la gente ya repartió dejan de servir.
        assert_eq!(n.to_string(), "5971152673938901");
        let llave = async |semana| n.llave(semana).await.public().to_string()[..16].to_owned();
        assert_eq!(llave(2971).await, "b5e6bd9bc5d1221c");
        assert_ne!(llave(2972).await, llave(2971).await);
        let ahora = std::time::Instant::now();
        assert_eq!(Numero::de(&id).await, n);
        assert!(
            ahora.elapsed().as_millis() < 5,
            "la segunda vez no se vuelve a calcular"
        );
    }
}
