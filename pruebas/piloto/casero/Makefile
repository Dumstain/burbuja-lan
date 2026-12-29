# Se compila con devkitPPC y libogc de devkitPro (imagen oficial devkitpro/devkitppc).
include $(DEVKITPPC)/gamecube_rules

CFLAGS  := -O2 -Wall $(MACHDEP) -I$(LIBOGC_INC)
LDFLAGS := $(MACHDEP) -L$(LIBOGC_LIB)

todo: prueba.dol cargador.bin

prueba.elf: main.o
	$(CC) $^ $(LDFLAGS) -logc -lm -o $@
prueba.dol: prueba.elf
	elf2dol $< $@
cargador.elf: cargador.s
	$(CC) -nostdlib -nostartfiles -Wl,-Ttext=0x81200000,-e,_start,--build-id=none $< -o $@
cargador.bin: cargador.elf
	$(OBJCOPY) -O binary -j .text $< $@
