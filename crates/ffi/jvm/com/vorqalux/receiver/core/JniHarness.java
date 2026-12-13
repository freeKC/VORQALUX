package com.vorqalux.receiver.core;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.zip.Inflater;

/**
 * Banc JNI réel : charge libvq_ffi (DLL Windows sur PC, .so arm64 sous ART sur le téléphone)
 * et pilote TOUTES les méthodes natives à travers JNI avec des images PNG exportées par
 * {@code vorqalux-lab export-frames} (rejeu de fichiers : cadence déclarée, pas une capture).
 *
 * Usage : {@code JniHarness <dossier_png> <magasin> [demod_threads] [pad_octets] [max_images]}.
 * Sortie : lignes {@code CHECK ok|FAIL …}, mesures {@code MEASURE …}, puis
 * {@code RESULT PASS|FAIL}. Code de sortie 0 seulement si tout passe.
 */
public final class JniHarness {
    private static int failures = 0;

    private static void check(boolean ok, String what) {
        System.out.println((ok ? "CHECK ok   " : "CHECK FAIL ") + what);
        if (!ok) failures++;
    }

    private interface Body { void run() throws Exception; }

    private static void expectThrows(Class<? extends Throwable> type, String code, Body body) {
        try {
            body.run();
            check(false, type.getSimpleName() + " " + code + " attendue, aucune levée");
        } catch (Throwable t) {
            boolean ok = type.isInstance(t) && String.valueOf(t.getMessage()).startsWith(code);
            check(ok, type.getSimpleName() + " " + code + " : " + t.getClass().getName() + " « " + t.getMessage() + " »");
        }
    }

    private static String find(String json, String regex) {
        Matcher m = Pattern.compile(regex).matcher(json);
        return m.find() ? m.group(1) : null;
    }

    // ------------------------------------------------------------------ PNG gris 8 bits

    static final class Gray {
        final int width, height;
        final byte[] data;
        Gray(int w, int h, byte[] d) { width = w; height = h; data = d; }
    }

    private static int be32(byte[] b, int o) {
        return ((b[o] & 0xff) << 24) | ((b[o + 1] & 0xff) << 16) | ((b[o + 2] & 0xff) << 8) | (b[o + 3] & 0xff);
    }

    /** Décodeur PNG minimal : niveaux de gris 8 bits, non entrelacé (format de export-frames). */
    static Gray readPng(File f) throws Exception {
        byte[] b = Files.readAllBytes(f.toPath());
        if (b.length < 8 || (b[1] != 'P' || b[2] != 'N' || b[3] != 'G')) throw new IOException("pas un PNG : " + f);
        int pos = 8, w = 0, h = 0;
        ByteArrayOutputStream idat = new ByteArrayOutputStream();
        while (pos + 8 <= b.length) {
            int len = be32(b, pos);
            String type = new String(b, pos + 4, 4, "US-ASCII");
            int data = pos + 8;
            if (type.equals("IHDR")) {
                w = be32(b, data);
                h = be32(b, data + 4);
                if (b[data + 8] != 8 || b[data + 9] != 0 || b[data + 12] != 0)
                    throw new IOException("PNG non pris en charge (gris 8 bits non entrelacé attendu)");
            } else if (type.equals("IDAT")) {
                idat.write(b, data, len);
            } else if (type.equals("IEND")) {
                break;
            }
            pos = data + len + 4;
        }
        Inflater inf = new Inflater();
        inf.setInput(idat.toByteArray());
        byte[] raw = new byte[(w + 1) * h];
        int n = 0;
        while (n < raw.length && !inf.finished()) {
            int k = inf.inflate(raw, n, raw.length - n);
            if (k == 0 && (inf.needsInput() || inf.needsDictionary())) break;
            n += k;
        }
        inf.end();
        if (n != raw.length) throw new IOException("IDAT tronqué");
        byte[] out = new byte[w * h];
        for (int y = 0; y < h; y++) {
            int filter = raw[y * (w + 1)] & 0xff;
            int src = y * (w + 1) + 1, dst = y * w, up = dst - w;
            for (int x = 0; x < w; x++) {
                int v = raw[src + x] & 0xff;
                int a = x > 0 ? out[dst + x - 1] & 0xff : 0;
                int c = (y > 0 && x > 0) ? out[up + x - 1] & 0xff : 0;
                int bb = y > 0 ? out[up + x] & 0xff : 0;
                int pred;
                switch (filter) {
                    case 0: pred = 0; break;
                    case 1: pred = a; break;
                    case 2: pred = bb; break;
                    case 3: pred = (a + bb) >> 1; break;
                    case 4: {
                        int p = a + bb - c, pa = Math.abs(p - a), pb = Math.abs(p - bb), pc = Math.abs(p - c);
                        pred = (pa <= pb && pa <= pc) ? a : (pb <= pc ? bb : c);
                        break;
                    }
                    default: throw new IOException("filtre PNG " + filter);
                }
                out[dst + x] = (byte) (v + pred);
            }
        }
        return new Gray(w, h, out);
    }

