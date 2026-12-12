; games/invaders.asm — a small Space Invaders-style game for the i8080
; Space Invaders machine (ARCHITECTURE.md, M10):
;   ROM        0000-1FFF   this program (bare metal, ORG 0000h)
;   work RAM   2000-23FF   game state (mirrored at 4000)
;   video RAM  2400-3FFF   112 x 64 braille cells, one byte per cell,
;                          row-major: addr = 2400h + row*112 + col.
;                          The M10 renderer maps each byte's bits to the
;                          2x4 pixel dot pattern; this game only writes
;                          0FFh (solid cell) and 00h (blank).
;   input      IN 1        bit0 CREDIT, bit2 1P START, bit4 FIRE,
;                          bit5 LEFT, bit6 RIGHT — the port layout of
;                          .git/openloop-ref/invaders-hardware.html.
; The game is a ROM image: byte 0000h is JMP START over the reset/RST
; slots. Assembled at 0000h by i8080-cli's build.rs through i8080-asm
; (M9); the .bin is never committed.
;
; Assembler syntax: labels with ':', ';', Intel numbers (H suffix),
; expressions; no conditional assembly, so loops are plain 8080 code.

; ---- machine constants
VRAM    EQU 2400H         ; video RAM base (112 x 64 cells)
WORK    EQU 2000H         ; work RAM base

; ---- game state (work RAM)
TX      EQU 2000H         ; DTEXT scratch: text column
TY      EQU 2001H         ; DTEXT scratch: text row
STATE   EQU 2002H         ; 0 title, 1 playing, 2 game over
CREDIT  EQU 2003H         ; credits inserted
LIVES   EQU 2004H         ; ships left
SHIPC   EQU 2005H         ; ship centre column
FX      EQU 2006H         ; fleet x offset (signed byte)
FY      EQU 2007H         ; fleet top row
FDIR    EQU 2008H         ; 0 = moving right, 1 = moving left
FRAMEK  EQU 2009H         ; frames until the next fleet step
ALIVE   EQU 2010H         ; 24 bytes: 1 alive / 0 dead, index r*8+c
BLX     EQU 2028H         ; bullet column (0FFh = none)
BLY     EQU 2029H         ; bullet row
EXPLC   EQU 202AH         ; explosion centre column
EXPLR   EQU 202BH         ; explosion centre row
EXPLT   EQU 202CH         ; explosion frames left
SCORE   EQU 202DH         ; 16-bit score (display capped at 9999)
WAVE    EQU 202FH         ; wave number
FRAMEC  EQU 2030H         ; frame counter (title blink)
LASTIN  EQU 2031H         ; previous IN 1 value (edge detection)
DIGBUF  EQU 2032H         ; one char + '$' for drawing a digit
RX      EQU 2035H         ; CLRRECT scratch: col0
RW      EQU 2036H         ; CLRRECT scratch: width
INRAW   EQU 2037H         ; last IN 1 reading
AFRAME  EQU 2038H         ; alien animation frame (0/1)
GOBC    EQU 2039H         ; game-over blink counter
BCX     EQU 203AH         ; bomb column (0FFh = no bomb in flight)
BCY     EQU 203BH         ; bomb row
BCNT    EQU 203CH         ; frames until the next bomb
SHIPR   EQU 203DH         ; ship respawn countdown (0 = ship on the field)
RND     EQU 203EH         ; bomb-pick LCG state (RND = 2*RND + 29)

; ---- screen geometry (cells)
; score digits row 0 cols 1/5/9/13; lives bars row 0 from col 92;
; aliens 4 wide x 3 tall, 12 cells apart, fleet top row FY, cols FX+4+12c;
; ship: cannon row 55 at SHIPC, bar row 56 at SHIPC-1..SHIPC+1;
; bullet spawns row 54, travels up; landing: FY >= 44.

        ORG 0000H
        JMP START
        DS 5
        RET               ; 0008 RST 1 — interrupts stay disabled (DI)
        DS 5
        RET               ; 0010 RST 2
        DS 5
        RET               ; 0018 RST 3
        DS 5
        RET               ; 0020 RST 4
        DS 5
        RET               ; 0028 RST 5
        DS 5
        RET               ; 0030 RST 6
        DS 5
        RET               ; 0038 RST 7

; ---- power-on: clear state + video, draw the title, wait for C then 1
START: DI
        LXI SP,23F0H
        LXI H,WORK
        MVI B,64
CLR1: MVI M,0
        INX H
        DCR B
        JNZ CLR1
        CALL CLEARVID
        MVI A,36          ; '$' terminates the DIGBUF digit string
        STA DIGBUF+1
        MVI A,3
        STA LIVES
        CALL DRAWTITLE

; ---- attract loop: poll IN 1 with edge detection; C adds a credit (the
; count is drawn, so the coin visibly takes effect), 1 (with a credit)
; starts; the coin line blinks.
TITLE: CALL DELAY
        IN 1
        MOV B,A
        ANI 01H           ; CREDIT bit
        JZ TC1
        LDA LASTIN
        ANI 01H
        JNZ TC1           ; already held — no new edge
        LDA CREDIT
        INR A
        STA CREDIT
        PUSH B            ; B holds the raw IN 1 value — survive DRAWCREDIT
        CALL DRAWCREDIT
        POP B
