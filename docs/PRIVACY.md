# VORQALUX privacy policy

VORQALUX applications for Android (package `com.vorqalux.app`) and for iPhone (identifier
`com.vorqalux.app`), from version 0.3.2 on. Publisher: APROGSYS, https://www.aprogsys.com. Last
updated: 2026-12-24.
French version: [PRIVACY.fr.md](PRIVACY.fr.md).

VORQALUX is an open source application (Apache 2.0 license) that transfers a file from a screen
to a camera, by light. This policy describes what the Android and iPhone applications do with
your data. In short: they collect nothing, send nothing over a network and share nothing.

## No data collected, transmitted or shared

- On Android, the application has no network access: it does not request the `INTERNET`
  permission, nor any other network permission. Its only permission is `CAMERA`.
- On iPhone, the application's code contains no network access, and the only permission it asks
  for is the camera. Its privacy manifest (`PrivacyInfo.xcprivacy`) declares no data collected,
  no tracking and no domain contacted. It also lists the four categories of system interfaces for
  which Apple asks a reason, and why they are used: file dates (the application's own files and
  the file you choose to send), time since startup (pacing of the sending), free space (checked
  before accepting a file) and the application's settings.
- The applications contain no advertising, no account, no in-app purchase, no analytics and no
  crash reporting service.
- No personal data is collected by the developer or shared with anyone.
- On Android, application data is excluded from Android cloud backup and from device-to-device
  transfer. On iPhone, the working data of receptions is excluded from iCloud backup; received
  files, kept in the application's folder shown in the Files app, follow your iPhone's backup
  settings.

The optical transfer itself happens only when you start it: the file you choose to send is shown
on your screen, for the camera of a device you point it at. Nothing is sent back to the sending
device.

## Camera

The camera is used only to read the optical signal shown by another screen (Receive, and the
reception screens of the expert tools). Camera images are processed in memory and are not saved.

On iPhone, the back camera is used only by the Receive screen; its images are processed in memory
and are never saved. The iPhone application has no expert tools and no option to save images.

Exception, on Android: the expert tools (About, then Expert tools, then the full receiver settings) include a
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
  offers "Open with" (in French, "Ouvrir avec"): the file is opened with the application you choose, only when
  you ask for it.
- On Android 8 and 9, you choose the location with "Save" (in French, "Enregistrer"), in the system dialog;
  once the copy is checked, the private copy is deleted.
- If saving to Downloads fails (for example, not enough space), the file stays in the
  application's private storage, and "Save" lets you save it to the location you choose.
- An interrupted reception stays in the application's private storage, so that it can resume.
- In the expert tools, a received file stays in the application's private storage; "Enregistrer"
  copies it to the location you choose.

On iPhone:

- **Files you send** are picked with the system document picker, which makes a copy in the
  application's temporary folder. This copy is deleted when you finish or choose another file;
  the system may also empty this temporary folder by itself.
- **Files you receive**: nothing of the announced file is written before you answer "Receive". A
  file that is received and verified (its SHA-256 matches the one announced) is copied to the
  application's folder shown in the Files app ("On My iPhone", folder "VORQALUX"); this copy is
  read back and checked. The end screen offers "Open with": the system share sheet, only when
  you ask for it; adding directly to Photos is not offered there.
- The working copy of a received file, kept in the application's private storage, is deleted
  when you leave the Receive screen, whether saving to Files succeeded or not (or the next time
  Receive is opened, if the application was stopped in between).
- An interrupted reception stays in the application's private storage, not visible in the Files
  app, so that it can resume when the same file is shown again.

## Received texts and links

When a file that is received and verified is a short text or a single web address, the end screen
shows it as such, with its own buttons instead of "Open with" (Android since version 0.3.4, iPhone
from version 0.3.3). It is recognised on the phone, without network access. Nothing is copied, shared
or opened unless you tap a button:

- **"Copy" and "Copy the address"** put the text or the address on the phone's clipboard. Other
  applications can then read it, under the rules of the system; depending on your settings, the
  system may also share it with your other devices.
- **"Share"** hands the text to the application you choose.
- **"Open the link"** hands the address to the browser, or to the application associated with the
  site. That application, not VORQALUX, then connects to the site.

The file itself is kept as described above.

## Settings and technical logs

On Android, the application keeps on the phone, in its private storage: its settings (including whether you
accepted the flashing screen warning), and technical logs of transfers and receptions (states,
counters, timings, and phone measurements such as temperature, battery and memory). It also
writes technical messages to the Android system log. None of this leaves the phone through the
application. From the expert tools you may export some of these logs yourself, to a location you
choose.

On iPhone, the application keeps only two settings: whether you accepted the flashing screen
warning, and the list of receptions whose working copy is still to be deleted. It writes no
technical log to its files.

On Android, everything the application stores in its private storage is removed when you clear
its data or uninstall it. Files saved to Downloads or to the location you chose remain yours: they
are not removed with the application. On iPhone, deleting the application removes everything it
keeps, including the received files in the "VORQALUX" folder of the Files app: copy elsewhere the
ones you want to keep.

## Contact

Questions and reports: APROGSYS, helpdesk@aprogsys.com, or through the issues of the public
code repository, https://github.com/freeKC/VORQALUX/issues.

## Changes

Any change to this policy is published in this file, with a new date.
