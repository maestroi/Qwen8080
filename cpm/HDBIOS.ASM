;	BIOS for the i8080 CP/M 2.2 emulator's hard disk (M4c) — written for
;	this project (licence: this project's own, see LICENSES.md).
;
;	Same 17 vectors, console and I/O handlers and port protocol as the
;	8" BIOS (cpm/BIOS.ASM), for the 4 MB z80pack-hd image of GOAL.md's
;	facts: 128-byte sectors x 128 per track x 255 tracks, 2K blocks
;	(block shift 4, mask 15, extent mask 0), DSM 2039 / DRM 1023,
;	alloc 0/1 both FFh, check size 0, no skew, no system tracks (track
;	offset 0) — the z80pack-hd diskdef of cpmtools' diskdefs and the
;	z80pack CP/M 2.2 hard-disk DPB it mirrors.
;
;	No system tracks: the EMULATOR loads CP/M itself, cold and warm —
;	the host copies the system (CCP E400h, BDOS EC00h, this BIOS FA00h)
;	into memory at every boot, so wboot only re-enters the CCP.
;
;	The drive geometry comes from the host: seldsk latches the drive
;	(OUT pdrv) and asks it (IN pgeo) — 0 = 8" image, 1 = hard disk,
;	0FFh = no disk there (selectdisk's error). The 8" BIOS never reads
;	pgeo; this BIOS serves A: (always the hard disk) and B: (either
;	kind), so both header tables live here.
;
msize	equ	64	;cp/m memory size in kilobytes (64K system)
bias	equ	(msize-20)*1024	;address offset from 3400h
ccp	equ	3400h+bias	;base of ccp = E400h
bdos	equ	ccp+806h	;entry to bdos = EC06h (base EC00h)
bios	equ	ccp+1600h	;base of bios = FA00h
cdisk	equ	0004h	;current disk number 0=A,...
iobyte	equ	0003h	;i/o byte
;
;	the emulator's I/O ports (ARCHITECTURE.md "Interfaces")
pcout	equ	01h	;OUT console character (A)
pcin	equ	02h	;IN  console character (A)
pcst	equ	03h	;IN  console status (0ffh ready, 0 none)
pdrv	equ	04h	;OUT selected drive number (A)
ptrk	equ	05h	;OUT track number (A)
psec	equ	06h	;OUT sector number, 1-based (A)
pcmd	equ	07h	;OUT disk command (0=read, 1=write)
pdat	equ	08h	;OUT/IN disk data byte (A)
psta	equ	09h	;IN  disk status (0=ok)
pgeo	equ	0Ah	;IN  geometry of the latched drive:
			;	0 = 8" image, 1 = hard disk, 0ffh = none
;
	org	0FA00h	;origin of this program (= ccp+1600h)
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
;	disk parameter headers (16 bytes each, DRI's layout OS3BDOS's
;	selectdisk reads: tran, cdrmax, curtrk, currec, dirbuf, dpb,
;	chk, all) — the hard-disk pair and the 8" pair; seldsk picks.
dphhd:	dw	tranid,0000h
	dw	0000h,0000h
	dw	dirbf,dphd_hd
	dw	chkhd,allhd0
dphhd1:	dw	tranid,0000h
	dw	0000h,0000h
	dw	dirbf,dphd_hd
	dw	chkhd,allhd1
dph8:	dw	trans,0000h
	dw	0000h,0000h
	dw	dirbf,dpblk8
	dw	chk8,all8
dph81:	dw	trans,0000h
	dw	0000h,0000h
	dw	dirbf,dpblk8
	dw	chk8,all8
;
;	sector translate: the hard disk has no skew — sectran computes
;	the identity (physical = logical + 1) and the header points at a
;	dummy byte; the 8" skew table is the real one (IBM 3740).
tranid:	db	0
trans:	db	1,7,13,19	;sectors 1,2,3,4
	db	25,5,11,17	;sectors 5,6,7,8
	db	23,3,9,15	;sectors 9,10,11,12
	db	21,2,8,14	;sectors 13,14,15,16
	db	20,26,6,12	;sectors 17,18,19,20
	db	18,24,4,10	;sectors 21,22,23,24
	db	16,22		;sectors 25,26
;
;	disk parameter blocks — the 15-byte layout OS3BDOS.ASM reads
;	(sectpt, blkshf, blkmsk, extmsk, maxall, dirmax, dirblk,
;	chksiz, offset). The hard disk: GOAL.md's z80pack-hd facts.
dphd_hd:	dw	128		;sectors per track
	db	4		;block shift factor
	db	15		;block mask
	db	0		;extent mask
	dw	2039		;disk size-1 (DSM)
	dw	1023		;directory max (1024 entries)
	db	0FFh		;alloc 0
	db	0FFh		;alloc 1
	dw	0		;check size
	dw	0		;offset tracks (no system tracks)
;
;	the 8" IBM 3740 block (the 8" BIOS's values, for B:)
dpblk8:	dw	26		;sectors per track
	db	3		;block shift factor
	db	7		;block mask
	db	0		;extent mask
	dw	242		;disk size-1
	dw	63		;directory max (64 entries)
	dw	192		;directory reservation
	dw	16		;check size
	dw	2		;offset tracks at beginning
;
;	cold start: clear the i/o byte and the current disk (A), go to cp/m
boot:	xra	a
	sta	iobyte
	sta	cdisk
	jmp	gocpm
;
;	warm start: the host restored the system sectors (the hard disk
;	has no system tracks — GOAL M4c), so only the stack and the CCP
;	entry are left to do.
wboot:	lxi	sp,0080h
	jmp	gocpm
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
;	the i/o handlers — the emulator's ports (the equates above)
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
	out	ptrk		;latch the head at track 0 — the emulator
			;has no real head, so a boot after other disk
			;activity must re-latch it
	ret
;
;	select the drive's parameter header. The host answers the geometry of
;	the latched drive (OUT pdrv above): 1 = hard disk, 0 = 8". Like the
;	8" BIOS (and real CP/M), select never fails on a drive number: a
;	drive with no disk gets a header of some shape and the read that
;	follows fails (Bad Sector) — BDOS's select error would wait for a
;	console character (errflg falls through to conin) and eat the next
;	command's first key. Drives 2/3 have no header of their own.
seldsk:	mov	a,c		;drive number
	out	pdrv		;the host latches it — reads go there
	cpi	2
	jc	sdl01		;drives 0/1: their own geometry
	lxi	h,dphhd
	ret
sdl01:	in	pgeo		;geometry of the latched drive
	cpi	0ffh
	jz	sdlnone	;no disk here
	ani	1
	jz	sdl8		;8" image on this drive
	lxi	h,dphhd
	jmp	sdlpick
sdl8:	lxi	h,dph8
sdlpick:	mov	a,c		;index 0/1: the second header is
	ora	a		;16 bytes further on
	jz	sdlret
	lxi	d,16
	dad	d
sdlret:	ret
sdlnone:	lxi	h,dphhd1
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
sectran:	mov	h,b		;the hard disk has no skew:
	mov	l,c		;physical = logical + 1, the identity
	inx	h
	ret
;
;	work areas above the code: directory buffer, checksum vectors
;	and allocation vectors (RAM; BDOS fills them at disk reset —
;	fn 13 zeroes maxall/8+1 = 255 bytes per hard-disk vector).
dirbf:	ds	128		;directory buffer (one record)
dmav:	ds	2		;the dma address setdma last received
chkhd:	ds	1		;hard disk: chksiz 0, never used
allhd0:	ds	255		;allocation vector, hard disk A:
allhd1:	ds	255		;allocation vector, hard disk B:
chk8:	ds	16		;checksum vector, 8" drive (chksiz 16)
all8:	ds	31		;allocation vector, 8" drive (DSM 242)
	end