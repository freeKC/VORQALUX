package com.vorqalux.receiver.core;

import java.io.File;
import java.io.IOException;
import java.io.RandomAccessFile;
import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Banc JNI réel du profil rapide FF1 (lot L8) : charge libvq_ffi (DLL Windows sur PC, .so arm64
 * sous ART sur le téléphone) et pilote TOUTES les méthodes {@code nativeFast…} à travers JNI, avec
 * les images d'un jeu {@code vqlab-capture-1} (meta.json, frames.jsonl, luma.raw) recopiées dans
 * des {@code ByteBuffer} DIRECTS, comme le ferait l'application avec {@code Image.planes[0]}.
 * REJEU d'images enregistrées, pas une capture ; sur PC, pas une mesure du téléphone.
 *
 * <p>Sources multiples (ABI 2.1) : session de référence à une source puis session
 * multi-sources, toutes deux à file large (4096, aucune image retirée : décodage déterministe) et
 * veille coupée ; le même jeu soumis à la source 1 par {@code nativeFastSubmitFrameSource} donne la
 * même empreinte de décodage que la référence ; source 2 déclarée, numérotée avec un trou (pertes
 * caméra comptées), arrêtée, refus propres. (La première section garde sa file de 64 images :
 * à cadence libre, des images peuvent y être retirées et son empreinte varier.)
 *
 * <p>Usage : {@code FastJniHarness <jeu> <magasin_vide> [empreinte_decodage_attendue]}. Réglages
 * stricts (file d'entrée large, dégradation coupée, images soumises sans cadence) : le décodage
 * doit être identique au récepteur du PC. Sortie : lignes {@code CHECK ok|FAIL …}, puis
 * {@code RESULT PASS|FAIL}. Code de sortie 0 seulement si tout passe.
 */
public final class FastJniHarness {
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

    private static long num(String json, String regex) {
        String v = find(json, regex);
        return v == null ? -1 : Long.parseLong(v);
    }

    static final class Frame {
        long index, ts, dropped;
        ByteBuffer plane;
    }

    /** Section ABI 2.1 : les trois fonctions des sources multiples par le vrai JNI. */
    private static void multiSources(String store, List<Frame> frames, int w, int h, String decode) {
        String version = NativeCore.nativeVersion();
        check(version.contains("\"abi_minor\":" + NativeCore.ABI_MINOR), "abi_minor " + NativeCore.ABI_MINOR);
        String cfg = "{\"accept\":\"first\",\"fingerprint\":true,\"input_queue\":4096,"
                + "\"degrade\":false,\"standby_after_frames\":0}";
        long hr = NativeCore.nativeFastCreate(store + "-ref", cfg);
        for (Frame f : frames) {
            NativeCore.nativeFastSubmitFrame(hr, f.plane, w, h, w, 1, f.ts, f.index, (int) f.dropped);
        }
        String ref = find(NativeCore.nativeFastFinalize(hr), "\"decode_sha256\":\"([0-9a-f]{64})\"");
        NativeCore.nativeFastDestroy(hr);
        long hm = NativeCore.nativeFastCreate(store, cfg);
        check(hm > 0, "handle multi-sources " + hm);
        Frame f0 = frames.get(0);
        check(NativeCore.nativeFastSubmitFrameSource(hm, 1, f0.plane, w, h, w, 1, f0.ts, -1, -1, -1, -1, -1)
                == NativeCore.E_UNKNOWN_SOURCE, "source 1 non déclarée : E_UNKNOWN_SOURCE");
        check(NativeCore.nativeFastSubmitFrameSource(hm, -1, f0.plane, w, h, w, 1, f0.ts, -1, -1, -1, -1, -1)
                == NativeCore.E_INVALID_ARGUMENT, "indice de source négatif : E_INVALID_ARGUMENT");
        expectThrows(IllegalArgumentException.class, "[INVALID_ARGUMENT]",
                () -> NativeCore.nativeFastDeclareSource(hm, 1, "{\"inconnu\": 1}"));
        expectThrows(IllegalArgumentException.class, "[INVALID_ARGUMENT]",
                () -> NativeCore.nativeFastDeclareSource(hm, 8, ""));
        expectThrows(IllegalArgumentException.class, "[INVALID_ARGUMENT]",
                () -> NativeCore.nativeFastStopSource(hm, 5));
        NativeCore.nativeFastDeclareSource(hm, 1, "{\"info\": {\"label\": \"banc\", \"width\": " + w + "}}");
        int accepted = 0;
        for (Frame f : frames) {
            if (NativeCore.nativeFastSubmitFrameSource(hm, 1, f.plane, w, h, w, 1, f.ts, 8000000L, 100,
                    16000000L, f.index, 1) == NativeCore.FAST_ACCEPTED) accepted++;
        }
        check(accepted == frames.size(), "source 1 : images acceptées " + accepted + " / " + frames.size());
        // Source 2 : deux images noires (aucun état), numéros 10 puis 13 : deux pertes caméra.
        NativeCore.nativeFastDeclareSource(hm, 2, "{\"front_threads\": 1, \"ldpc_threads\": 1}");
        ByteBuffer black = ByteBuffer.allocateDirect(w * h);
        check(NativeCore.nativeFastSubmitFrameSource(hm, 2, black, w, h, w, 1, 1000L, -1, -1, -1, 10, 3)
                == NativeCore.FAST_ACCEPTED, "source 2 : image 10 acceptée");
        check(NativeCore.nativeFastSubmitFrameSource(hm, 2, black, w, h, w, 1, 2000L, -1, -1, -1, 13, 3)
                == NativeCore.FAST_ACCEPTED, "source 2 : image 13 acceptée");
        String snap = NativeCore.nativeFastSnapshotJson(hm);
        int i2 = snap.indexOf("{\"index\":2,");
        check(i2 > 0 && num(snap.substring(i2), "\"camera_dropped\":(\\d+)") == 2,
                "source 2 : deux pertes caméra déduites du numéro de capture");
        check(snap.contains("\"fusion\":{"), "instantané : section fusion");
        NativeCore.nativeFastStopSource(hm, 2);
        NativeCore.nativeFastStopSource(hm, 2);
        check(NativeCore.nativeFastSubmitFrameSource(hm, 2, black, w, h, w, 1, 3000L, -1, -1, -1, 14, 3)
                == NativeCore.E_UNKNOWN_SOURCE, "source 2 arrêtée : E_UNKNOWN_SOURCE");
        String fin = NativeCore.nativeFastFinalize(hm);
        String d1 = find(fin, "\"decode_sha256\":\"([0-9a-f]{64})\"");
        System.out.println("multi-sources : statut " + find(fin, "\"status\":\"([A-Z_]+)\"") + ", empreinte " + d1);
        System.out.println("multi-sources : évictions " + num(fin, "\"evicted_predicted_covered\":(\\d+)")
                + ", ignorées en veille " + num(fin, "\"skipped_standby\":(\\d+)")
                + ", états perdus " + num(fin, "\"states_lost\":(\\d+)"));
        check(ref != null && ref.equals(d1), "source 1 : même empreinte_decodage que la référence à une source " + ref);
        check(fin.contains("\"source_stopped\"") && fin.contains("\"source_ended\""), "événements d'arrêt de source");
        NativeCore.nativeFastDestroy(hm);
    }

    public static void main(String[] args) throws Exception {
        if (args.length < 2) {
            System.err.println("usage : FastJniHarness <jeu> <magasin_vide> [empreinte_decodage_attendue]");
            System.exit(2);
        }
        File cap = new File(args[0]);
        String store = args[1];
        String expect = args.length > 2 ? args[2].toLowerCase() : null;
        String meta = new String(Files.readAllBytes(new File(cap, "meta.json").toPath()), StandardCharsets.UTF_8);
        int w = Integer.parseInt(find(meta, "\"width\"\\s*:\\s*(\\d+)"));
        int h = Integer.parseInt(find(meta, "\"height\"\\s*:\\s*(\\d+)"));
        List<Frame> frames = new ArrayList<>();
        try (RandomAccessFile raw = new RandomAccessFile(new File(cap, "luma.raw"), "r")) {
            FileChannel ch = raw.getChannel();
            for (String line : Files.readAllLines(new File(cap, "frames.jsonl").toPath(), StandardCharsets.UTF_8)) {
                if (line.trim().isEmpty()) continue;
                Frame f = new Frame();
                f.index = num(line, "\"index\"\\s*:\\s*(\\d+)");
                f.ts = num(line, "\"sensor_timestamp_ns\"\\s*:\\s*(\\d+)");
                long d = num(line, "\"dropped_before\"\\s*:\\s*(\\d+)");
                f.dropped = Math.max(d, 0);
                long off = num(line, "\"luma_offset\"\\s*:\\s*(\\d+)");
                f.plane = ByteBuffer.allocateDirect(w * h);
                int n = 0;
                while (f.plane.hasRemaining()) {
                    int r = ch.read(f.plane, off + n);
                    if (r < 0) throw new IOException("luma.raw tronqué");
                    n += r;
                }
                f.plane.clear();
                frames.add(f);
            }
        }
        System.out.println("jeu : " + frames.size() + " images " + w + " x " + h);

        String version = NativeCore.nativeVersion();
        check(version.contains("\"abi\":" + NativeCore.ABI_VERSION), "ABI " + NativeCore.ABI_VERSION + " : " + version);
        check(version.contains("\"FF1\""), "profil FF1 annoncé");

        // Refus propres avant création.
        expectThrows(IllegalArgumentException.class, "[INVALID_ARGUMENT]",
                () -> NativeCore.nativeFastCreate(store, "{\"front_threads\": 0}"));
        expectThrows(IllegalArgumentException.class, "[INVALID_ARGUMENT]",
                () -> NativeCore.nativeFastCreate(null, ""));
        check(NativeCore.nativeFastSubmitFrame(424242L, frames.get(0).plane, w, h, w, 1, 0, 0, 0)
                == NativeCore.E_INVALID_HANDLE, "image sur un handle inventé : E_INVALID_HANDLE");
        expectThrows(IllegalStateException.class, "[INVALID_HANDLE]", () -> NativeCore.nativeFastSnapshotJson(424242L));
        NativeCore.nativeFastDestroy(424242L);
        check(true, "destruction d'un handle inventé : ignorée");

        long hd = NativeCore.nativeFastCreate(store,
                "{\"accept\":\"first\",\"fingerprint\":true,\"input_queue\":64,\"degrade\":false}");
        check(hd > 0, "handle rapide " + hd);
        expectThrows(IllegalStateException.class, "[STORE_IN_USE]", () -> NativeCore.nativeFastCreate(store, ""));
        expectThrows(IllegalStateException.class, "[STORE_IN_USE]", () -> NativeCore.nativeCreate(store, ""));
        expectThrows(IllegalStateException.class, "[INVALID_HANDLE]", () -> NativeCore.nativeSnapshotJson(hd));
        NativeCore.nativeFastStartTrace(hd, new File(store).getParent() + File.separator + "fast_jni_trace.jsonl");
        NativeCore.nativeFastSetDeviceState(hd, "{\"thermal_status\": 0, \"battery_level_pct\": 80}");
        expectThrows(IllegalArgumentException.class, "[INVALID_ARGUMENT]", () -> NativeCore.nativeFastSetDeviceState(hd, "{"));
        expectThrows(IllegalArgumentException.class, "[INVALID_ARGUMENT]",
                () -> NativeCore.nativeFastConfirm(hd, "pas un identifiant"));
        expectThrows(IllegalStateException.class, "[UNKNOWN_MANIFEST]",
                () -> NativeCore.nativeFastConfirm(hd, "00000000000000000000000000000000000000000000000000000000000000ff"));

        // Plans invalides : codes, jamais d'exception.
        ByteBuffer heap = ByteBuffer.allocate(64);
        check(NativeCore.nativeFastSubmitFrame(hd, null, 8, 8, 8, 1, 0, -1, -1) == NativeCore.E_INVALID_ARGUMENT, "plan null");
        check(NativeCore.nativeFastSubmitFrame(hd, heap, 8, 8, 8, 1, 0, -1, -1) == NativeCore.E_INVALID_ARGUMENT, "tampon non direct");
        ByteBuffer small = ByteBuffer.allocateDirect(63);
        check(NativeCore.nativeFastSubmitFrame(hd, small, 8, 8, 8, 1, 0, -1, -1) == NativeCore.E_BUFFER_TOO_SMALL, "tampon trop court");
        check(NativeCore.nativeFastSubmitFrame(hd, small, 1, 8, 8, 1, 0, -1, -1) == NativeCore.E_INVALID_ARGUMENT, "largeur 1");
        check(NativeCore.nativeFastSubmitFrame(hd, small, 4, 4, 4, 2, 0, -1, -1) == NativeCore.E_INVALID_ARGUMENT, "pas de pixel 2");
        check(NativeCore.nativeFastSubmitFrame(hd, small, -4, 4, 4, 1, 0, -1, -1) == NativeCore.E_INVALID_ARGUMENT, "largeur négative");

        // Pause : refus E_PAUSED.
        NativeCore.nativeFastPause(hd);
        check(NativeCore.nativeFastSubmitFrame(hd, frames.get(0).plane, w, h, w, 1, frames.get(0).ts, frames.get(0).index, 0)
                == NativeCore.E_PAUSED, "image pendant la pause : E_PAUSED");
        NativeCore.nativeFastResume(hd);

        // Rejeu sans cadence.
        long t0 = System.nanoTime();
        int accepted = 0, worst = 0;
        long worstNs = 0;
        for (Frame f : frames) {
            long a = System.nanoTime();
            int rc = NativeCore.nativeFastSubmitFrame(hd, f.plane, w, h, w, 1, f.ts, f.index, (int) f.dropped);
            long d = System.nanoTime() - a;
            worstNs = Math.max(worstNs, d);
            if (rc == NativeCore.FAST_ACCEPTED) accepted++;
        }
        check(accepted == frames.size(), "images acceptées : " + accepted + " / " + frames.size());
        System.out.printf("MEASURE soumission JNI : %d images en %.1f ms, pire %.2f ms (copie 4K comprise ; PC, pas le téléphone)%n",
                frames.size(), (System.nanoTime() - t0) / 1e6, worstNs / 1e6);
        String snap = NativeCore.nativeFastSnapshotJson(hd);
        check(snap.startsWith("{\"abi\":" + NativeCore.ABI_VERSION), "instantané JSON (" + snap.length() + " caractères)");
        check(num(snap, "\"submitted\":(\\d+)") >= frames.size(), "instantané : images soumises comptées");

        String fin = NativeCore.nativeFastFinalize(hd);
        String decode = find(fin, "\"decode_sha256\":\"([0-9a-f]{64})\"");
        long states = num(fin, "\"fingerprint\":\\{\"states\":(\\d+)");
        long blocks = num(fin, "\"blocks_decoded\":(\\d+)");
        System.out.println("finalisation : statut " + find(fin, "\"status\":\"([A-Z_]+)\"") + ", " + states + " états, "
                + blocks + " blocs décodés, empreinte_decodage " + decode);
        check(decode != null, "empreinte du décodage rendue");
        if (expect != null) check(expect.equals(decode), "empreinte_decodage identique à l'attendue " + expect);
        expectThrows(IllegalStateException.class, "[INVALID_STATE]", () -> NativeCore.nativeFastFinalize(hd));
        expectThrows(IllegalStateException.class, "[INVALID_STATE]", () -> NativeCore.nativeFastPause(hd));
        check(NativeCore.nativeFastSubmitFrame(hd, frames.get(0).plane, w, h, w, 1, 0, -1, -1) == NativeCore.E_CLOSED,
                "image après finalisation : E_CLOSED");
        check(NativeCore.nativeFastSnapshotJson(hd).contains("\"finished\":true"), "instantané après finalisation");
        NativeCore.nativeFastStopTrace(hd);
        NativeCore.nativeFastDestroy(hd);
        check(NativeCore.nativeFastSubmitFrame(hd, frames.get(0).plane, w, h, w, 1, 0, -1, -1) == NativeCore.E_INVALID_HANDLE,
                "image après destruction : E_INVALID_HANDLE");
        expectThrows(IllegalStateException.class, "[INVALID_HANDLE]", () -> NativeCore.nativeFastSnapshotJson(hd));
        NativeCore.nativeFastDestroy(hd);
        long again = NativeCore.nativeFastCreate(store, "");
        check(again > hd, "magasin libéré, nouveau handle " + again);
        NativeCore.nativeFastDestroy(again);

        multiSources(store + "-multi", frames, w, h, decode);

        System.out.println("RESULT " + (failures == 0 ? "PASS" : "FAIL (" + failures + ")"));
        System.exit(failures == 0 ? 0 : 1);
    }
}
