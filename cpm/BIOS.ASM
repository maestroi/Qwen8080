;	BIOS for the i8080 CP/M 2.2 emulator — written for this project
;	(licence: this project's own, see LICENSES.md).
;
;	Follows Digital Research's skeletal CBIOS.ASM (cpm2-plm.zip, in
;	cpm/CBIOS.ASM for reference) and the CP/M 2.2 Alteration Guide:
;	17 jump vectors at FA00h in the order BOOT, WBOOT, CONST, CONIN,
;	CONOUT, LIST, PUNCH, READER, HOME, SELDSK, SETTRK, SETSEC,
;	SETDMA, READ, WRITE, LISTST, SECTRAN. The 64K addresses come
;	from CBIOS.ASM with msize equ 64: bias = (64-20)*1024, CCP at
;	3400h+bias = E400h, BDOS at ccp+806h (entry EC06h, base EC00h),
;	BIOS at ccp+1600h = FA00h (GOAL.md "Facts about the target").
;
;	The 8" IBM 3740 tables are the standard ones from CBIOS.ASM /
;	DISKDEF.LIB: 26 sectors per track, block shift 3 / mask 7,
;	disk size 242+1 blocks, 64 directory entries, directory
;	reservation 192, check size 16, directory offset 2 tracks.
;
;	Boot and warm boot load the system from the disk the CBIOS.ASM
;	skeleton way (warm boot reads nsects = 44 sectors — the CCP and
;	BDOS slots, logical sector 1 up on track 0 then track 1, into
;	E400h; the BIOS stays in memory across a warm boot). Console and
;	disk calls talk to the emulator through I/O ports (the pc* equates
;	at the top; M4 fills the port code in).
;
msize	equ	64	;cp/m memory size in kilobytes (64K system)
bias	equ	(msize-20)*1024	;address offset from 3400h
ccp	equ	3400h+bias	;base of ccp = E400h
bdos	equ	ccp+806h	;entry to bdos = EC06h (base EC00h)
bios	equ	ccp+1600h	;base of bios = FA00h
cdisk	equ	0004h	;current disk number 0=A,...
iobyte	equ	0003h	;i/o byte
;
;	the emulator's I/O ports (ARCHITECTURE.md "Interfaces"): console
;	and disk talk to the host through these; the disk position (drive,
;	track, sector) is latched by the emulator from the OUTs below and
;	the sector transfer runs over pdat/psta after pcmd
pcout	equ	01h	;OUT console character (A)
pcin	equ	02h	;IN  console character (A)
pcst	equ	03h	;IN  console status (0ffh ready, 0 none)
pdrv	equ	04h	;OUT selected drive number (A)
ptrk	equ	05h	;OUT track number (A)
psec	equ	06h	;OUT sector number, 1-based (A)
pcmd	equ	07h	;OUT disk command (0=read, 1=write)
pdat	equ	08h	;OUT/IN disk data byte (A)
psta	equ	09h	;IN  disk status (0=ok)
;
;
	org	0FA00h	;origin of this program (= ccp+1600h)
nsects	equ	(bios-ccp)/128	;warm start sector count = 44
;
;	jump vectors for individual subroutines
	jmp	boot		;cold start
wboote:	jmp	wboot		;warm start
	jmp	const		;console status
	jmp	conin		;console character in
	jmp	conout		;console character out
	jmp	list		;list character out
	jmp	punch		;punch character out
	jmp	reader		;reader character out
	jmp	home		;move head to home position
	jmp	seldsk		;select disk
	jmp	settrk		;set track number
	jmp	setsec		;set sector number
	jmp	setdma		;set dma address
	jmp	read		;read disk
	jmp	write		;write disk
	jmp	listst		;return list status
	jmp	sectran		;sector translate
;
;	fixed data tables: disk parameter headers, drives 0-3
;	(tran, cdrmax / curtrk, currec / dirbuf, dpb / chk, alloc)
dpbase:	dw	trans,0000h
	dw	0000h,0000h
	dw	dirbf,dpblk
	dw	chk00,all00
	dw	trans,0000h
	dw	0000h,0000h
	dw	dirbf,dpblk
	dw	chk01,all01
	dw	trans,0000h
	dw	0000h,0000h
	dw	dirbf,dpblk
	dw	chk02,all02
	dw	trans,0000h
	dw	0000h,0000h
	dw	dirbf,dpblk
	dw	chk03,all03
;
;	sector translate (skew) table — the 8" table from GOAL.md
trans:	db	1,7,13,19	;sectors 1,2,3,4
	db	25,5,11,17	;sectors 5,6,7,8
	db	23,3,9,15	;sectors 9,10,11,12
	db	21,2,8,14	;sectors 13,14,15,16
	db	20,26,6,12	;sectors 17,18,19,20
	db	18,24,4,10	;sectors 21,22,23,24
	db	16,22		;sectors 25,26
;
;	disk parameter block — the 15-byte layout OS3BDOS.ASM reads
;	(sectpt, blkshf, blkmsk, extmsk, maxall, dirmax, dirblk,
;	chksiz, offset); the 8" values from CBIOS.ASM / DISKDEF.LIB
dpblk:	dw	26		;sectors per track
	db	3		;block shift factor
	db	7		;block mask
	db	0		;extent mask
	dw	242		;disk size-1
	dw	63		;directory max (64 entries)
	dw	192		;directory reservation bits
	dw	16		;check size
	dw	2		;offset tracks at beginning
;
;	cold start: clear the i/o byte and the current disk (A), go to cp/m
boot:	xra	a
	sta	iobyte
	sta	cdisk
	jmp	gocpm
