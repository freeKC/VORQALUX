//! Le nom reçu n'est jamais un chemin.

use vq_content::{sanitize_name, DEFAULT_NAME, MAX_NAME_BYTES};

/// Propriétés communes à tout résultat.
fn assert_safe(input: &str) -> String {
    let out = sanitize_name(input);
    assert!(!out.is_empty(), "{input:?}");
    assert!(
        out.len() <= MAX_NAME_BYTES,
        "{input:?} -> {} octets",
        out.len()
    );
    assert!(
        !out.contains(['/', '\\', ':', '<', '>', '"', '|', '?', '*']),
        "{input:?} -> {out:?}"
    );
    assert!(!out.chars().any(char::is_control), "{input:?} -> {out:?}");
    assert!(!out.contains(".."), "{input:?} -> {out:?}");
    assert!(
        !out.starts_with('.') && !out.ends_with('.') && !out.ends_with(' '),
        "{out:?}"
    );
    assert_ne!(out, ".");
    // Le résultat est stable : le réassainir ne change rien.
    assert_eq!(sanitize_name(&out), out, "non idempotent pour {input:?}");
    out
}

#[test]
fn traversal_is_removed() {
    assert_eq!(assert_safe("../../foo"), "foo");
    assert_eq!(assert_safe("..\\..\\windows\\system32"), "windows_system32");
    assert_eq!(assert_safe("/etc/passwd"), "etc_passwd");
    assert_eq!(assert_safe("a/./b/../c.txt"), "a_b_c.txt");
    assert_eq!(assert_safe(".."), DEFAULT_NAME);
    assert_eq!(assert_safe("."), DEFAULT_NAME);
    assert_eq!(assert_safe("..."), DEFAULT_NAME);
    assert_eq!(assert_safe("a..b"), "a.b");
}

#[test]
fn drive_and_streams_are_removed() {
    assert_eq!(assert_safe("C:\\x"), "C_x");
    assert_eq!(assert_safe("C:x"), "C_x");
    assert_eq!(
        assert_safe("\\\\server\\share\\f.bin"),
        "server_share_f.bin"
    );
    assert_eq!(assert_safe("file.txt:hidden"), "file.txt_hidden");
    assert_eq!(assert_safe("what?*.txt"), "what__.txt");
}

#[test]
fn windows_reserved_names() {
    assert_eq!(assert_safe("con"), "_con");
    assert_eq!(assert_safe("CON"), "_CON");
    assert_eq!(assert_safe("nul.txt"), "_nul.txt");
    assert_eq!(assert_safe("LPT1"), "_LPT1");
    assert_eq!(assert_safe("com9.tar.gz"), "_com9.tar.gz");
    assert_eq!(assert_safe("aux "), "_aux");
    assert_eq!(assert_safe("console.log"), "console.log");
    assert_eq!(assert_safe("dir/con"), "dir_con");
}

#[test]
fn empty_and_control_characters() {
    assert_eq!(assert_safe(""), DEFAULT_NAME);
    assert_eq!(assert_safe("   "), DEFAULT_NAME);
    assert_eq!(assert_safe("\0\0\0"), DEFAULT_NAME);
    assert_eq!(assert_safe("a\0b\nc\r\td\u{7f}e\u{9b}"), "abcde");
    assert_eq!(assert_safe("/\\/"), DEFAULT_NAME);
    // Inversion bidirectionnelle servant à maquiller une extension.
    assert_eq!(assert_safe("invoice\u{202E}gpj.exe"), "invoicegpj.exe");
    assert_eq!(assert_safe("\u{FEFF}doc\u{200B}.pdf"), "doc.pdf");
}

#[test]
fn unicode_is_preserved() {
    assert_eq!(assert_safe("Résumé été.pdf"), "Résumé été.pdf");
    assert_eq!(assert_safe("数据.bin"), "数据.bin");
}

#[test]
fn long_names_are_bounded() {
    let long = "a".repeat(1000) + ".tar";
    let out = assert_safe(&long);
    assert_eq!(out.len(), MAX_NAME_BYTES);
    assert!(out.ends_with(".tar"));

    // Multi-octets : la troncature tombe sur une frontière de caractère.
    let wide = "é".repeat(500) + ".txt";
    let out = assert_safe(&wide);
    assert!(out.ends_with(".txt"));
    assert!(out.len() <= MAX_NAME_BYTES);

    // Extension démesurée : troncature simple.
    let ext = "x.".to_string() + &"y".repeat(500);
    let out = assert_safe(&ext);
    assert_eq!(out.len(), MAX_NAME_BYTES);

    // Nom de périphérique découvert par la troncature.
    let nul = |end: &str| format!("nul{}{end}", " ".repeat(130));
    assert_eq!(assert_safe(&nul("x")), "_nul");
    assert_eq!(assert_safe(&nul("x.txt")), "_nul.txt");

    // Composants nombreux.
    let deep = "../".repeat(10_000) + "f";
    assert_eq!(assert_safe(&deep), "f");
}

#[test]
fn arbitrary_inputs_never_panic() {
    // Balayage déterministe de chaînes construites à partir de caractères piégeux.
    let alphabet = [
        "a", ".", "..", "/", "\\", ":", "\0", " ", "é", "\u{202E}", "con", "*", "\n", "数",
    ];
    let mut x: u64 = 0x1234_5678;
    for _ in 0..5_000 {
        let mut s = String::new();
        for _ in 0..(x % 40) {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            s.push_str(alphabet[(x % alphabet.len() as u64) as usize]);
        }
        x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
        assert_safe(&s);
    }
}
