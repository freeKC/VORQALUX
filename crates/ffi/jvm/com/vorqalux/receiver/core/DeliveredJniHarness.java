package com.vorqalux.receiver.core;

import java.nio.charset.StandardCharsets;
import java.util.Arrays;

/**
 * Banc JNI réel de {@code nativeClassifyDelivered} (ABI 2.6, ADR 0019) sur la JVM du PC (DLL
 * {@code vq_ffi.dll}) ou sous ART : passe de vraies chaînes et de vrais tableaux Java par la
 * liaison, y compris les cas que Rust seul ne peut pas fabriquer (nom ou tableau nul, nom qui
 * contient une demi-paire de substitution, tableau de plus de 64 Kio). Code de sortie 0 si tous
 * les cas rendent ce qui est attendu, 1 sinon.
 *
 * <pre>
 * javac --release 11 -encoding UTF-8 -d CLASSES crates/ffi/jvm/com/vorqalux/receiver/core/*.java
 * java -Djava.library.path="$CARGO_TARGET_DIR/release" -cp CLASSES \
 *      com.vorqalux.receiver.core.DeliveredJniHarness
 * </pre>
 */
public final class DeliveredJniHarness {
    private DeliveredJniHarness() {}

    private static int failures = 0;

    private static void check(String label, boolean ok, String seen) {
        System.out.println((ok ? "OK    " : "ÉCHEC ") + label + " : " + seen);
        if (!ok) failures++;
    }

    private static String call(String name, byte[] bytes) {
        return NativeCore.nativeClassifyDelivered(name, bytes);
    }

    private static void expectKind(String label, String name, byte[] bytes, String kind) {
        String json = call(name, bytes);
        boolean ok = json.startsWith("{") && json.contains("\"schema\":\"vorqalux-delivered-1\"")
                && json.contains("\"kind\":\"" + kind + "\"");
        check(label, ok, json.length() > 160 ? json.substring(0, 160) + "…" : json);
    }

    private static void expectIllegalArgument(String label, String name, byte[] bytes) {
        try {
            String json = call(name, bytes);
            check(label, false, "pas d'exception : " + json);
        } catch (IllegalArgumentException e) {
            check(label, e.getMessage() != null && e.getMessage().startsWith("[INVALID_ARGUMENT]"), e.getMessage());
        }
    }

    private static byte[] utf8(String s) {
        return s.getBytes(StandardCharsets.UTF_8);
    }

    public static void main(String[] args) {
        System.out.println("version : " + NativeCore.nativeVersion());
        expectIllegalArgument("nom nul", null, utf8("texte"));
        expectIllegalArgument("tableau nul", "note.txt", null);
        expectKind("contenu vide", "vide.txt", new byte[0], "text");
        expectKind("texte", "partage.txt", utf8("Bonjour,\nà demain.\n"), "text");
        String t = call("note.txt", utf8("a\u202Eb"));
        check("texte : rendu d'affichage", t.contains("\"text\":\"a\u202Eb\"") && t.contains("\"display\":\"a\uFFFDb\""), t);
        expectKind("lien", "Titre.txt", utf8("  HTTPS://example.com/page\n"), "link");
        String l = call("Titre.txt", utf8("  HTTPS://example.com/page\n"));
        check("lien : adresse et hôte rendus", l.contains("\"url\":\"https://example.com/page\"") && l.contains("\"host\":\"example.com\""), l);
        expectKind("schéma refusé", "lien.txt", utf8("javascript:alert(1)"), "text");
        expectKind("fichier", "photo.jpg", utf8("https://example.com/"), "file");
        byte[] juste = new byte[64 * 1024];
        Arrays.fill(juste, (byte) 'a');
        expectKind("64 Kio", "long.txt", juste, "text");
        byte[] gros = new byte[200 * 1024];
        Arrays.fill(gros, (byte) 'a');
        expectKind("200 Kio", "long.txt", gros, "file");
        expectKind("octets invalides", "note.txt", new byte[] {(byte) 0xFF, (byte) 0xFE, 'a'}, "file");
        // Demi-paire de substitution dans le nom : la conversion de jni la remplace (U+FFFD), le
        // nom garde sa fin « .txt » ; constat, pas une exigence de l'ADR.
        String lone = call("\uD800.txt", utf8("Bonjour"));
        System.out.println("CONSTAT nom avec demi-paire : " + lone);
        System.out.println(failures == 0 ? "BILAN : tous les cas passent" : "BILAN : " + failures + " échec(s)");
        System.exit(failures == 0 ? 0 : 1);
    }
}
