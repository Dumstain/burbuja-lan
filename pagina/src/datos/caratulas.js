// Las portadas oficiales si están las de todos los juegos; si falta alguna, las nuestras: mezcladas se ven mal.
export function elegirCaratulas(juegos, nuestras, suyas) {
  const de = archivos => juegos.map(j => Object.entries(archivos).find(([ruta]) => ruta.endsWith(`/${j.imagen}.webp`))?.[1]);
  const oficiales = de(suyas).every(Boolean);
  return { fotos: de(oficiales ? suyas : nuestras), oficiales };
}
