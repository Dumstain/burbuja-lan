//! El directorio: de un número a su llave, y de una llave al puente donde espera. Hay dos, el público de n0 (pkarr) y el de Burbuja, y se usan los dos.
use crate::{ErrorNumero, Numero, llave::a_iroh};
use comun::Id;
use iroh::{
    Endpoint, EndpointId, RelayUrl, SecretKey,
    address_lookup::{self, EndpointInfo, PkarrRelayClient, UserData},
    dns::DnsResolver,
};
use n0_future::StreamExt;
use std::{
    pin::pin,
    time::{Duration, SystemTime},
};
use tokio::time::timeout;

const PACIENCIA: Duration = Duration::from_secs(10);
/// Segundos que otros pueden recordar un registro antes de volver a preguntar.
const VIGENCIA: u32 = 30;
/// Quien está conectado se anuncia cada 5 minutos: lo que tenga menos de esto casi seguro es lo último.
const AL_DIA: Duration = Duration::from_secs(6 * 60);
/// Con algo al día en la mano, lo que se espera al otro directorio por si sabe algo más nuevo.
const UN_INSTANTE: Duration = Duration::from_millis(250);
/// Lo más que se espera al nuestro cuando el de n0 ya contestó: puede estar apagado.
const UN_MOMENTO: Duration = Duration::from_millis(700);

/// Un 404. iroh no deja ver el código HTTP más que en el texto de depuración, y solo en el largo.
pub(crate) fn dice_que_no_esta(e: &address_lookup::Error) -> bool {
    format!("{e:#?}").contains("status: 404")
}

fn desde_1970() -> Duration {
    let desde = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    desde.unwrap_or_default()
}

/// Semanas enteras desde 1970, en hora universal.
pub(crate) fn semana() -> u64 {
    desde_1970().as_secs() / (7 * 24 * 3600)
}

/// Los dos. En el de n0 están todos; la 0.1.1 y la 0.1.2 solo se anuncian ahí.
pub(crate) struct Directorios {
    n0: Directorio,
    nuestro: Option<Directorio>,
}

impl Directorios {
    pub(crate) fn nuevos(
        ep: &Endpoint,
        n0: &str,
        dominio: &str,
        nuestro: Option<&str>,
    ) -> Option<Directorios> {
        Some(Directorios {
            n0: Directorio::nuevo(ep, n0, Some(dominio.to_owned()))?,
            nuestro: nuestro.and_then(|d| Directorio::nuevo(ep, d, None)),
        })
    }

    pub(crate) fn cada_uno(&self) -> impl Iterator<Item = &Directorio> {
        std::iter::once(&self.n0).chain(&self.nuestro)
    }

    /// En qué puentes dice estar, según lo último que anunció. `None`: no está anunciada, o no hay red.
    pub(crate) async fn puentes_de(&self, id: EndpointId) -> Option<Vec<RelayUrl>> {
        let al_dia = |a: &Anuncio| a.firmado.saturating_add(AL_DIA) > desde_1970();
        let dichos = los_dos(
            self.n0.leer(id),
            self.nuestro.as_ref().map(|d| d.leer(id)),
            |r| match r {
                Ok(a) if al_dia(a) => UN_INSTANTE,
                _ => Duration::MAX,
            },
        );
        let dichos = dichos.await.into_iter().flatten();
        let ultimo = dichos.max_by_key(|a| a.firmado)?;
        Some(ultimo.info.relay_urls().take(4).cloned().collect())
    }

    /// Basta con que entre en uno.
    pub(crate) async fn publicar(&self, numero: Numero, id: &Id) -> Result<(), ErrorNumero> {
        let nuestro = async {
            let d = self.nuestro.as_ref().ok_or(ErrorNumero::SinRed)?;
            d.publicar(numero, id).await
        };
        let (a, b) = tokio::join!(self.n0.publicar(numero, id), nuestro);
        a.or(b)
    }

