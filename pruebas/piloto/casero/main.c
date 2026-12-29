// Programa casero para probar el juego en red de Dolphin: enseña un contador y los cuatro controles, y los escribe en el registro.
// No es un juego y no trae nada de nadie. Licencia MIT, como el resto de Burbuja LAN. Usa libogc, de devkitPro.
#include <gccore.h>
#include <ogc/system.h>
#include <stdio.h>

int main(void) {
  VIDEO_Init();
  PAD_Init();
  GXRModeObj *modo = VIDEO_GetPreferredMode(NULL);
  void *pantalla = MEM_K0_TO_K1(SYS_AllocateFramebuffer(modo));
  console_init(pantalla, 20, 20, modo->fbWidth, modo->xfbHeight, modo->fbWidth * VI_DISPLAY_PIX_SZ);
  VIDEO_Configure(modo);
  VIDEO_SetNextFramebuffer(pantalla);
  VIDEO_SetBlack(FALSE);
  VIDEO_Flush();
  VIDEO_WaitVSync();
  if (modo->viTVMode & VI_NON_INTERLACE) VIDEO_WaitVSync();

  u32 antes[4] = {0, 0, 0, 0};
  for (u32 n = 0;; n++) {
    PAD_ScanPads();
    u32 b[4];
    int cambio = 0;
    for (int i = 0; i < 4; i++) {
      b[i] = PAD_ButtonsHeld(i);
      cambio |= b[i] != antes[i];
      antes[i] = b[i];
    }
    printf("\x1b[3;0H   Burbuja LAN: programa de prueba\n\n   cuadro %u\n\n", (unsigned)n);
    for (int i = 0; i < 4; i++) printf("   control %d: %04x\n", i + 1, (unsigned)b[i]);
    if (cambio || n % 60 == 0)
      SYS_Report("PRUEBA cuadro=%u c1=%04x c2=%04x c3=%04x c4=%04x\n", (unsigned)n, (unsigned)b[0], (unsigned)b[1], (unsigned)b[2], (unsigned)b[3]);
    VIDEO_WaitVSync();
  }
}