TC1: MOV A,B
        ANI 04H           ; 1P START bit
        JZ TNOSTART
        LDA CREDIT
        JZ TNOSTART       ; no credit — no start
        LDA LASTIN
        ANI 04H
        JNZ TNOSTART
        LDA CREDIT
        SUI 1
        STA CREDIT
        CALL STARTGAME
        JMP GAMEFRAME
TNOSTART: MOV A,B
        STA LASTIN
        LDA FRAMEC
        INR A
        STA FRAMEC
        ANI 20H
        JZ TDRAW
        MVI B,11          ; hide: erase the blinking coin line
        MVI D,34
        MVI C,7
        MVI E,89
        CALL CLRRECT
        JMP TTICK
TDRAW: LXI H,COINMSG
        MVI B,11
        MVI C,34
        CALL DTEXT
TTICK: JMP TITLE

; ---- a new game: reset state, clear the screen, draw everything
STARTGAME: MVI A,1
        STA STATE
        XRA A
        STA SCORE
        STA SCORE+1
        MVI A,3
        STA LIVES
        MVI A,56          ; ship near the centre
        STA SHIPC
        MVI A,0FFH
        STA BLX           ; no bullet
        XRA A
        STA EXPLT
        STA AFRAME
        MVI A,1
        STA WAVE
        MVI A,0FFH
        STA BCX           ; no bomb in flight
        MVI A,40
        STA BCNT          ; the first bomb comes in 40 frames
        XRA A
        STA SHIPR         ; the ship is on the field
        LDA FRAMEC        ; seed the bomb LCG from the title blink counter
        STA RND           ; (the same frames every test run, varied in play)
        CALL CLEARVID
        CALL DRAWSHIP
        CALL DROWNLIVES
        CALL DRAWDIGITS
        CALL RESETFLEET
        RET

; ---- one frame of play: input, fleet step, bullet, explosion timer
GAMEFRAME: CALL DELAY       ; the frame pacer: ~27k of this iteration's ~31k
        ; cycles (see DELAY) — without it the game loop spins thousands of
        ; times per second instead of one iteration per video frame.
        IN 1
        STA INRAW
        LDA INRAW
        ANI 20H           ; LEFT
        JZ GFNOL
        LDA SHIPC
        CPI 1
        JZ GFNOL          ; already at the left edge
        CALL ERASESHIP
        LDA SHIPC
        SUI 1
        STA SHIPC
        CALL DRAWSHIP
GFNOL: LDA INRAW
        ANI 40H           ; RIGHT
        JZ GFNOR
        LDA SHIPC
        CPI 110
        JNC GFNOR         ; already at the right edge
        CALL ERASESHIP
        LDA SHIPC
        INR A
        STA SHIPC
        CALL DRAWSHIP
GFNOR: LDA INRAW
        ANI 10H           ; FIRE
        JZ GFNOF
        LDA BLX
        CPI 0FFH
        JNZ GFNOF         ; one bullet at a time
        LDA SHIPC
        STA BLX
        MVI A,54
        STA BLY
        LDA BLX
        MOV B,A
        LDA BLY
        MOV D,A
        CALL PSET
GFNOF: LDA FRAMEK
        SUI 1
        STA FRAMEK
        JNZ GFCONT
        CALL ERASEFLEET
        CALL FLEETSTEP
        CALL KRESET       ; reload the wave's step period — without this the
                          ; fleet steps once per wave and then crawls at one
                          ; step per 256 frames
        LDA FY
        CPI 44
        JC GFNOLAND
        CALL LOSELIFE
        JMP GFCONT
GFNOLAND: CALL DRAWFLEET
GFCONT: CALL BULMOVE
        CALL BOMBSTEP
        LDA EXPLT
        ORA A             ; fresh Z — LDA leaves the flags BOMBSTEP set
        JZ GFNOEX
        DCR A
        STA EXPLT
        JNZ GFNOEX
        CALL ERASEEXPL
GFNOEX: LDA SHIPR         ; respawn countdown: 0 = ship on the field
        ORA A             ; fresh Z — the EXPLT block left stale flags
        JZ GFNORESP
        DCR A
        STA SHIPR
        JNZ GFNORESP
        CALL DRAWSHIP     ; the ship is back
GFNORESP: JMP GAMEFRAME

; ---- the fleet landed: lose a ship, reset it and the fleet, or end
LOSELIFE: LDA LIVES
        SUI 1
        STA LIVES
        JZ GAMEOVER
        LDA EXPLT         ; a live explosion would stay on screen
        ORA A             ; fresh Z — SUI above set Z only on the last life
        JZ LL1
        CALL ERASEEXPL
        XRA A
        STA EXPLT
LL1: CALL RESETFLEET   ; fleet back to the top, all aliens alive
        CALL ERASESHIP
        MVI A,56
        STA SHIPC
        CALL DRAWSHIP
        MVI A,0FFH
        STA BLX
        MVI A,0FFH
        STA BCX           ; no bomb in flight across the fleet reset
        MVI A,40
        STA BCNT
        XRA A
        STA SHIPR
        CALL ERASELIVES
        CALL DROWNLIVES
        RET

; ---- game over: draw the message, blink it three times, back to title
GAMEOVER: MVI A,2
        STA STATE
        LXI H,GOVERMSG
        MVI B,29
        MVI C,28
        CALL DTEXT
        MVI A,3
        STA GOBC
GOB1: MVI B,29          ; erase
        MVI D,28
        MVI C,7
        MVI E,53
        CALL CLRRECT
        MVI E,40
GOW1: CALL DELAY
        DCR E
        JNZ GOW1
        LXI H,GOVERMSG    ; draw
        MVI B,29
        MVI C,28
        CALL DTEXT
        MVI E,40
