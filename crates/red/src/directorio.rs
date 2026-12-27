//! El directorio público (pkarr de n0): de un número a su llave, y de una llave al puente donde espera.
use crate::{ErrorNumero, Numero, llave::a_iroh};
use comun::Id;
use iroh::{
    Endpoint, EndpointId, RelayUrl, SecretKey,
    address_lookup::{EndpointInfo, PkarrRelayClient, UserData},
    dns::DnsResolver,
};
use std::time::{Duration, SystemTime};
use tokio::time::timeout;

const PACIENCIA: Duration = Duration::from_secs(10);
/// Segundos que otros pueden recordar un registro antes de volver a preguntar.
const VIGENCIA: u32 = 30;

/// Semanas enteras desde 1970, en hora universal.
pub(crate) fn semana() -> u64 {
    let desde = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    desde.unwrap_or_default().as_secs() / (7 * 24 * 3600)
}

pub(crate) struct Directorio {
    http: PkarrRelayClient,
    dns: DnsResolver,
    dominio: String,
}

enum Falla {
    NoHay,
    SinRed,
}

impl Directorio {
    pub(crate) fn nuevo(ep: &Endpoint, pkarr: &str, dominio: String) -> Option<Directorio> {
        let dns = ep.dns_resolver().ok()?.clone();
        let http = PkarrRelayClient::new(pkarr.parse().ok()?, ep.tls_config().clone(), dns.clone());
        Some(Directorio { http, dns, dominio })
    }

    async fn leer(&self, de: EndpointId) -> Result<EndpointInfo, Falla> {
        let falla = match timeout(PACIENCIA, self.http.resolve(de)).await {
            Ok(Ok(p)) => {
                return EndpointInfo::from_pkarr_signed_packet(&p).map_err(|_| Falla::NoHay);
            }
            // iroh no deja ver el código HTTP más que en el texto de depuración.
            Ok(Err(e)) if format!("{e:?}").contains("HttpRequest") => Falla::NoHay,
            _ => Falla::SinRed,
        };
        self.dns.clear_cache();
        match timeout(
            PACIENCIA,
            self.dns.lookup_endpoint_by_id(&de, &self.dominio),
        )
        .await
        {
            // Un nombre que no existe llega como un registro vacío.
            Ok(Ok(info)) if info.user_data().is_some() || info.addrs().next().is_some() => Ok(info),
            Ok(Ok(_)) => Err(Falla::NoHay),
            _ => Err(falla),
        }
    }

    /// En qué puentes dice estar. `None`: no está anunciada, o no hay red.
    pub(crate) async fn puentes_de(&self, id: EndpointId) -> Option<Vec<RelayUrl>> {
        let info = self.leer(id).await.ok()?;
        Some(info.relay_urls().take(4).cloned().collect())
    }

    pub(crate) async fn publicar(&self, numero: Numero, id: &Id) -> Result<(), ErrorNumero> {
        self.publicar_en(semana(), numero, id).await
    }

    /// También en la siguiente, para que quien apague la computadora se siga encontrando al menos siete días. Basta con
    /// que entre una: la otra puede estar pisada.
    pub(crate) async fn publicar_en(
        &self,
        semana: u64,
        numero: Numero,
        id: &Id,
    ) -> Result<(), ErrorNumero> {
        let (esta, otra) = (numero.llave(semana).await, numero.llave(semana + 1).await);
        let (a, b) = tokio::join!(self.publicar_bajo(&esta, id), self.publicar_bajo(&otra, id));
        a.or(b)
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

    /// Cualquiera que sepa el número puede escribir en su registro, así que lo leído solo vale si produce ese número.
    pub(crate) async fn buscar(&self, numero: Numero) -> Result<Id, ErrorNumero> {
        self.buscar_en(semana(), numero).await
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
        let info = self
            .leer(numero.llave(semana).await.public())
            .await
            .map_err(|f| match f {
                Falla::NoHay => ErrorNumero::NoExiste,
                Falla::SinRed => ErrorNumero::SinRed,
            })?;
        let id: Option<Id> = info.user_data().and_then(|d| d.as_ref().parse().ok());
        match id.filter(|i| a_iroh(i).is_some()) {
            Some(id) if Numero::de(&id).await == numero => Ok(id),
            _ => Err(ErrorNumero::Pisado),
        }
    }
}
