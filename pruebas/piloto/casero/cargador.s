# Cargador del disco de prueba: entrega uno por uno los pedazos del programa que anotó disco.py y al final dice dónde empieza.
# Es propio y no usa pila ni bibliotecas. Va siempre en 0x81200000.
    .section .text
    .globl _start
_start:                         # r3, r4 y r5: dónde dejar las tres funciones
    lis     6, prepara@h
    ori     6, 6, prepara@l
    stw     6, 0(3)
    lis     6, sigue@h
    ori     6, 6, sigue@l
    stw     6, 0(4)
    lis     6, termina@h
    ori     6, 6, termina@l
    stw     6, 0(5)
    blr
prepara:
    blr
sigue:                          # r3, r4 y r5: dónde dejar destino, tamaño y lugar en el disco
    lis     6, lugar@h
    ori     6, 6, lugar@l
    lwz     7, 0(6)
    lwz     8, 4(7)
    cmpwi   8, 0
    beq     ya
    lwz     9, 0(7)
    stw     9, 0(3)
    stw     8, 0(4)
    lwz     9, 8(7)
    stw     9, 0(5)
    addi    7, 7, 12
    stw     7, 0(6)
    li      3, 1
    blr
ya:
    li      3, 0
    blr
termina:
    lis     6, entrada@h
    ori     6, 6, entrada@l
    lwz     3, 0(6)
    blr
    .balign 4
lugar:
    .long   tabla
    .org    0x100
entrada:                        # disco.py escribe aquí dónde empieza el programa…
    .long   0
tabla:                          # …y aquí sus pedazos: destino, tamaño, lugar en el disco
    .space  12 * 20
