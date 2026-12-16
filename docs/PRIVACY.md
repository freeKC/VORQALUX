# VORQALUX privacy policy

Android application VORQALUX (package `com.vorqalux.app`), version 0.3.2. Publisher: APROGSYS,
https://www.aprogsys.com. Last updated: 2026-12-16.
French version: [PRIVACY.fr.md](PRIVACY.fr.md).

VORQALUX is an open source application (Apache 2.0 license) that transfers a file from a screen
to a camera, by light. This policy describes what the Android application does with your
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
- **Files you receive**, on Android 10 and later: a file that is received and verified (its
  SHA-256 matches the one announced) is saved automatically to the phone's Downloads folder,
  without any storage permission: the application only adds its own entry there. This copy is
  read back and checked, then the copy kept in the application's private storage is deleted. Like
  any file in Downloads, it is visible to the other applications on the phone. The end screen
  offers "Ouvrir avec" (Open with): the file is opened with the application you choose, only when
  you ask for it.
- On Android 8 and 9, you choose the location with "Enregistrer" (Save), in the system dialog;
  once the copy is checked, the private copy is deleted.
- If saving to Downloads fails (for example, not enough space), the file stays in the
  application's private storage, and "Enregistrer" lets you save it to the location you choose.
- An interrupted reception stays in the application's private storage, so that it can resume.
- In the expert tools, a received file stays in the application's private storage; "Enregistrer"
  copies it to the location you choose.

## Settings and technical logs

The application keeps on the phone, in its private storage: its settings (including whether you
accepted the flashing screen warning), and technical logs of transfers and receptions (states,
counters, timings, and phone measurements such as temperature, battery and memory). It also
writes technical messages to the Android system log. None of this leaves the phone through the
application. From the expert tools you may export some of these logs yourself, to a location you
choose.

Everything the application stores in its private storage is removed when you clear its data or
uninstall it. Files saved to Downloads or to the location you chose remain yours: they are not
removed with the application.

## Contact

Questions and reports: APROGSYS, helpdesk@aprogsys.com, or through the issues of the public
code repository, https://github.com/freeKC/VORQALUX/issues.

## Changes

Any change to this policy is published in this file, with a new date.