;
;	warm start: reload the system (nsects sectors into E400h — the
;	CP/M and BDOS slots; the BIOS itself stays in memory, exactly as
;	CBIOS.ASM's wboot assumes), then gocpm. The sectors are named by
;	LOGICAL number (the image stores the system skewed like all data,
;	mkdisk): track 0 logical 1..25 — logical 0 is the cold-start IPL
;	area — then track 1 logical 0.., each translated through the skew
;	table before setsec
wboot:	lxi	sp,80h		;stack below the buffer
	mvi	c,0		;select disk 0
	call	seldsk
	call	home		;go to track 00
	mvi	b,nsects	;b counts the sectors to load
	mvi	c,0		;c has the current track number
	mvi	d,1		;d has the next LOGICAL sector to read
	lxi	h,ccp		;base of cp/m (initial load point)
load1:	push	b		;save sector count, current track
	push	d		;save next sector to read
	push	h		;save dma address
	mov	a,d		;translate: physical = trans[logical]
	mov	e,a
	mvi	d,0
	lxi	h,trans
	dad	d
	mov	c,m		;setsec takes the sector in c
	call	setsec		;set sector address from register c
	pop	b		;recall dma address to b,c
	push	b		;replace on stack for later recall
	call	setdma		;set dma address from b,c
	call	read		;drive 0, track, sector, dma
	cpi	00h		;any errors?
	jnz	wboot		;retry the entire boot on error
	pop	h		;recall dma address
	lxi	d,128		;dma=dma+128
	dad	d
	pop	d		;recall sector address
	pop	b		;recall count and track
	dcr	b
	jz	gocpm		;all loaded: go to cp/m
	inr	d		;logical=26? then change tracks
	mov	a,d
	cpi	26
	jc	load1
	mvi	d,0		;first logical sector of the next track
	inr	c		;track=track+1
	push	b
	push	d
	push	h
	call	settrk		;track address set from register c
	pop	h
	pop	d
	pop	b
	jmp	load1		;for another sector
;
;	set page zero (jmp wboot at 0, jmp bdos at 5), dma 80h,
;	interrupts on, current disk to the ccp, enter the ccp
gocpm:	mvi	a,0c3h		;c3 is a jmp instruction
	sta	0
	lxi	h,wboote
	shld	1
	sta	5
	lxi	h,bdos
	shld	6
	lxi	b,80h		;default dma address is 80h
	call	setdma
	ei
	lda	cdisk		;get current disk number
	mov	c,a		;send to the ccp
	jmp	ccp		;go to cp/m for further processing
;
;	the i/o handlers — the emulator's ports (the equates above; the
;	port map is ARCHITECTURE.md's only cross-module surface here)
const:	in	pcst		;0ffh if a character is ready
	ret
conin:	in	pcin		;console character in (0ffh = open bus,
	ret			;nothing buffered — BDOS readn0/conech
			;treat it as console-idle, not a character)
conout:	mov	a,c		;get to accumulator
	out	pcout		;console character out
	ret
list:	mov	a,c		;list output: dropped (GOAL non-goal)
	ret
listst:	xra	a		;0 = always ready
	ret
punch:	mov	a,c		;punch output: dropped (GOAL non-goal)
	ret
reader:	mvi	a,1ah		;end of file (GOAL non-goal)
	ani	7fh
	ret
home:	xra	a		;track 0
	out	ptrk		;latch the head at track 0 — the emulator has no
			;real head, so a warm boot after other disk activity
			;must re-latch it (wboot reads from track 0 up)
	ret
seldsk:	lxi	h,dpbase	;drive 0's DPH (the default)
	mov	a,c		;drive number to the emulator
	out	pdrv
	cpi	2
	jc	sdl01
	cpi	3
	jc	sdl2
	lxi	h,dpbase+30h	;drive 3
	ret
sdl2:	lxi	h,dpbase+20h	;drive 2
	ret
sdl01:	mov	a,c
	ret	z		;drive 0: HL is already dpbase
	lxi	h,dpbase+10h	;drive 1
	ret
settrk:	mov	a,c		;track number to the emulator
	out	ptrk
	ret
setsec:	mov	a,c		;sector number to the emulator
	out	psec
	ret
setdma:	mov	h,b		;dma address from b,c
	mov	l,c
	shld	dmav
	ret
read:	mvi	a,0		;read command
	out	pcmd
	lhld	dmav
	mvi	b,80h
rd1:	in	pdat		;next byte of the sector
	mov	m,a
	inx	h
	dcr	b
	jnz	rd1
	in	psta		;0 = ok
	ret
write:	mvi	a,1		;write command
	out	pcmd
	lhld	dmav
	mvi	b,80h
wr1:	mov	a,m
	out	pdat
	inx	h
	dcr	b
	jnz	wr1
	in	psta		;0 = ok
	ret
sectran:	xchg		;HL=.trans (the DPH's table, DE)
	dad	b		;HL=.trans(sector), BC the 0-based sector
	mov	l,m		;L = trans(sector)
	mvi	h,0		;HL= trans(sector)
	ret		;with the physical sector (1-based) in HL
;
;	work areas above the code: directory buffer, checksum vectors
;	and allocation vectors (RAM; BDOS fills them at disk reset)
dirbf:	ds	128		;directory buffer (one record)
dmav:	ds	2		;the dma address setdma last received
;	the check vectors are chksiz (16) bytes each — one checksum per
;	directory record (CBIOS.ASM reserves ds 16): initialize's read$dir
;	tails into `checksum` with C=true and stores .check(drec) for every
;	record, so a 4-byte vector would spill into the allocation vector
chk00:	ds	16		;checksum vector, drive 0
all00:	ds	31		;allocation vector, drive 0
chk01:	ds	16
all01:	ds	31
chk02:	ds	16
all02:	ds	31
chk03:	ds	16
all03:	ds	31
	end