    private static String sha256(File f) throws Exception {
        MessageDigest md = MessageDigest.getInstance("SHA-256");
        try (InputStream in = new FileInputStream(f)) {
            byte[] buf = new byte[1 << 16];
            int k;
            while ((k = in.read(buf)) > 0) md.update(buf, 0, k);
        }
        StringBuilder sb = new StringBuilder();
        for (byte x : md.digest()) sb.append(String.format("%02x", x & 0xff));
        return sb.toString();
    }

    private static void deleteTree(File f) {
        File[] kids = f.listFiles();
        if (kids != null) for (File k : kids) deleteTree(k);
        f.delete();
    }

    // ------------------------------------------------------------------ banc

    public static void main(String[] args) throws Exception {
        if (args.length < 2) {
            System.out.println("usage : JniHarness <dossier_png> <magasin> [demod_threads] [pad] [max_images]");
            System.exit(2);
        }
        File frames = new File(args[0]);
        File store = new File(args[1]);
        int demodThreads = args.length > 2 ? Integer.parseInt(args[2]) : 0;
        int pad = args.length > 3 ? Integer.parseInt(args[3]) : 64;
        int maxFrames = args.length > 4 ? Integer.parseInt(args[4]) : Integer.MAX_VALUE;
        deleteTree(store);

        String meta = new String(Files.readAllBytes(new File(frames, "frames.json").toPath()), "UTF-8");
        String expectedSha = find(meta, "\"file_sha256\"\\s*:\\s*\"([0-9a-f]{64})\"");
        String expectedId = find(meta, "\"manifest_id\"\\s*:\\s*\"([0-9a-f]{64})\"");
        File[] pngs = frames.listFiles((d, n) -> n.endsWith(".png"));
        if (pngs == null || pngs.length == 0) throw new IOException("aucun PNG dans " + frames);
        Arrays.sort(pngs);

        String version = NativeCore.nativeVersion();
        System.out.println("VERSION " + version);
        check(version.contains("\"abi\":" + NativeCore.ABI_VERSION), "ABI " + NativeCore.ABI_VERSION);

        // --- erreurs propres à travers JNI ---
        expectThrows(IllegalArgumentException.class, "[INVALID_ARGUMENT]",
                () -> NativeCore.nativeCreate(new File(store, "bad").getPath(), "{\"decode_threads\":9}"));
        expectThrows(IllegalArgumentException.class, "[INVALID_ARGUMENT]",
                () -> NativeCore.nativeCreate(null, ""));
        String config = "{\"decode_threads\":2,\"demod_threads\":" + demodThreads + ",\"backlog_frames\":16}";
        long h = NativeCore.nativeCreate(store.getPath(), config);
        check(h > 0, "handle " + h);
        expectThrows(IllegalStateException.class, "[STORE_IN_USE]",
                () -> NativeCore.nativeCreate(store.getPath(), ""));
        expectThrows(IllegalStateException.class, "[INVALID_HANDLE]",
                () -> NativeCore.nativeSnapshotJson(987654321L));
        expectThrows(IllegalArgumentException.class, "[INVALID_ARGUMENT]",
                () -> NativeCore.nativeConfirm(h, "zz"));
        expectThrows(IllegalArgumentException.class, "[INVALID_ARGUMENT]",
                () -> NativeCore.nativeConfirm(h, null));
        expectThrows(IllegalStateException.class, "[NO_ACTIVE_SESSION]",
                () -> NativeCore.nativeFinalize(h));
        File tracePath = new File(store.getParentFile(), "jni-trace.jsonl");
        NativeCore.nativeStartTrace(h, tracePath.getPath());
        NativeCore.nativeSetThermalStatus(h, 0);
        File dumpDir = new File(store.getParentFile(), "jni-frames");
        deleteTree(dumpDir);
        long dumpBudget = 1L << 30;
        expectThrows(IllegalArgumentException.class, "[INVALID_ARGUMENT]",
                () -> NativeCore.nativeStartFrameDump(h, dumpDir.getPath(), 0, 4, dumpBudget));
        expectThrows(IllegalArgumentException.class, "[INVALID_ARGUMENT]",
                () -> NativeCore.nativeStartFrameDump(h, null, 10, 4, dumpBudget));
        expectThrows(IllegalArgumentException.class, "[INVALID_ARGUMENT]",
                () -> NativeCore.nativeStartFrameDump(h, dumpDir.getPath(), 25, 4, 0L));
        expectThrows(IllegalArgumentException.class, "[INVALID_ARGUMENT]",
                () -> NativeCore.nativeStartFrameDump(h, dumpDir.getPath(), 25, 4, -1L));
        expectThrows(IllegalStateException.class, "[INVALID_HANDLE]",
                () -> NativeCore.nativeStopFrameDump(987654321L));
        NativeCore.nativeStartFrameDump(h, dumpDir.getPath(), 25, 4, dumpBudget);

        Gray first = readPng(pngs[0]);
        int w = first.width, hgt = first.height, stride = w + pad;
        int planeLen = (hgt - 1) * stride + w;
        ByteBuffer heap = ByteBuffer.allocate(planeLen);
        check(NativeCore.nativeProcessFrame(h, heap, w, hgt, stride, 1, 0, -1, -1, -1, -1, -1)
                == NativeCore.E_INVALID_ARGUMENT, "ByteBuffer non direct -> E_INVALID_ARGUMENT");
        ByteBuffer shortBuf = ByteBuffer.allocateDirect(planeLen - 1);
        check(NativeCore.nativeProcessFrame(h, shortBuf, w, hgt, stride, 1, 0, -1, -1, -1, -1, -1)
                == NativeCore.E_BUFFER_TOO_SMALL, "tampon court d'un octet -> E_BUFFER_TOO_SMALL");
        check(NativeCore.nativeProcessFrame(h, null, w, hgt, stride, 1, 0, -1, -1, -1, -1, -1)
                == NativeCore.E_INVALID_ARGUMENT, "tampon null -> E_INVALID_ARGUMENT");
        ByteBuffer plane = ByteBuffer.allocateDirect(planeLen);
        check(NativeCore.nativeProcessFrame(987654321L, plane, w, hgt, stride, 1, 0, -1, -1, -1, -1, -1)
                == NativeCore.E_INVALID_HANDLE, "handle inconnu -> E_INVALID_HANDLE");
        check(NativeCore.nativeProcessFrame(h, plane, w, hgt, w - 1, 1, 0, -1, -1, -1, -1, -1)
                == NativeCore.E_INVALID_ARGUMENT, "rowStride < width -> E_INVALID_ARGUMENT");
        check(NativeCore.nativeProcessFrame(h, plane, w, hgt, stride, 1, 45, -1, -1, -1, -1, -1)
                == NativeCore.E_INVALID_ARGUMENT, "rotation 45 -> E_INVALID_ARGUMENT");

        // --- transfert complet ---
        List<Long> callNs = new ArrayList<>();
        int processed = 0, backlogRetries = 0, packets = 0;
        boolean confirmed = false, pausedOnce = false;
        String state = "?";
        byte[] row = new byte[stride];
        long t0 = System.nanoTime();
        for (int i = 0; i < pngs.length && i < maxFrames; i++) {
            Gray g = readPng(pngs[i]);
            if (g.width != w || g.height != hgt) throw new IOException("taille incohérente : " + pngs[i]);
            plane.clear();
            for (int y = 0; y < hgt; y++) {
                System.arraycopy(g.data, y * w, row, 0, w);
                Arrays.fill(row, w, stride, (byte) 0xA5);
                plane.position(y * stride);
                plane.put(row, 0, y == hgt - 1 ? w : stride);
            }
            plane.clear();
            long ts = 1_000_000_000L + i * 16_666_667L;
            int rc;
            while (true) {
                long a = System.nanoTime();
                rc = NativeCore.nativeProcessFrame(h, plane, w, hgt, stride, 1, 0, ts, -1, -1, 16_666_667L, -1);
                long d = System.nanoTime() - a;
                if (rc == NativeCore.E_BACKLOG_FULL) { backlogRetries++; Thread.sleep(2); continue; }
                if (rc >= 0) callNs.add(d);
                break;
            }
            if (rc < 0) { check(false, "image " + i + " : code " + rc); break; }
            processed++;
            packets += rc;
            if (i % 10 == 9) {
                String snap = NativeCore.nativeSnapshotJson(h);
                state = find(snap, "\"state\":\"([A-Z_]+)\"");
                if (!confirmed && "AWAIT_CONFIRMATION".equals(state)) {
                    String id = find(snap, "\"pending_manifest\":\\{\"manifest_id\":\"([0-9a-f]{64})\"");
                    check(expectedId.equals(id), "manifeste en attente = frames.json (" + id + ")");
                    check(snap.contains("\"manifest\":null"), "aucune session avant l'accord");
                    NativeCore.nativeConfirm(h, id);
                    confirmed = true;
                } else if (confirmed && !pausedOnce && i > 300) {
                    NativeCore.nativePause(h);
                    int prc = NativeCore.nativeProcessFrame(h, plane, w, hgt, stride, 1, 0, ts, -1, -1, -1, -1);
                    check(prc == NativeCore.E_PAUSED, "pause -> E_PAUSED (" + prc + ")");
                    String ps = NativeCore.nativeSnapshotJson(h);
                    check("PAUSED".equals(find(ps, "\"state\":\"([A-Z_]+)\"")), "état PAUSED");
                    NativeCore.nativeResume(h);
                    pausedOnce = true;
                }
                if ("COMPLETE".equals(state)) break;
            }
        }
        long wallNs = System.nanoTime() - t0;
        // Attente de la fin des décodages et de la finalisation automatique.
        long deadline = System.nanoTime() + 60_000_000_000L;
        String snap = NativeCore.nativeSnapshotJson(h);
        while (!"COMPLETE".equals(find(snap, "\"state\":\"([A-Z_]+)\"")) && System.nanoTime() < deadline) {
            Thread.sleep(50);
            snap = NativeCore.nativeSnapshotJson(h);
        }
        state = find(snap, "\"state\":\"([A-Z_]+)\"");
        check("COMPLETE".equals(state), "état final COMPLETE (" + state + ") après " + processed + " images");
        String fin = NativeCore.nativeFinalize(h);
        System.out.println("FINAL " + fin);
        String finSha = find(fin, "\"sha256\":\"([0-9a-f]{64})\"");
        String finPath = find(fin, "\"path\":\"(.*?)\",\"size\"");
        if (finPath != null) finPath = finPath.replace("\\\\", "\\");
        check(expectedSha.equals(finSha), "SHA-256 natif = frames.json");
        String javaSha = finPath == null ? null : sha256(new File(finPath));
        check(expectedSha.equals(javaSha), "SHA-256 recalculé en Java sur le fichier publié = " + javaSha);
        NativeCore.nativeStopFrameDump(h);
        NativeCore.nativeStopFrameDump(h);
        String dumpSnap = NativeCore.nativeSnapshotJson(h);
        String written = find(dumpSnap, "\"frame_dump\":\\{[^}]*\"written\":(\\d+)");
        File[] dumped = dumpDir.listFiles((d, n) -> n.endsWith(".pgm"));
        File index = new File(dumpDir, "frames.jsonl");
        int indexLines = index.isFile() ? Files.readAllLines(index.toPath()).size() : -1;
        check(written != null && dumped != null && Integer.parseInt(written) == dumped.length
                        && dumped.length == indexLines && dumped.length >= 1 && dumped.length <= 4,
                "enregistreur d'images : " + written + " écrites, " + (dumped == null ? 0 : dumped.length)
                        + " PGM, " + indexLines + " lignes frames.jsonl");
        if (dumped != null && dumped.length > 0) {
            byte[] pgm = Files.readAllBytes(new File(dumpDir, "frame_000000.pgm").toPath());
            String head = "P5\n" + w + " " + hgt + "\n255\n";
            check(pgm.length == head.length() + w * hgt
                            && new String(pgm, 0, head.length(), "US-ASCII").equals(head),
                    "PGM P5 " + w + "x" + hgt + " sans bourrage de ligne (" + pgm.length + " octets)");
        }
        NativeCore.nativeStopTrace(h);
        String trace = new String(Files.readAllBytes(tracePath.toPath()), "UTF-8");
        check(trace.contains("\"event\":\"tiles\"") && trace.contains("\"tiles\":[{\"tile\":0,"),
                "trace JSONL : lignes tiles (compteurs par tuile)");
        boolean tilesClean = true;
        for (String line : trace.split("\n")) {
            if (line.contains("\"event\":\"tiles\"")
                    && !(line.contains("\"packets_valid\":null") && line.contains("\"unique_symbols\":null")
                            && line.contains("\"verified_bytes\":null"))) {
                tilesClean = false;
            }
        }
        check(tilesClean, "trace JSONL : lignes tiles sans compteurs de progression recopiés");
        check(trace.contains("\"source\":\"materiel\"") && trace.contains("\"event\":\"complete\""),
                "trace JSONL (" + trace.split("\n").length + " lignes, événement complete)");
        String list = NativeCore.nativeListSessionsJson(store.getPath());
        check(list.contains(expectedId) && list.contains("\"store_open\":true"), "liste des sessions (magasin ouvert)");
        expectThrows(IllegalStateException.class, "[STORE_IN_USE]",
                () -> NativeCore.nativeDeleteSession(store.getPath(), expectedId));

        // --- mesures (temps d'appel JNI complet de nativeProcessFrame) ---
        long[] ns = new long[callNs.size()];
        for (int i = 0; i < ns.length; i++) ns[i] = callNs.get(i);
        Arrays.sort(ns);
        double sum = 0;
        for (long v : ns) sum += v;
        System.out.printf("MEASURE frames=%d size=%dx%d stride=%d demod_threads=%d packets=%d backlog_retries=%d "
                        + "call_ms_mean=%.3f call_ms_median=%.3f call_ms_p95=%.3f call_ms_max=%.3f wall_s=%.3f%n",
                ns.length, w, hgt, stride, demodThreads, packets, backlogRetries,
                sum / ns.length / 1e6, ns[ns.length / 2] / 1e6, ns[(int) (ns.length * 0.95)] / 1e6,
                ns[ns.length - 1] / 1e6, wallNs / 1e9);
        System.out.println("SNAPSHOT " + snap);

        NativeCore.nativeDestroy(h);
        NativeCore.nativeDestroy(h);
        check(NativeCore.nativeProcessFrame(h, plane, w, hgt, stride, 1, 0, -1, -1, -1, -1, -1)
                == NativeCore.E_INVALID_HANDLE, "handle détruit -> E_INVALID_HANDLE");
        String after = NativeCore.nativeListSessionsJson(store.getPath());
        check(after.contains("\"finalized\":true") && after.contains("\"store_open\":false"),
                "session finalisée listée après destruction");
        check(NativeCore.nativeDeleteSession(store.getPath(), expectedId), "suppression de la session");
        check(!NativeCore.nativeListSessionsJson(store.getPath()).contains(expectedId), "session supprimée");
        tracePath.delete();
        deleteTree(dumpDir);
        deleteTree(store);
        System.out.println(failures == 0 ? "RESULT PASS" : "RESULT FAIL (" + failures + ")");
        System.exit(failures == 0 ? 0 : 1);
    }
}