    /// Cualquiera que sepa el número puede escribir en su registro, así que lo leído solo vale si produce ese número. Y si lo produce, da igual quién
    /// lo diga y cuándo se escribió: no se espera al otro.
    pub(crate) async fn buscar(&self, numero: Numero) -> Result<Id, ErrorNumero> {
        let hoy = semana();
        let [a, b] = los_dos(
            self.n0.buscar_en(hoy, numero),
            self.nuestro.as_ref().map(|d| d.buscar_en(hoy, numero)),
            |r| match r {
                Ok(_) => Duration::ZERO,
                Err(_) => Duration::MAX,
            },
        )
        .await;
        let (a, b) = match (a, b) {
            (Ok(id), _) | (_, Ok(id)) => return Ok(id),
            (Err(a), Err(b)) => (a, b),
        };
        // Si uno dice que no está y el otro no contesta, no está.
        let sabe = [ErrorNumero::Pisado, ErrorNumero::NoExiste];
        let sabe = sabe.into_iter().find(|e| [a, b].contains(e));
        Err(sabe.unwrap_or(ErrorNumero::SinRed))
    }

    #[cfg(test)]
    pub(crate) fn el_de_n0(&self) -> &Directorio {
        &self.n0
    }
}

/// Le pregunta a los dos a la vez. `mas`: con lo que contestó el primero, cuánto se espera todavía al otro.
async fn los_dos<T>(
    n0: impl Future<Output = Result<T, ErrorNumero>>,
    nuestro: Option<impl Future<Output = Result<T, ErrorNumero>>>,
    mas: impl Fn(&Result<T, ErrorNumero>) -> Duration,
) -> [Result<T, ErrorNumero>; 2] {
    let Some(nuestro) = nuestro else {
        return [n0.await, Err(ErrorNumero::SinRed)];
    };
    let (mut n0, mut nuestro) = (pin!(n0), pin!(nuestro));
    tokio::select! {
        a = &mut n0 => {
            // Si el de n0 falla, lo que diga el nuestro es lo único que hay.
            let tope = if matches!(a, Err(ErrorNumero::SinRed)) { PACIENCIA } else { UN_MOMENTO };
            let b = timeout(mas(&a).min(tope), nuestro).await;
            [a, b.unwrap_or(Err(ErrorNumero::SinRed))]
        }
        b = &mut nuestro => {
            let a = timeout(mas(&b), n0).await;
            [a.unwrap_or(Err(ErrorNumero::SinRed)), b]
        }
    }
}

#[derive(Clone)]
pub(crate) struct Directorio {
    http: PkarrRelayClient,
    lugar: RelayUrl,
    dns: DnsResolver,
    /// Donde también contesta por DNS. El nuestro no lo hace.
    dominio: Option<String>,
}

/// Lo que dice un registro, y la hora con la que se firmó desde 1970. Por DNS no se sabe: cero.
pub(crate) struct Anuncio {
    info: EndpointInfo,
    firmado: Duration,
}

impl Directorio {
    pub(crate) fn nuevo(ep: &Endpoint, pkarr: &str, dominio: Option<String>) -> Option<Directorio> {
        let dns = ep.dns_resolver().ok()?.clone();
        let http = PkarrRelayClient::new(pkarr.parse().ok()?, ep.tls_config().clone(), dns.clone());
        let lugar = pkarr.parse().ok()?;
        Some(Directorio {
            http,
            lugar,
            dns,
            dominio,
        })
    }

    pub(crate) async fn leer(&self, de: EndpointId) -> Result<Anuncio, ErrorNumero> {
        let Some(dominio) = &self.dominio else {
            // Mientras el nuestro no esté encendido su nombre no existe, y eso se sabe en el acto: el cliente de iroh insistiría tres segundos.
            let ip = pin!(self.dns.resolve_host_all(&self.lugar, PACIENCIA))
                .next()
                .await;
            return match ip {
                Some(Ok(_)) => self.leer_por_http(de).await,
                _ => Err(ErrorNumero::SinRed),
            };
        };
        let falla = match self.leer_por_http(de).await {
            Ok(a) => return Ok(a),
            Err(e) => e,
        };
        self.dns.clear_cache();
        match timeout(PACIENCIA, self.dns.lookup_endpoint_by_id(&de, dominio)).await {
            // Un nombre que no existe llega como un registro vacío.
            Ok(Ok(info)) if info.user_data().is_some() || info.addrs().next().is_some() => {
                Ok(Anuncio {
                    info,
                    firmado: Duration::ZERO,
                })
            }
            Ok(Ok(_)) => Err(ErrorNumero::NoExiste),
            _ => Err(falla),
        }
    }

