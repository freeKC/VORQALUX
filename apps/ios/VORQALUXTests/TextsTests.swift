import XCTest
@testable import VORQALUX

/// Textes : mêmes clés en français et en anglais, mêmes marqueurs de format, aucun tiret
/// cadratin, aucun terme technique dans le parcours simple (liste de PlainTextTest, Android).
final class TextsTests: XCTestCase {
    private func table(_ lang: String) throws -> [String: String] {
        let path = try XCTUnwrap(Bundle.main.path(forResource: lang, ofType: "lproj"), "\(lang).lproj absent")
        let url = URL(fileURLWithPath: path).appendingPathComponent("Localizable.strings")
        return try XCTUnwrap(NSDictionary(contentsOf: url) as? [String: String], "\(lang) illisible")
    }

    override func tearDown() {
        L10n.bundle = .main
        super.tearDown()
    }

    func testSameKeysInBothLanguages() throws {
        let fr = try table("fr")
        let en = try table("en")
        XCTAssertFalse(fr.isEmpty)
        XCTAssertEqual(Set(fr.keys), Set(en.keys))
    }

    func testSameFormatSpecifiers() throws {
        let fr = try table("fr")
        let en = try table("en")
        let regex = try NSRegularExpression(pattern: "%(\\d\\$)?[@d]")
        func specs(_ s: String) -> [String] {
            regex.matches(in: s, range: NSRange(s.startIndex..., in: s)).map { (s as NSString).substring(with: $0.range) }.sorted()
        }
        for (k, v) in fr {
            XCTAssertEqual(specs(v), specs(en[k] ?? ""), k)
        }
    }

    func testNoEmDashAnywhere() throws {
        for lang in ["fr", "en"] {
            for (k, v) in try table(lang) {
                XCTAssertFalse(v.contains("\u{2014}"), "\(lang) \(k)")
            }
        }
    }

    func testNoTechnicalWordsInFrench() throws {
        let forbidden: Set<String> = [
            "ff1", "p0", "profil", "profils", "trame", "trames", "module", "modules", "programme", "programmes",
            "type", "types", "code", "codes", "tenue", "tenues", "état", "états", "bloc", "blocs", "symbole", "symboles",
            "chunk", "chunks", "manifeste", "manifestes", "pose", "poses", "iso", "fil", "fils", "trace", "traces",
            "net", "habillage", "habillages", "expérimental", "expérimentale", "expérimentaux", "expérimentales", "sha",
        ]
        for (k, v) in try table("fr") {
            let words = v.lowercased().components(separatedBy: CharacterSet.letters.union(.decimalDigits).inverted)
            let found = words.filter { forbidden.contains($0) }
            XCTAssertTrue(found.isEmpty, "\(k) : \(found)")
        }
    }

    func testSameWordsAsAndroid() throws {
        let fr = try table("fr")
        XCTAssertEqual(fr["common.send"], "Envoyer")
        XCTAssertEqual(fr["common.receive"], "Recevoir")
        XCTAssertEqual(fr["receive.ask_title"], "Recevoir ce fichier ?")
        XCTAssertEqual(fr["receive.refuse"], "Refuser")
        XCTAssertEqual(fr["receive.received"], "Fichier reçu")
        XCTAssertEqual(fr["receive.open_with"], "Ouvrir avec")
        XCTAssertEqual(fr["send.safety_title"], "Attention : écran clignotant")
        XCTAssertEqual(fr["common.i_understand"], "J'ai compris")
    }

    /// Texte ou lien reçu : mots de PlainText.kt (Android), dans les deux langues.
    func testDeliveredWordsAsAndroid() throws {
        let fr = try table("fr")
        XCTAssertEqual(fr["receive.text_title"], "Texte reçu")
        XCTAssertEqual(fr["receive.link_title"], "Lien reçu")
        XCTAssertEqual(fr["common.copy"], "Copier")
        XCTAssertEqual(fr["common.share"], "Partager")
        XCTAssertEqual(fr["receive.open_link"], "Ouvrir le lien")
        XCTAssertEqual(fr["receive.copy_address"], "Copier l'adresse")
        XCTAssertEqual(fr["receive.link_check"], "Vérifiez l'adresse avant d'ouvrir le lien.")
        let en = try table("en")
        XCTAssertEqual(en["receive.text_title"], "Text received")
        XCTAssertEqual(en["receive.link_title"], "Link received")
        XCTAssertEqual(en["receive.open_link"], "Open the link")
        XCTAssertEqual(en["receive.copy_address"], "Copy the address")
        // Échec d'ouverture : mots de Windows (plain.rs), iOS n'en donne pas la cause.
        XCTAssertEqual(fr["receive.link_open_none"], "Le lien n'a pas pu être ouvert.")
        XCTAssertEqual(en["receive.link_open_none"], "The link could not be opened.")
    }

    /// Repli anglais pour toute langue autre que le français, comme sur Android (IND-I2-30).
    func testLanguageFallsBackToEnglish() {
        XCTAssertEqual(L10n.pick("fr"), .fr)
        XCTAssertEqual(L10n.pick("fr-CA"), .fr)
        XCTAssertEqual(L10n.pick("en"), .en)
        XCTAssertEqual(L10n.pick("de"), .en)
        XCTAssertEqual(L10n.pick(nil), .en)
        // Les textes suivent la région de développement quand aucune langue du téléphone ne convient.
        XCTAssertEqual(Bundle.main.object(forInfoDictionaryKey: "CFBundleDevelopmentRegion") as? String, "en")
    }

    func testFormatting() {
        XCTAssertEqual(Format.bytes(Int64(512), lang: .fr), "512 o")
        XCTAssertEqual(Format.bytes(Int64(1536), lang: .fr), "1,50 Kio")
        XCTAssertEqual(Format.bytes(Int64(1536), lang: .en), "1.50 KiB")
        XCTAssertEqual(Format.bytes(Int64(12_900_000), lang: .fr), "12,3 Mio")
        XCTAssertEqual(Format.percent(42, lang: .fr), "42 %")
        XCTAssertEqual(Format.percent(42, lang: .en), "42%")
        XCTAssertEqual(Format.duration(seconds: 40), "40 s")
        XCTAssertEqual(Format.duration(seconds: 185), "3 min")
        XCTAssertEqual(Format.duration(seconds: 3900), "1 h 05 min")
    }

    func testRemainingInFrench() throws {
        let path = try XCTUnwrap(Bundle.main.path(forResource: "fr", ofType: "lproj"))
        L10n.bundle = try XCTUnwrap(Bundle(path: path))
        XCTAssertEqual(Phrases.remaining(seconds: 30), "Moins d'une minute restante")
        XCTAssertEqual(Phrases.remaining(seconds: 70), "Environ 1 min restante")
        XCTAssertEqual(Phrases.remaining(seconds: 185), "Environ 3 min restantes")
        XCTAssertEqual(Phrases.remaining(seconds: 3900), "Environ 1 h 05 min restantes")
        XCTAssertEqual(Phrases.estimated(seconds: 40), "Durée estimée : au moins 40 s")
    }
}