GOW2: CALL DELAY
        DCR E
        JNZ GOW2
        LDA GOBC
        SUI 1
        STA GOBC
        JNZ GOB1
TOTITLE: CALL CLEARVID
        XRA A
        STA STATE
        CALL DRAWTITLE
        JMP TITLE

; ---- fleet back to its starting place: all aliens alive, position and
; step period from the wave number (later waves start lower)
RESETFLEET: XRA A
        STA FX
        STA FDIR
        LDA WAVE
        SUI 1
        ADD A
        ADI 8             ; FY = 8 + 2*(wave-1)
        CPI 20
        JC RF1
        MVI A,20
RF1: STA FY
        LXI H,ALIVE
        MVI B,24
RF2: MVI M,1
        INX H
        DCR B
        JNZ RF2
        CALL DRAWFLEET
        LDA WAVE          ; step period: 12,10,8,6,4,3,3,...
        SUI 1
        CPI 6
        JC RF3
        MVI A,5
RF3: MOV L,A
        MVI H,0
        LXI D,PWAVE
        DAD D
        MOV A,M
        STA FRAMEK
        RET

; ---- KRESET: reload FRAMEK with this wave's fleet step period (the same
; table RESETFLEET uses); GAMEFRAME calls it after every fleet step.
KRESET: LDA WAVE
        SUI 1
        CPI 6
        JC KR1
        MVI A,5
KR1: MOV L,A
        MVI H,0
        LXI D,PWAVE
        DAD D
        MOV A,M
        STA FRAMEK
        RET

; ---- fill video RAM with 0 (28 pages of 256 cells)
CLEARVID: LXI H,VRAM
        MVI B,28
CV1: MVI C,0
CV2: MVI M,0
        INX H
        DCR C
        JNZ CV2
        DCR B
        JNZ CV1
        RET

; ---- the title screen: name, demo fleet, ship, instructions
DRAWTITLE: LXI H,TITLEMSG
        MVI B,14
        MVI C,6
        CALL DTEXT
        MVI D,16          ; five demo aliens
        MVI B,8
        CALL DRAWAL
        MVI D,16
        MVI B,30
        CALL DRAWAL
        MVI D,16
        MVI B,52
        CALL DRAWAL
        MVI D,16
        MVI B,74
        CALL DRAWAL
        MVI D,16
        MVI B,96
        CALL DRAWAL
        MVI B,55          ; the ship
        MVI D,24
        CALL DRAWSHIPAT
        LXI H,COINMSG
        MVI B,11
        MVI C,34
        CALL DTEXT
        LXI H,STARTMSG
        MVI B,8
        MVI C,42          ; row 42: a 7-row glyph here would overlap COINMSG's
        CALL DTEXT        ; bottom row (row 40) if it started at row 40
        RET

; ---- DRAWCREDIT: draw the credit count on the attract screen (VRAM rows
; 50-56, below STARTMSG): the "CREDITS" label at col 40, the count digit at
; col 82. Clobbers A, B, C, D, E, HL — callers that need B (the raw IN 1
; value) push/pop it around this call.
DRAWCREDIT: LXI H,CREDITMSG
        MVI B,40
        MVI C,50
        CALL DTEXT
        LDA CREDIT
        ADI 48            ; '0' + count (credits stay a single digit)
        STA DIGBUF
        LXI H,DIGBUF
        MVI B,82
        MVI C,50
        JMP DTEXT

; ---- pixel primitives
; XY: B = col (0..111), D = row (0..63) -> HL = VRAM + row*112 + col.
; Clobbers A, C, HL and the flags; preserves B, D, E.
XY: MOV A,D
        RLC               ; A = 2*row (row <= 63)
        MOV C,A           ; C = ROWTAB byte index
        LXI H,ROWTAB
        MOV A,L
        ADD C
        MOV L,A
        MOV A,H
        ACI 0
        MOV H,A           ; HL = &ROWTAB[row]
        MOV A,M           ; A = low byte of the row base
        PUSH PSW          ; (XY must preserve E — use the stack)
        INX H
        MOV A,M           ; A = high byte of the row base
        MOV H,A
        POP PSW           ; A = low byte
        ADD B             ; + col
        MOV L,A
        MOV A,H
        ACI 0
        MOV H,A           ; HL = ROWTAB[row] + col
        RET

; PSET: B = col, D = row -> cell = 0FFh (solid). Clobbers A, C, HL.
PSET: CALL XY
        MVI M,0FFH
        RET

; PCLR: B = col, D = row -> cell = 00h (blank). Clobbers A, C, HL.
PCLR: CALL XY
        MVI M,0
        RET

; CLRLINE: B = col0, D = row, E = count (>= 1) -> clear E cells from the
; left. Consumes B and E; clobbers A, C, HL; preserves D.
CLRLINE: CALL PCLR
        INR B
        DCR E
        JNZ CLRLINE
        RET

; CLRRECT: B = col0, D = row0, C = rows, E = cols -> clear the rectangle.
; Clobbers A, B, C, D, E, HL (callers that need them save first).
CLRRECT: MOV A,B
        STA RX
        MOV A,E
        STA RW
        MOV A,C
        PUSH PSW          ; rows counter on the stack
