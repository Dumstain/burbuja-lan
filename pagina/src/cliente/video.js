// Los videos corren solo mientras se ven, y nunca solos si la persona pidió menos movimiento.
const quieto = matchMedia('(prefers-reduced-motion: reduce)'), fino = matchMedia('(hover: hover) and (pointer: fine)');
const INCLINA = 2.5;   // grados

export function cuidarVideos() {
  const vigia = new IntersectionObserver(vistas => {
    for (const { target, isIntersecting } of vistas) target.dispatchEvent(new CustomEvent('vista', { detail: isIntersecting }));
  }, { threshold: .35 });

  // El video se prepara antes de asomarse: abrirlo cuando ya se ve detiene la página un instante.
  const cerca = new IntersectionObserver(vistas => {
    for (const { target, isIntersecting } of vistas) if (isIntersecting) { target.preload = 'auto'; cerca.unobserve(target); }
  }, { rootMargin: '100% 0%' });

  for (const caja of document.querySelectorAll('[data-video]')) {
    const video = caja.querySelector('video'), boton = caja.querySelector('button');
    let quiere = !quieto.matches, seVe = false;
    // Si se pasa de largo antes de que cargue, la pausa interrumpe el arranque (AbortError): eso no es que el navegador se niegue.
    const revisar = () => { if (quiere && seVe) video.play().catch(e => { if (e.name === 'NotAllowedError') quiere = false; }); else video.pause(); };
    const contar = () => {
      const corre = !video.paused;
      boton.classList.toggle('corre', corre);
      boton.setAttribute('aria-label', corre ? boton.dataset.pausar : boton.dataset.reproducir);
    };
    caja.addEventListener('vista', e => { seVe = e.detail; revisar(); });
    boton.addEventListener('click', () => { quiere = video.paused; seVe = true; revisar(); });
    video.addEventListener('playing', () => { caja.classList.add('lista'); contar(); });
    video.addEventListener('pause', contar);
    // Si la pantalla cambia de tamaño (una tableta que gira), toca la otra grabación.
    const otra = video.querySelector('source[media]');
    if (otra) matchMedia(otra.media).addEventListener('change', () => { caja.classList.remove('lista'); video.load(); revisar(); });
    boton.hidden = false;
    vigia.observe(caja);
    if (quiere) cerca.observe(video);
    if (fino.matches && !quieto.matches) inclinar(caja, caja.querySelector('.marco'));
  }
}

/** La ventana se inclina hacia el puntero; al irse, el resorte de la hoja de estilos la regresa. */
function inclinar(caja, marco) {
  const poner = (x, y) => { marco.style.setProperty('--gira-x', `${-y * INCLINA}deg`); marco.style.setProperty('--gira-y', `${x * INCLINA}deg`); };
  caja.addEventListener('pointermove', e => {
    const r = caja.getBoundingClientRect(), de = (v, a, l) => Math.max(-1, Math.min(1, (v - a) / l * 2 - 1));
    poner(de(e.clientX, r.left, r.width), de(e.clientY, r.top, r.height));
  }, { passive: true });
  caja.addEventListener('pointerleave', () => poner(0, 0));
}