    async fn leer_por_http(&self, de: EndpointId) -> Result<Anuncio, ErrorNumero> {
        match timeout(PACIENCIA, self.http.resolve(de)).await {
            Ok(Ok(p)) => Ok(Anuncio {
                info: EndpointInfo::from_pkarr_signed_packet(&p)
                    .map_err(|_| ErrorNumero::NoExiste)?,
                firmado: Duration::from_micros(p.timestamp().as_micros()),
            }),
            Ok(Err(e)) if dice_que_no_esta(&e) => Err(ErrorNumero::NoExiste),
            _ => Err(ErrorNumero::SinRed),
        }
    }

    pub(crate) async fn publicar(&self, numero: Numero, id: &Id) -> Result<(), ErrorNumero> {
        self.publicar_en(semana(), numero, id).await
    }

    /// También en la siguiente, para que quien apague la computadora se siga encontrando al menos siete días. Si una no
    /// entra, hay que repetir: a nuestro directorio no le caben muchas a la vez.
    pub(crate) async fn publicar_en(
        &self,
        semana: u64,
        numero: Numero,
        id: &Id,
    ) -> Result<(), ErrorNumero> {
        let (esta, otra) = (numero.llave(semana).await, numero.llave(semana + 1).await);
        let (a, b) = tokio::join!(self.publicar_bajo(&esta, id), self.publicar_bajo(&otra, id));
        a.and(b)
    }

    async fn publicar_bajo(&self, llave: &SecretKey, id: &Id) -> Result<(), ErrorNumero> {
        let dato: UserData = id.to_string().parse().expect("52 letras caben en 245");
        let paquete = EndpointInfo::new(llave.public())
            .with_user_data(Some(dato))
            .to_pkarr_signed_packet(llave, VIGENCIA)
            .expect("un registro de una línea cabe siempre");
        match timeout(PACIENCIA, self.http.publish(&paquete)).await {
            Ok(Ok(())) => Ok(()),
            _ => Err(ErrorNumero::SinRed),
        }
    }

    /// Se mira también la anterior y la siguiente: un reloj puede ir mal, y basta con que quede una sin pisar.
    pub(crate) async fn buscar_en(&self, semana: u64, numero: Numero) -> Result<Id, ErrorNumero> {
        let (a, b, c) = tokio::join!(
            self.leer_en(semana, numero),
            self.leer_en(semana + 1, numero),
            self.leer_en(semana.saturating_sub(1), numero),
        );
        let todas = [a, b, c];
        if let Some(id) = todas.iter().find_map(|r| r.ok()) {
            return Ok(id);
        }
        let peor = [ErrorNumero::Pisado, ErrorNumero::SinRed];
        let peor = peor.into_iter().find(|e| todas.contains(&Err(*e)));
        Err(peor.unwrap_or(ErrorNumero::NoExiste))
    }

    async fn leer_en(&self, semana: u64, numero: Numero) -> Result<Id, ErrorNumero> {
        let info = self.leer(numero.llave(semana).await.public()).await?.info;
        let id: Option<Id> = info.user_data().and_then(|d| d.as_ref().parse().ok());
        match id.filter(|i| a_iroh(i).is_some()) {
            Some(id) if Numero::de(&id).await == numero => Ok(id),
            _ => Err(ErrorNumero::Pisado),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Lo de n0 se cayó y ya lo dijo; el nuestro está lejos y tarda.
    #[tokio::test]
    async fn sin_el_de_n0_se_espera_al_nuestro() {
        let falla = async { Err(ErrorNumero::SinRed) };
        let tarda = async {
            tokio::time::sleep(UN_MOMENTO * 2).await;
            Ok(7)
        };
        let r = los_dos(falla, Some(tarda), |_| Duration::MAX).await;
        assert_eq!(r, [Err(ErrorNumero::SinRed), Ok(7)]);
    }
}