CR1: POP PSW
        ORA A             ; fresh Z from the row count — POP restores stale
        JZ CR2            ; flags, and DCR-before-test would clear rows-1
        DCR A             ; rows (the ship's trail, the fleet's smear)
        PUSH PSW
        LDA RX
        MOV B,A
        LDA RW
        MOV E,A
        CALL CLRLINE
        INR D
        JMP CR1
CR2: RET

; DRAWBITS: A = 5-bit row pattern (bit i = cell i, bit 0 leftmost),
; B = col, D = row -> PSET every lit cell. Clobbers A, B, C, E, HL;
; preserves D.
DRAWBITS: MVI E,5
DB1: RAR               ; carry = the next bit, A shifts for the next
        JNC DB3
        PUSH PSW          ; the shifted pattern must survive PSET
        CALL PSET
        POP PSW
DB3: INR B
        DCR E
        JNZ DB1
        RET

; DTEXT: HL = '$'-terminated string (upper case, digits, space),
; B = col, C = row -> draw it; each char is a 5x7 cell glyph, 6 cells
; advance. Clobbers A, B, C, D, E, HL.
DTEXT: MOV A,B
        STA TX
        MOV A,C
        STA TY
DT1: MOV A,M
        CPI 36            ; '$'
        JZ DT9
        INX H
        PUSH H            ; string for the next char
        SUI 32            ; space -> 0, '0' -> 16, 'A' -> 33
        JZ DTF
        CPI 26
        JC DTD            ; digit: 16..25
        SUI 22            ; letter: 33..58 -> 11..36
        JMP DTF
DTD: SUI 15            ; digit: 16..25 -> 1..10
DTF: MVI H,0
        MOV L,A
        MOV C,A
        MVI B,0
        DAD H
        DAD H
        DAD H
        MOV A,L
        SUB C
        MOV L,A
        MOV A,H
        SBB B
        MOV H,A
        LXI D,FONT
        DAD D             ; HL = the glyph's 7 row bytes
        PUSH H
        POP D             ; DE = glyph; string stays on the stack
        LDA TX
        MOV B,A           ; B = col
        LDA TY
        MOV D,A           ; D = row
        MVI A,7
        PUSH PSW
DTR: POP PSW
        ORA A             ; fresh Z from the row count — POP restores the
        JZ DTCH           ; stale flags; test-then-decrement (as in CLRRECT)
        DCR A             ; draws all 7 glyph rows, not 6
        PUSH PSW
        LDA TX
        MOV B,A           ; col again (DRAWBITS consumes B)
        MOV A,M           ; the glyph row byte
        INX H
        PUSH H
        CALL DRAWBITS
        POP H
        INR D
        JMP DTR
DTCH: POP H             ; string for the next char
        LDA TX
        ADI 6
        STA TX
        JMP DT1
DT9: RET

; ---- score display
; DIVB: HL = value, DE = divisor -> B = quotient, HL = remainder
; (repeated subtraction; the score stays below 10000). Clobbers A.
DIVB: MVI B,0
DB2: MOV A,H
        CMP D
        JC DB5
        JNZ DB4
        MOV A,L
        CMP E
        JC DB5
DB4: MOV A,L
        SUB E
        MOV L,A
        MOV A,H
        SBB D
        MOV H,A
        INR B
        JMP DB2
DB5: RET

; DRAWDIGITS: erase and redraw SCORE as four digits, top left.
; Each DIVB leaves its remainder in HL, but PDIG/DTEXT clobbers HL (the
; string pointer) — so every remainder is pushed before the digit is drawn
; and popped back before the next division. Without this, digits 2-4 divide
; the DIGBUF pointer (2033h = 8243) instead of the remainder and the HUD
; redraws the same garble forever: the score is never observable.
DRAWDIGITS: MVI B,1
        MVI D,0
        MVI C,7
        MVI E,17          ; clear cols 1-17: the full four-digit span
                          ; (digit 4 at col 13 is 5 cells wide)
        CALL CLRRECT
        LHLD SCORE
        LXI D,1000
        CALL DIVB         ; B = thousands, HL = remainder
        PUSH H            ; the remainder must survive PDIG
        MOV A,B
        ADI 48            ; '0'
        MVI B,1
        CALL PDIG
        POP H
        LXI D,100
        CALL DIVB
        PUSH H
        MOV A,B
        ADI 48
        MVI B,5
        CALL PDIG
        POP H
        LXI D,10
        CALL DIVB
        PUSH H
        MOV A,B
        ADI 48
        MVI B,9
        CALL PDIG
        POP H             ; HL = the last remainder = the units digit
        MOV A,L
        ADI 48
        MVI B,13
        CALL PDIG
        RET

; PDIG: A = digit char, B = column -> draw it at row 0 via DIGBUF.
PDIG: STA DIGBUF
        LXI H,DIGBUF
        MVI C,0
        JMP DTEXT

; ---- ship
; DRAWSHIPAT: B = centre col, D = cannon row -> cannon + 3-cell bar.
; Clobbers A, B, D, HL.
DRAWSHIPAT: CALL PSET         ; cannon
        INR D
        DCR B
        CALL PSET         ; bar: B-1, B, B+1 on row D+1
        INR B
        CALL PSET
        INR B
        CALL PSET
        RET

; DRAWSHIP: draw the ship at SHIPC, row 55.
DRAWSHIP: LDA SHIPC
        MOV B,A
        MVI D,55
        JMP DRAWSHIPAT

; ERASESHIP: clear the ship's 2x3 box at SHIPC-1, row 55.
ERASESHIP: LDA SHIPC
        SUI 1
        MOV B,A
        MVI D,55
        MVI C,2
        MVI E,3
        JMP CLRRECT

