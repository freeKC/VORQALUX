# 6. Sender and receiver capabilities (DN-5, DN-6)

[Contents](README.md) · previous: [5. Optical profile FF1](05-optical-ff1.md) · next: [7. Receiver behaviour](07-receiver.md)

## 6.1 Principles

The capabilities of senders and those of receivers are described separately. Each side knows its own
and adapts alone.

The capabilities of a receiver are never transmitted to a sender, and nothing is negotiated: this
follows from GE-1 and TX-2.

A descriptor is either **measured**, with its method, or **nominal**, as announced by the system.

**CP-1** (S, R): A conformance statement
([Section 11.4](11-conformance.md#114-conformance-statement)) MUST give the descriptors of its role,
and MUST say for each whether it is measured, nominal or unknown.

This requirement bears on the presence of the declaration, which can be checked by reading the
statement. "Unknown" is an acceptable answer. The project has written methods to measure these
descriptors (`research/reports/DESCRIPTEURS_methodes_de_mesure.md`, in French), before any
measurement; the units given below come from them.

## 6.2 Descriptors of a sender

| Descriptor | Definition |
|---|---|
| Available surface | width and height, in pixels, of the area where the sender can draw, after system bars, window frame and reserved areas |
| Definition | physical pixels of the display, and display scale of the system |
| Usable rate | distinct states really presented per second, with the skipped or torn states counted |
| Orientation | portrait or landscape, and whether it can change during the emission |
| Kind of display | fixed screen, phone screen, browser window, projector, screen of unusual dimensions |
| Physical size of the emitting surface | width and height in millimetres |
| Pixel pitch | distance between the centres of two neighbouring physical pixels, in millimetres, in both directions |
| Luminance | luminance of the white and of the black emitted, in candelas per square metre, and brightness setting |
| Optical behaviour | display technology, glossy or matte coating, HDR or SDR mode, automatic brightness, backlight modulation when known |

## 6.3 Descriptors of a receiver

| Descriptor | Definition |
|---|---|
| Nominal resolution | definition and rate requested and obtained; never sufficient alone |
| Effective captured surface | sensor pixels covered by the useful surface of the sender, and scale in sensor pixels per screen pixel |
| Real optical resolution | smallest detail of the screen that is resolved, after optics, focus, demosaicing and image processing |
| Noise | noise of the capture on the emitted levels, in the declared conditions: standard deviation in time of the captured level on a uniform area of the screen, for each emitted level, in codes from 0 to 255 |
| Useful rate | images per second really delivered to the decoder |
| Compression | codec and bit rate when the source is compressed |
| Motion | hand, support or worn; motion blur; rolling shutter |
| Computing capacity | images per second that the whole reception chain can process, divided by the image rate of the capture; no unit |

## 6.4 What this draft requires

ADR 0015 names classes of senders and receivers for a future universal profile, in particular a
minimal sender with an emission surface of 1280 x 720 physical pixels at 60 Hz. The mandatory
classes of receivers are still to be decided after measurements. FF1 defines no minimal class: this
draft requires none. The candidate of [Section 16](16-universal-profile.md) is sized for that minimal
sender.

A frame can be valid and yet unreadable by a given camera. With the default settings of the phone
applications, a camera that resolves only the cells of 6 pixels receives the states of type `c6:0`
and loses the others. It still receives the whole content, more slowly (TX-5). This holds when the
surface is large enough for `c6:0` to have a block. On a smaller one, the sender removes this type
([Annex B.3](annex-b-implementation-notes.md#b3-fitting-the-frame-to-a-surface)), and such a camera
receives nothing.
[Annex B.6](annex-b-implementation-notes.md#b6-default-settings-of-the-released-senders) gives the
frames that result from the default settings on common screens.
