"""Calculs de l'étude RX_DESKTOP_webcam_etude.md (lot ETU-2, 2026-12-07).

Étiquette : CALCUL. Aucune mesure : toutes les entrées sont des constantes écrites ci-dessous,
avec leur origine. Rejouer : python -I -B -X utf8 calculs.py > calculs_sortie.txt
(sous Windows, la redirection écrit des fins de ligne CRLF ; le fichier committé est en LF).
"""

MIO = 1_048_576
GIO = 1_073_741_824

# Mode visé pour la webcam (arbitrage § 1 et § 7 : webcam USB 720p ; cadence nominale 30 i/s).
W, H, FPS = 1280, 720, 30


def debit(nom, octets_par_image):
    o_s = octets_par_image * FPS
    print(
        f"{nom:<22} {octets_par_image:>9} o/image  {o_s:>10} o/s  {o_s / MIO:7.2f} Mio/s  "
        f"{o_s * 8 / 1e6:6.1f} Mbit/s  10 s {o_s * 10 / MIO:7.1f} Mio  "
        f"45 min {o_s * 2700 / GIO:7.2f} Gio  1 h {o_s * 3600 / GIO:7.2f} Gio"
    )
    return o_s


print("1. Débits bruts à 1280 x 720 et 30 i/s (format non compressé ; MJPEG : taille inconnue)")
yuy2 = debit("YUY2 (4:2:2, 2 o/px)", W * H * 2)
nv12 = debit("NV12 (4:2:0, 1,5 o/px)", W * H * 3 // 2)
luma = debit("luminance seule (Y8)", W * H)

print()
print("2. Bande isochrone USB 2.0 grande vitesse, un point d'accès à haute bande passante")
print("   (3 transactions de 1 024 octets par microtrame de 125 us : valeur NON VÉRIFIÉE dans la")
print("   spécification, lue dans un extrait de recherche ; voir notes_sources_externes.md)")
usb = 3 * 1024 * 8000
print(f"   {usb} o/s = {usb / MIO:.2f} Mio/s = {usb * 8 / 1e6:.1f} Mbit/s")
print(f"   YUY2 720p30 / borne USB 2.0 = {yuy2 / usb:.2f}")
print(f"   cadence YUY2 720p maximale sous cette borne = {usb / (W * H * 2):.2f} i/s")
print(f"   NV12 720p30 / borne USB 2.0 = {nv12 / usb:.2f}")
print("   Transfert en masse (bulk) USB 2.0 grande vitesse, maximum théorique : 13 paquets de")
print("   512 octets par microtrame (valeur NON VÉRIFIÉE dans la spécification, extraits de")
print("   recherche ; voir notes_sources_externes.md E14 et E19)")
bulk = 13 * 512 * 8000
print(f"   {bulk} o/s = {bulk / MIO:.2f} Mio/s = {bulk * 8 / 1e6:.1f} Mbit/s")
print(f"   YUY2 720p30 / borne bulk = {yuy2 / bulk:.2f} ; NV12 720p30 / borne bulk = {nv12 / bulk:.2f}")
print(f"   cadence YUY2 720p maximale sous la borne bulk = {bulk / (W * H * 2):.2f} i/s")

print()
print("3. Échelle d'une webcam 720p cadrée sur tout l'écran EU-REF (3200 x 2000, 16:10)")
s_h = 0.95 * 720 / 2000
s_w = 0.95 * 1280 / 3200
print(f"   hauteur limitante : s = 0,95 x 720 / 2000 = {s_h:.3f} ; largeur : {s_w:.3f}")
print("   cellule FF1-H (px écran) -> px capteur, et période d'un motif alterné (2 cellules)")
for nom, s in (("webcam 720p, s = 0,342", s_h), ("E4 du registre de G, s = 0,317", 0.317),
               ("E5 et E5', s = 0,158", 0.158)):
    cells = ", ".join(
        f"{c} px -> {c * s:.2f} px (période {2 * c * s:.2f} px, {'sous' if 2 * c * s < 2 else 'au-dessus de'} 2 px)"
        for c in (2, 4, 8)
    )
    print(f"   {nom:<32} {cells}")
print("   cellule de bandeau FF1 (M = 20 px écran) -> "
      f"{20 * s_h:.2f} px capteur à s = 0,342")
print(f"   cellules de 8 px vues à s = 0,342 par bloc JPEG de 8 x 8 px : {8 / (8 * s_h):.2f} par côté")

print()
print("4. P0 sur EU-REF : canevas 416 x 224 sous-cellules, facteur entier ScreenLayout::fit")
k = min(3200 // 416, 2000 // 224)
print(f"   facteur = min(3200 // 416, 2000 // 224) = {k} px écran par sous-cellule")
print(f"   sous-cellule vue à s = 0,342 : {k * s_h:.2f} px ; macro-cellule (2 x 2) : {2 * k * s_h:.2f} px")

print()
print("5. Cadence : programme G-C, tenue 6 à 120 Hz")
etats = 120 / 6
print(f"   états/s = {etats:.0f} ; durée d'un état = {1000 / etats:.1f} ms")
for f in (30, 25, 20, 15):
    print(f"   capture à {f} i/s : {f / etats:.2f} image par état ; période {1000 / f:.1f} ms ;"
          f" part minimale d'états jamais capturés {max(0.0, 1 - f / etats):.0%}")

print()
print("6. Pose réglable par IAMCameraControl / KSPROPERTY_CAMERACONTROL_EXPOSURE (log2 secondes)")
for n in range(-9, -3):
    print(f"   valeur {n:>3} -> {1000 * 2.0 ** n:7.3f} ms")
print("   (la pose de 8 ms des réglages FF1 du téléphone n'a pas d'équivalent exact dans cette"
      " échelle ; la commande étendue KSPROPERTY_CAMERACONTROL_EXTENDED_EXPOSUREMODE, si le pilote"
      " l'expose, est d'une autre forme)")

print()
print("7. Ordres de grandeur de durée pour le fichier de 4 Mio de l'expérience (4 096 Kio)")
print("   à partir de NET D5 en SIMULATION (FF1_A5_types_meles.md, G-C, flou 0) : ce ne sont")
print("   pas des débits de fichier ; ordre de grandeur seulement")
for nom, d in (("c8:0 seul, 11,3 Kio/s", 11.3), ("c4:3 et c8:0, 105,5 Kio/s", 105.5),
               ("quatre types, 759,4 Kio/s", 759.4)):
    print(f"   {nom:<28} -> {4096 / d:8.1f} s")
print(f"   rapport 759,4 / 105,5 = {759.4 / 105.5:.1f} ; 759,4 / 11,3 = {759.4 / 11.3:.1f}")

print()
print("8. Copies en mémoire pour une source YUY2 désentrelacée avant soumission")
print(f"   plan Y extrait : {W * H} o/image, {W * H * FPS / MIO:.2f} Mio/s à {FPS} i/s")