; ---- aliens
; DRAWAL: B = col, D = row -> one 4x3 alien, frame from AFRAME.
; Clobbers A, B, C, E, HL; preserves D.
DRAWAL: MOV E,B           ; E = col copy (PSET consumes B)
        LDA AFRAME
        CPI 1
        JNZ DA0
        ; frame 1: legs out on top row, tucked on bottom
        MOV B,E
        CALL PSET
        INR B
        INR B
        INR B
        CALL PSET         ; (col+3, row)
        INR D
        MOV B,E
        CALL PSET
        INR B
        CALL PSET
        INR B
        CALL PSET
        INR B
        CALL PSET
        INR D
        MOV B,E
        INR B
        CALL PSET
        INR B
        CALL PSET
        DCR D
        DCR D
        RET
DA0: MOV B,E
        INR B
        CALL PSET
        INR B
        CALL PSET
        INR D
        MOV B,E
        CALL PSET
        INR B
        CALL PSET
        INR B
        CALL PSET
        INR B
        CALL PSET
        INR D
        MOV B,E
        CALL PSET
        INR B
        INR B
        INR B
        CALL PSET
        DCR D
        DCR D
        RET

; ---- lives: one 3-cell bar per ship, top right
DROWNLIVES: MVI E,0           ; icon counter (PSET preserves E)
        MVI B,92
DL1: LDA LIVES
        CMP E             ; carry = LIVES < icon number
        JC DLX
        MVI D,0
        CALL PSET
        INR B
        CALL PSET
        INR B
        CALL PSET
        INR B
        INR E
        JMP DL1
DLX: RET

; ERASELIVES: clear the lives row region.
ERASELIVES: MVI B,92
        MVI D,0
        MVI C,1
        MVI E,12
        JMP CLRRECT

; ---- explosion: 3x3 flash around (EXPLC, EXPLR)
DRAWEXPL: LDA EXPLR
        SUI 1
        MOV D,A
        LDA EXPLC
        SUI 1
        MOV B,A
        CALL PSET
        INR B
        CALL PSET
        INR B
        CALL PSET
        LDA EXPLR
        MOV D,A
        LDA EXPLC
        SUI 1
        MOV B,A
        CALL PSET
        INR B
        CALL PSET
        INR B
        CALL PSET
        LDA EXPLR
        INR A
        MOV D,A
        LDA EXPLC
        SUI 1
        MOV B,A
        CALL PSET
        INR B
        CALL PSET
        INR B
        CALL PSET
        RET

; ERASEEXPL: clear the explosion box.
ERASEEXPL: LDA EXPLC
        SUI 1
        MOV B,A
        LDA EXPLR
        SUI 1
        MOV D,A
        MVI C,3
        MVI E,3
        JMP CLRRECT

; ---- fleet drawing / erasing: walk the 24-alive mask; alive aliens are
; drawn (ERASEFLEET clears their 4x3 boxes). C = the mask index, saved
; across the sprite calls on the stack.
DRAWFLEET: LXI H,ALIVE
        MVI C,0
DFL1: MOV A,C           ; HL = ALIVE + C
        MOV L,A
        MVI H,0
        LXI D,ALIVE
        DAD D
        MOV A,M
        CPI 1
        JNZ DFLNEXT
        ; col = FX + 4 + 12*(C AND 7)
        MOV A,C
        ANI 07H
        MOV L,A
        MVI H,0
        LXI D,MUL12
        DAD D
        MOV A,M
        MOV E,A
        LDA FX
        ADD E
        ADI 4
        MOV B,A           ; B = col
        ; row = FY + FROW[C]  (4*(C/8); FROW replaces the rotate-as-shift
        ; trap — RRC x3 sent odd columns to ignored video addresses)
        MOV A,C
        MOV L,A
        MVI H,0
        LXI D,FROW
        DAD D
        MOV E,M
        LDA FY
        ADD E
        MOV D,A           ; D = row
        PUSH B            ; keep col and the mask index
        CALL DRAWAL
        POP B
DFLNEXT: INR C           ; the dead-alien jump lands here too: C must advance
        MOV A,C
        CPI 24
        JC DFL1
        RET

ERASEFLEET: LXI H,ALIVE
        MVI C,0
EFL1: MOV A,C
        MOV L,A
        MVI H,0
        LXI D,ALIVE
        DAD D
        MOV A,M
        CPI 1
        JNZ EFLNEXT
        MOV A,C
        ANI 07H
        MOV L,A
        MVI H,0
        LXI D,MUL12
        DAD D
        MOV A,M
        MOV E,A
        LDA FX
        ADD E
        ADI 4
        MOV B,A
        MOV A,C
        MOV L,A
        MVI H,0
        LXI D,FROW
        DAD D
        MOV E,M           ; 4*(C/8) via the band table
        LDA FY
        ADD E
        MOV D,A
        PUSH B            ; keep col and the mask index
        MVI C,3
        MVI E,4
        CALL CLRRECT
        POP B
EFLNEXT: INR C
        MOV A,C
        CPI 24
        JC EFL1
        RET

; ---- FLEETSTEP: one step of the whole fleet. Toggle the animation
; frame, find the leftmost/rightmost alive column, move one cell; at an
; edge the fleet drops two rows and reverses. Clobbers A, B, C, D, HL.
FLEETSTEP: LDA AFRAME
        XRI 1
        STA AFRAME
        LXI H,ALIVE
        MVI C,0
        MVI B,8           ; B = leftmost alive column
        MVI D,0           ; D = rightmost alive column
