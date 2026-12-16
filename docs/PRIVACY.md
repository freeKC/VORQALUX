# VORQALUX privacy policy

Android application VORQALUX (package `com.vorqalux.app`). Last updated: 2026-12-13.
French version: [PRIVACY.fr.md](PRIVACY.fr.md).

VORQALUX is an open source research prototype (Apache 2.0 license) that transfers a file from a
screen to a camera, by light. This policy describes what the Android application does with your
data. In short: it collects nothing, sends nothing over a network and shares nothing.

## No data collected, transmitted or shared

- The application has no network access: it does not request the `INTERNET` permission, nor any
  other network permission. Its only permission is `CAMERA`.
- It contains no advertising, no account, no in-app purchase, no analytics and no crash reporting
  service.
- No personal data is collected by the developer or shared with anyone.
- Application data is excluded from Android cloud backup and from device-to-device transfer.

The optical transfer itself happens only when you start it: the file you choose to send is shown
on your screen, for the camera of a device you point it at. Nothing is sent back to the sending
device.

## Camera

The camera is used only to read the optical signal shown by another screen (Receive, and the
reception screens of the expert tools). Camera images are processed in memory and are not saved.

Exception: the expert tools (About, then Expert tools, then the full receiver settings) include a
diagnostic option, "Enregistrer des images caméra", which is off by default. If you turn it on
yourself, some camera images (brightness plane only) are saved in the application's private
storage. The application never transmits them; you can delete them from the same screen.

## Files

- **Files you send** are picked with the system file picker or shared from another application.
  A working copy is kept in the application's private storage for the transfer; it is replaced at
  the next transfer, and copies left behind are removed when Send is opened again after six hours.
- **Files you receive** are first kept in the application's private storage (so an interrupted
  reception can resume), then copied with "Enregistrer" to the location you choose in the system
  dialog, where you find them with your other files.

## Settings and technical logs

The application keeps on the phone, in its private storage: its settings (including whether you
accepted the flashing screen warning), and technical logs of transfers and receptions (states,
counters, timings, and phone measurements such as temperature, battery and memory). It also
writes technical messages to the Android system log. None of this leaves the phone through the
application. From the expert tools you may export some of these logs yourself, to a location you
choose.

Everything stored by the application is removed when you clear its data or uninstall it.

## Contact

Questions and reports: through the issues of the public repository,
https://github.com/freeKC/VORQALUX/issues.

## Changes

Any change to this policy is published in this file, with a new date.
