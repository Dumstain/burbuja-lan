// El video grande, si lo hay. Hasta que alguien toca «Ver el video» es un enlace al archivo y no se pide nada; la escena se detiene mientras se ve.
export function cuidarCine() {
  const cine = document.getElementById('cine'), enlace = document.getElementById('ver-video'), video = cine?.querySelector('video');
  if (!cine) return;
  const avisar = () => document.dispatchEvent(new Event('tapar'));
  let fuera = false;

  enlace.addEventListener('click', e => {
    if (e.ctrlKey || e.metaKey || e.shiftKey || e.altKey) return;
    e.preventDefault();
    if (!video.poster) {
      video.poster = video.dataset.poster;
      for (const s of video.children) s.src = s.dataset.src;
      video.load();
    }
    cine.showModal();
    avisar();
    video.play().catch(() => {});
  });
  cine.querySelector('button').addEventListener('click', () => cine.close());
  // Solo si el toque empezó y acabó fuera: soltar ahí la barra de avance no cierra.
  cine.addEventListener('pointerdown', e => { fuera = e.target === cine; });
  cine.addEventListener('click', e => { if (fuera && e.target === cine) cine.close(); });
  // Safari no enfoca un enlace al tocarlo, así que el foco se regresa a mano.
  cine.addEventListener('close', () => { video.pause(); avisar(); enlace.focus({ preventScroll: true }); });
}