FST1: MOV A,M
        CPI 1
        JNZ FST2
        MOV A,C
        ANI 07H
        CMP B
        JC FSTUPD
        JMP FST4
FSTUPD: MOV B,A
FST4: MOV A,C
        ANI 07H
        CMP D
        JC FST2
        MOV D,A
FST2: INR C
        INX H
        MOV A,C
        CPI 24
        JC FST1
        LDA FDIR
        CPI 1
        JNZ FSTR
        ; moving left: edge = FX + 4 + 12*mincol; reverse at <= 1
        MOV A,B
        MOV L,A
        MVI H,0
        LXI D,MUL12
        DAD D
        MOV A,M
        MOV B,A
        LDA FX
        ADD B
        ADI 4
        CPI 2
        JC FSLEFTDROP
        LDA FX
        SUI 1
        STA FX
        RET
FSLEFTDROP: LDA FY
        ADI 2
        STA FY
        XRA A
        STA FDIR
        RET
FSTR: MOV A,D
        MOV L,A
        MVI H,0
        LXI D,MUL12
        DAD D
        MOV A,M
        MOV B,A
        LDA FX
        ADD B
        ADI 7
        CPI 110
        JC FSTRMOVE
        LDA FY
        ADI 2
        STA FY
        MVI A,1
        STA FDIR
        RET
FSTRMOVE: LDA FX
        INR A
        STA FX
        RET

; ---- BULMOVE: advance the bullet two rows, erase/redraw it, and test
; it against every alive alien. A hit kills the alien, adds its points
; (30/20/10 by band, capped at 9999), flashes an explosion and checks
; for a cleared wave. Clobbers A, B, C, D, E, HL.
BULMOVE: LDA BLX
        CPI 0FFH
        JZ BMEND
        MOV B,A           ; erase the bullet's old cell
        LDA BLY
        MOV D,A
        CALL PCLR
        LDA BLY
        SUI 2             ; two rows a frame: the fleet walks ~3 cells while
                          ; a 1-row bullet climbs from row 54 to the fleet,
                          ; so a shot aimed at a live alien always lands
        STA BLY
        CPI 3
        JC BMGONE         ; row < 3: off the top (rows stay even from 54,
                          ; so the 0FFh wrap can never happen)
        MVI C,0           ; scan the alive mask
BMS1: MOV A,C
        MOV L,A
        MVI H,0
        LXI D,ALIVE
        DAD D
        MOV A,M
        CPI 1
        JNZ BMSNEXT
        ; col = FX + 4 + 12*(C AND 7) -> B, row = FY + 4*(C/8) -> D
        MOV A,C
        ANI 07H
        MOV L,A
        MVI H,0
        LXI D,MUL12
        DAD D
        MOV A,M
        MOV E,A
        LDA FX
        ADD E
        ADI 4
        MOV B,A
        LDA BLX
        CMP B
        JC BMSNEXT        ; bullet left of the alien
        LDA BLX
        SUB B
        CPI 4
        JNC BMSNEXT       ; bullet right of the alien
        ; row range:
        MOV A,C
        MOV L,A
        MVI H,0
        LXI D,FROW
        DAD D
        MOV E,M           ; 4*(C/8) via the band table
        LDA FY
        ADD E
        MOV D,A
        LDA BLY
        SUB D
        CPI 3
        JNC BMSNEXT       ; bullet above or below the alien
        JMP BMHIT
BMSNEXT: INR C
        MOV A,C
        CPI 24
        JC BMS1
        ; no hit: redraw at the new position
        LDA BLX
        MOV B,A
        LDA BLY
        MOV D,A
        CALL PSET
        RET
BMHIT: MOV A,C           ; the alien dies
        MOV L,A
        MVI H,0
        LXI D,ALIVE
        DAD D
        MVI M,0
        MOV A,C           ; points = POINTS[C] (expanded per band below)
        MOV L,A
        MVI H,0
        LXI D,POINTS
        DAD D
        MOV A,M
        MOV C,A
        LHLD SCORE        ; SCORE += points
        MOV A,L
        ADD C
        MOV L,A
        MOV A,H
        ACI 0
        MOV H,A
        SHLD SCORE
        LHLD SCORE        ; cap the display at 9999
        MOV A,H
        CPI 027H
        JC BMNOCAP
        JNZ BMSETCAP
        MOV A,L
        CPI 010H
        JNC BMSETCAP
BMNOCAP: LDA BLX
        STA EXPLC
        LDA BLY
        STA EXPLR
        MVI A,6
        STA EXPLT
        CALL DRAWDIGITS
        CALL DRAWEXPL
        MVI A,0FFH
        STA BLX
        CALL CHECKWAVE
        RET
BMSETCAP: LHLD SCORE
        MVI H,027H
        MVI L,010H
        SHLD SCORE
        JMP BMNOCAP
BMGONE: MVI A,0FFH
        STA BLX
        RET
BMEND: RET

; ---- CHECKWAVE: every alien dead -> the next wave starts
CHECKWAVE: LXI H,ALIVE
        MVI C,0
CW1: MOV A,M
        CPI 1
        JZ CWR            ; someone is still alive
        INX H
        INR C
        MOV A,C
        CPI 24
        JC CW1
        CALL NEWWAVE
CWR: RET

NEWWAVE: LDA WAVE
        INR A
        STA WAVE
        CALL RESETFLEET
        RET

