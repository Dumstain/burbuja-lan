//! Cuánto puede mandar el cable sin esperar confirmación.
use iroh::endpoint::{Controller, ControllerFactory, ControllerMetrics, RttEstimator};
use noq_proto::congestion::CubicConfig;
use std::{
    any::Any,
    sync::Arc,
    time::{Duration, Instant},
};

/// Lo que siempre se puede tener en camino: más que cualquier golpe de un juego, y poco para una subida lenta.
const PISO: u64 = 32 * 1024;

/// Cubic con un piso. Cubic toma toda pérdida por un atasco: un tropiezo del Wi-Fi lo deja en dos paquetes por ida y
/// vuelta, y como un juego manda poco, tarda mucho en volver a subir; mientras, cada golpe de paquetes espera varias
/// vueltas. Dentro del túnel no hace falta tanto freno: las descargas llevan el suyo y lo que sobra se tira.
#[derive(Debug)]
struct ConPiso(Box<dyn Controller>);

#[derive(Debug)]
pub(crate) struct Freno;

impl ControllerFactory for Freno {
    fn build(self: Arc<Self>, ahora: Instant, mtu: u16) -> Box<dyn Controller> {
        Box::new(ConPiso(Arc::new(CubicConfig::default()).build(ahora, mtu)))
    }
}

impl Controller for ConPiso {
    fn window(&self) -> u64 {
        self.0.window().max(PISO)
    }
    fn metrics(&self) -> ControllerMetrics {
        let mut m = self.0.metrics();
        m.congestion_window = self.window();
        m
    }
    fn on_sent(&mut self, ahora: Instant, bytes: u64, ultimo: u64) {
        self.0.on_sent(ahora, bytes, ultimo)
    }
    fn on_packet_sent(&mut self, ahora: Instant, bytes: u16, n: u64) {
        self.0.on_packet_sent(ahora, bytes, n)
    }
    fn on_cwnd_limited(&mut self) {
        self.0.on_cwnd_limited()
    }
    fn on_ack(
        &mut self,
        ahora: Instant,
        salio: Instant,
        bytes: u64,
        n: u64,
        ocioso: bool,
        rtt: &RttEstimator,
    ) {
        self.0.on_ack(ahora, salio, bytes, n, ocioso, rtt)
    }
    fn on_end_acks(&mut self, ahora: Instant, en_vuelo: u64, ocioso: bool, mayor: Option<u64>) {
        self.0.on_end_acks(ahora, en_vuelo, ocioso, mayor)
    }
    fn on_congestion_event(
        &mut self,
        ahora: Instant,
        salio: Instant,
        persistente: bool,
        ecn: bool,
        perdidos: u64,
        mayor: u64,
    ) {
        self.0
            .on_congestion_event(ahora, salio, persistente, ecn, perdidos, mayor)
    }
    fn on_packet_lost(&mut self, bytes: u16, n: u64, ahora: Instant) {
        self.0.on_packet_lost(bytes, n, ahora)
    }
    fn on_spurious_congestion_event(&mut self) {
        self.0.on_spurious_congestion_event()
    }
    fn on_mtu_update(&mut self, mtu: u16) {
        self.0.on_mtu_update(mtu)
    }
    fn on_ack_frequency_update(&mut self, umbral: u64, espera: Duration) {
        self.0.on_ack_frequency_update(umbral, espera)
    }
    fn clone_box(&self) -> Box<dyn Controller> {
        Box::new(ConPiso(self.0.clone_box()))
    }
    fn initial_window(&self) -> u64 {
        self.0.initial_window().max(PISO)
    }
    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_tropiezo_no_lo_deja_seco() {
        let t = Instant::now();
        let despues = |mut c: Box<dyn Controller>| {
            for i in 1..5 {
                let salio = t + Duration::from_secs(i);
                c.on_congestion_event(
                    salio + Duration::from_millis(1),
                    salio,
                    true,
                    false,
                    1452,
                    i,
                );
            }
            c.window()
        };
        // Si algún día Cubic deja de caer tanto, este archivo sobra.
        assert!(despues(Arc::new(CubicConfig::default()).build(t, 1452)) < 4 * 1024);
        assert_eq!(despues(Arc::new(Freno).build(t, 1452)), PISO);
        assert_eq!(despues(Arc::new(Freno).build(t, 1452).clone_box()), PISO);
    }
}
