VORQALUX C interface @VERSION@ (@PLATFORM@)

VORQALUX transfers a file by light: a screen shows it, a camera reads it. This archive holds the
two C libraries of the project and their header, to build a C program without the repository.

EXPERIMENTAL. This is ABI @ABI@ (VQ_ABI_MAJOR, VQ_ABI_MINOR), and the header says
VQ_ABI_EXPERIMENTAL 1: until that becomes 0, a minor version may still change a signature. Start
with vqrx_check_abi or vqtx_check_abi, as the examples do.

CONTENTS

  include/vorqalux.h                     the header, for both libraries
[windows]   bin/vorqalux_rx.dll                    receiving library (functions vqrx_*)
[windows]   bin/vorqalux_tx.dll                    sending library (functions vqtx_*)
[windows]   lib/vorqalux_rx.dll.lib                import library of vorqalux_rx.dll
[windows]   lib/vorqalux_tx.dll.lib                import library of vorqalux_tx.dll
[linux]   lib/libvorqalux_rx.so                  receiving library (functions vqrx_*)
[linux]   lib/libvorqalux_tx.so                  sending library (functions vqtx_*)
[macos]   lib/libvorqalux_rx.dylib               receiving library (functions vqrx_*)
[macos]   lib/libvorqalux_tx.dylib               sending library (functions vqtx_*)
  examples/vqtx_emettre.c                sends a file as images (comments in French)
  examples/vqrx_recevoir.c               rebuilds the file from those images (same)
  LICENSE.txt, NOTICE.txt                license of VORQALUX (Apache 2.0)
  THIRD_PARTY_NOTICES_*.txt              third-party components of each library (texts in French,
                                         licenses in their own language)
  COPYRIGHT-library.html                 notices of the Rust standard library, part of both
  SHA256SUMS                             SHA-256 of every other file, to check their integrity

The two libraries are independent: a program can use only one.

REQUIREMENTS

[windows]   Windows, x64, and the Microsoft Visual C++ runtime (VCRUNTIME140.dll, from the "Visual C++
[windows-unsigned]   Redistributable"), which is not in this archive. The DLLs are not signed.
[windows-signed]   Redistributable"), which is not in this archive. The DLLs are signed (Authenticode).
[linux]   Linux, x86_64, with the system C library (glibc) @MINIMUM@ or later, and libgcc_s.
[macos-unsigned]   macOS @MINIMUM@ or later, on the processor named in the title. The libraries have no Developer ID
[macos-unsigned]   signature.
[macos-signed]   macOS @MINIMUM@ or later, on the processor named in the title. The libraries are signed
[macos-signed]   (Developer ID).

BUILD THE EXAMPLES

[windows] From this folder, in an "x64 Native Tools Command Prompt for VS" (MSVC):
[windows]
[windows]   cl /W4 /utf-8 /D_CRT_SECURE_NO_WARNINGS /Iinclude examples\vqtx_emettre.c /link lib\vorqalux_tx.dll.lib
[windows]   cl /W4 /utf-8 /D_CRT_SECURE_NO_WARNINGS /Iinclude examples\vqrx_recevoir.c /link lib\vorqalux_rx.dll.lib
[windows]   copy bin\*.dll .
[windows]
[windows] Windows looks for the DLLs next to the program, then in PATH.
[windows]
[windows] With clang, in the same prompt (it uses the headers and the linker of MSVC):
[windows]
[windows]   clang --target=x86_64-pc-windows-msvc -fuse-ld=link -std=c11 -D_CRT_SECURE_NO_WARNINGS -Iinclude examples/vqtx_emettre.c lib/vorqalux_tx.dll.lib -o vqtx_emettre.exe
[windows]   clang --target=x86_64-pc-windows-msvc -fuse-ld=link -std=c11 -D_CRT_SECURE_NO_WARNINGS -Iinclude examples/vqrx_recevoir.c lib/vorqalux_rx.dll.lib -o vqrx_recevoir.exe
[windows]
[windows] gcc for Windows (MinGW) has not been tried.
[linux] From this folder, with gcc (replace gcc with clang to use clang):
[linux]
[linux]   gcc -std=c11 -Iinclude examples/vqtx_emettre.c -Llib -lvorqalux_tx -Wl,-rpath,"$PWD/lib" -o vqtx_emettre
[linux]   gcc -std=c11 -Iinclude examples/vqrx_recevoir.c -Llib -lvorqalux_rx -Wl,-rpath,"$PWD/lib" -o vqrx_recevoir
[macos] From this folder, with clang (on macOS, gcc is usually another name of clang):
[macos]
[macos]   clang -std=c11 -Iinclude examples/vqtx_emettre.c -Llib -lvorqalux_tx -Wl,-rpath,"$PWD/lib" -o vqtx_emettre
[macos]   clang -std=c11 -Iinclude examples/vqrx_recevoir.c -Llib -lvorqalux_rx -Wl,-rpath,"$PWD/lib" -o vqrx_recevoir

TRY THEM

No camera and no screen: the first program writes the images it would show (1 MB each), the second
reads them, asks nothing (--oui means "yes, accept the file") and writes the file under "store".

[windows]   .\vqtx_emettre README.txt images.vqframes --etats 40
[windows]   .\vqrx_recevoir images.vqframes store --oui
[linux]   ./vqtx_emettre README.txt images.vqframes --etats 40
[linux]   ./vqrx_recevoir images.vqframes store --oui
[macos]   ./vqtx_emettre README.txt images.vqframes --etats 40
[macos]   ./vqrx_recevoir images.vqframes store --oui

DOCUMENTATION

  https://github.com/freeKC/VORQALUX/blob/main/docs/sdk/en/c-cpp.md
  https://vorqalux.com

The libraries draw nothing: a program that shows the images on a real screen must warn about
flicker and offer a way to stop at once.