; ---- BOMBSTEP: the alien bomb. One bomb at a time; BCX = 0FFh when none.
; The bomb is aimed: it spawns in the column the ship occupies, just below
; a random live alien, and falls one row a frame. It hits the ship on the
; cannon row (55) while the ship is still there (SHIPR = 0) — the ship
; dodges by moving out of the column before it arrives. A hit costs a ship:
; explosion, SHIPR respawn countdown, one life less, GAME OVER on the last.
; Clobbers A, B, C, D, E, HL.
BOMBSTEP: LDA BCX
        CPI 0FFH
        JZ BSPAWN         ; no bomb: count down to the next one
        ; --- in flight: erase the old cell, fall one row
        LDA BCY
        MOV D,A
        LDA BCX
        MOV B,A
        CALL PCLR
        LDA BCY
        INR A
        STA BCY
        CPI 57
        JNC BOMBKILL      ; landed below the ship line: spent, cell erased
        ; --- hit the ship? only while the ship is present
        LDA SHIPR
        ORA A             ; fresh Z — the CPI 57 above left Z clear
        JNZ BSNOHIT
        LDA BCY
        CPI 55
        JNZ BSNOHIT
        LDA BCX
        MOV B,A
        LDA SHIPC
        CMP B             ; Z = the ship is still in the bomb's column
        JNZ BSNOHIT       ; it dodged
        JMP BOMBHIT
BSNOHIT: LDA BCX
        MOV B,A
        LDA BCY
        MOV D,A
        CALL PSET         ; draw the bomb at its new row
        RET
BOMBKILL: MVI A,0FFH
        STA BCX
        MVI A,30
        STA BCNT          ; the next bomb comes in 30 frames
        RET
BSPAWN: LDA BCNT
        DCR A
        STA BCNT
        JNZ BSPAWN9       ; still counting down
        ; --- spawn: pick a random live alien (LCG), drop a bomb aimed at
        ; the ship's column just below it
BSPAWNR: LDA RND
        ADD A             ; RND = 2*RND + 29
        ADI 29
        STA RND
        ANI 1FH
        CPI 24
        JNC BSPAWNR       ; index 24..31: re-roll
        MOV L,A           ; E = FROW[index] = the band's row offset
        MVI H,0
        LXI D,FROW
        DAD D
        MOV E,M
        MOV L,A           ; A still holds the index: is that alien alive?
        MVI H,0
        LXI D,ALIVE
        DAD D
        MOV A,M
        CPI 1
        JZ BSPAWN1
        MVI A,3           ; nobody there: try again soon
        STA BCNT
        RET
BSPAWN1: LDA SHIPC
        STA BCX           ; aimed at the ship's current column
        LDA FY
        ADD E
        ADI 3             ; just below the alien's 3-row band
        STA BCY
        LDA BCX
        MOV B,A
        LDA BCY
        MOV D,A
        CALL PSET
        MVI A,40
        STA BCNT          ; the next bomb comes in 40 frames
        RET
BSPAWN9: RET

; BOMBHIT: the bomb found the ship. Erase the ship, flash an explosion
; where it stood, start the respawn countdown, spend a life, and end the
; game on the last ship (GAMEOVER never returns — it blinks, then the
; title).
BOMBHIT: CALL ERASESHIP
        LDA SHIPC
        STA EXPLC
        MVI A,55
        STA EXPLR
        MVI A,6
        STA EXPLT
        CALL DRAWEXPL
        MVI A,0FFH
        STA BCX           ; the bomb is spent (its cell went with the ship box)
        MVI A,30
        STA BCNT
        MVI A,12
        STA SHIPR         ; respawn countdown (GAMEFRAME redraws at 0)
        CALL ERASELIVES
        LDA LIVES
        SUI 1
        STA LIVES
        CALL DROWNLIVES
        LDA LIVES
        ORA A             ; fresh Z — DROWNLIVES's last CMP left Z clear
        JZ GAMEOVER       ; the last ship: game over
        RET

; ---- DELAY: the frame pacer. One pass is 3.85k cycles; the main loops
; (attract, game, game-over) each call it once per iteration, so a full
; iteration costs ~31k of the machine's ~33k cycles per frame (1.9968 MHz /
; 60 fps, GOAL.md) — the game runs at the machine's real frame rate.
DELAY: MVI B,7
DL2: MVI C,0
DL3: DCR C
        JNZ DL3
        DCR B
        JNZ DL2
        RET

; ---- messages ('$' terminated; upper case, digits, space only)
TITLEMSG DB 'SPACE INVADERS$'
COINMSG  DB 'PUSH C FOR COIN$'
CREDITMSG DB 'CREDITS$'
STARTMSG DB 'PRESS 1 TO START$'
GOVERMSG DB 'GAME OVER$'

; ---- FONT: 37 glyphs x 7 row bytes; index 0 = space, 1-10 = '0'-'9',
; 11-36 = 'A'-'Z'. Each row byte: bit i = cell i left to right — bit 0 is
; the LEFTMOST cell, because DRAWBITS RARs bit 0 first into the leftmost
; cell. (T1: these bytes were once stored MSB-first, i.e. bit 4 leftmost,
; the opposite of this comment — every glyph then rendered mirrored.)
FONT: DB 0,0,0,0,0,0,0          ; space
        DB 0EH,11H,19H,15H,13H,11H,0EH  ; 0
        DB 04H,06H,04H,04H,04H,04H,0EH  ; 1
        DB 0EH,11H,10H,08H,04H,02H,1FH  ; 2
        DB 1FH,08H,04H,08H,10H,11H,0EH  ; 3
        DB 08H,0CH,0AH,09H,1FH,08H,08H  ; 4
        DB 1FH,01H,0FH,10H,10H,11H,0EH  ; 5
        DB 0CH,02H,01H,0FH,11H,11H,0EH  ; 6
        DB 1FH,10H,08H,04H,02H,02H,02H  ; 7
        DB 0EH,11H,11H,0EH,11H,11H,0EH  ; 8
        DB 0EH,11H,11H,1EH,10H,11H,0EH  ; 9
        DB 0EH,11H,11H,1FH,11H,11H,11H  ; A
        DB 0FH,11H,11H,0FH,11H,11H,0FH  ; B
        DB 0EH,11H,01H,01H,01H,11H,0EH  ; C
        DB 0FH,11H,11H,11H,11H,11H,0FH  ; D
        DB 1FH,01H,01H,0FH,01H,01H,1FH  ; E
        DB 1FH,01H,01H,0FH,01H,01H,01H  ; F
        DB 0EH,11H,01H,1DH,11H,11H,0EH  ; G
        DB 11H,11H,11H,1FH,11H,11H,11H  ; H
        DB 0EH,04H,04H,04H,04H,04H,0EH  ; I
        DB 1CH,08H,08H,08H,08H,09H,06H  ; J
        DB 11H,09H,05H,03H,05H,09H,11H  ; K
        DB 01H,01H,01H,01H,01H,01H,1FH  ; L
        DB 11H,1BH,15H,15H,11H,11H,11H  ; M
        DB 11H,13H,15H,19H,11H,11H,11H  ; N
        DB 0EH,11H,11H,11H,11H,11H,0EH  ; O
        DB 0FH,11H,11H,0FH,01H,01H,01H  ; P
        DB 0EH,11H,11H,11H,15H,09H,16H  ; Q
        DB 0FH,11H,11H,0FH,05H,09H,11H  ; R
        DB 0EH,11H,01H,1EH,01H,11H,0EH  ; S
        DB 1FH,04H,04H,04H,04H,04H,04H  ; T
        DB 11H,11H,11H,11H,11H,11H,0EH  ; U
        DB 11H,11H,11H,11H,11H,0AH,04H  ; V
        DB 11H,11H,11H,15H,15H,1BH,11H  ; W
        DB 11H,11H,0AH,04H,0AH,11H,11H  ; X
        DB 11H,11H,0AH,04H,04H,04H,04H  ; Y
        DB 1FH,10H,08H,04H,02H,01H,1FH  ; Z

; ---- ROWTAB: video address of each screen row. The game draws its row 0 at
; the TOP of the picture, but video byte 2400 is the LOWER-left corner
; (GOAL.md) and the braille renderer reads VRAM row 0 as the grid bottom —
; so game row r lives at VRAM + (63-r)*112, i.e. this table runs backwards.
ROWTAB: DW VRAM+63*112,VRAM+62*112,VRAM+61*112,VRAM+60*112,VRAM+59*112,VRAM+58*112,VRAM+57*112,VRAM+56*112
        DW VRAM+55*112,VRAM+54*112,VRAM+53*112,VRAM+52*112,VRAM+51*112,VRAM+50*112,VRAM+49*112,VRAM+48*112
        DW VRAM+47*112,VRAM+46*112,VRAM+45*112,VRAM+44*112,VRAM+43*112,VRAM+42*112,VRAM+41*112,VRAM+40*112
        DW VRAM+39*112,VRAM+38*112,VRAM+37*112,VRAM+36*112,VRAM+35*112,VRAM+34*112,VRAM+33*112,VRAM+32*112
        DW VRAM+31*112,VRAM+30*112,VRAM+29*112,VRAM+28*112,VRAM+27*112,VRAM+26*112,VRAM+25*112,VRAM+24*112
        DW VRAM+23*112,VRAM+22*112,VRAM+21*112,VRAM+20*112,VRAM+19*112,VRAM+18*112,VRAM+17*112,VRAM+16*112
        DW VRAM+15*112,VRAM+14*112,VRAM+13*112,VRAM+12*112,VRAM+11*112,VRAM+10*112,VRAM+9*112,VRAM+8*112
        DW VRAM+7*112,VRAM+6*112,VRAM+5*112,VRAM+4*112,VRAM+3*112,VRAM+2*112,VRAM+1*112,VRAM+0*112

; ---- MUL12: 12 * n for n = 0..7 (alien column spacing)
MUL12: DB 0,12,24,36,48,60,72,84

; ---- POINTS: score per alien kill, one entry per alive-mask index
; (top band worth most); expanded from the old 3-entry table because the
; hit code indexes it directly by C, not by C/8
POINTS: DB 30,30,30,30,30,30,30,30
        DB 20,20,20,20,20,20,20,20
        DB 10,10,10,10,10,10,10,10

; ---- FROW: 4*(C/8) per alive-mask index — the fleet band's row offset.
; (RRC x3 "divide by 8" rotates the low bits back to the top: odd columns
; landed at ignored video addresses, invisible and unhittable.)
FROW:   DB 0,0,0,0,0,0,0,0
        DB 4,4,4,4,4,4,4,4
        DB 8,8,8,8,8,8,8,8

; ---- PWAVE: fleet step period by wave (wave-1, clamped at 5)
PWAVE: DB 12,10,8,6,4,3

        END
