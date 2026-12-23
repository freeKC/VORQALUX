import VorqaluxC
import XCTest
@testable import VORQALUX

/// Texte ou lien reçu (ADR 0019). Les réponses JSON sont celles du cœur, recopiées des cas de
/// l'application Android (delivered-fixtures/classify.json) ; les derniers essais appellent la vraie
/// bibliothèque liée à l'application hôte.
final class DeliveredTests: XCTestCase {
    private let linkJSON = #"{"host":"example.com","kind":"link","schema":"vorqalux-delivered-1","url":"https://example.com/page?q=1#haut"}"#
    private let textJSON = #"{"display":"Bonjour,\nà demain.\n","kind":"text","schema":"vorqalux-delivered-1","text":"Bonjour,\nà demain.\n"}"#
    private let link = Delivered.link(url: "https://example.com/page?q=1#haut", host: "example.com")

    // MARK: - réponse du cœur

    func testRealAnswersAreRead() {
        XCTAssertEqual(DeliveredContent.parse(linkJSON), link)
        XCTAssertEqual(DeliveredContent.parse(textJSON), .text(text: "Bonjour,\nà demain.\n", display: "Bonjour,\nà demain.\n"))
        XCTAssertEqual(DeliveredContent.parse(#"{"kind":"file","schema":"vorqalux-delivered-1"}"#), .file)
    }

    func testAnythingElseIsAFile() {
        for json in [
            "", "pas du JSON", "[]", "{}",
            #"{"kind":"link","schema":"autre","url":"https://example.com/","host":"example.com"}"#,
            #"{"kind":"inconnu","schema":"vorqalux-delivered-1"}"#,
            #"{"kind":"text","schema":"vorqalux-delivered-1","text":"a"}"#,
            #"{"kind":"link","schema":"vorqalux-delivered-1","url":"https://example.com/"}"#,
            #"{"kind":"link","schema":"vorqalux-delivered-1","url":"","host":""}"#,
            #"{"kind":"link","schema":"vorqalux-delivered-1","url":1,"host":"example.com"}"#,
        ] {
            XCTAssertEqual(DeliveredContent.parse(json), .file, json)
        }
    }

    // MARK: - seulement après vérification

    func testOnlyAVerifiedFileIsReadAndClassified() throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("vq-\(UUID().uuidString).txt")
        try Data("https://example.com/page?q=1#haut".utf8).write(to: url)
        defer { try? FileManager.default.removeItem(at: url) }
        var names: [String] = []
        let core: DeliveredContent.Core = { name, _ in
            names.append(name)
            return self.linkJSON
        }
        XCTAssertEqual(DeliveredContent.forFinal(passed: false, path: url.path, core: core), .file)
        XCTAssertEqual(DeliveredContent.forFinal(passed: true, path: nil, core: core), .file)
        XCTAssertEqual(DeliveredContent.forFinal(passed: true, path: url.path + ".absent", core: core), .file)
        XCTAssertTrue(names.isEmpty)
        XCTAssertEqual(DeliveredContent.forFinal(passed: true, path: url.path, core: core), link)
        XCTAssertEqual(names, [url.lastPathComponent])
        // Classification refusée : écran de fin habituel.
        XCTAssertEqual(DeliveredContent.forFinal(passed: true, path: url.path, core: { _, _ in nil }), .file)
    }

    func testReadHeadIsBounded() throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("vq-\(UUID().uuidString).txt")
        try Data(repeating: 0x61, count: 100_000).write(to: url)
        defer { try? FileManager.default.removeItem(at: url) }
        XCTAssertEqual(try DeliveredContent.readHead(of: url).count, 65_537)
        XCTAssertEqual(try DeliveredContent.readHead(of: url, max: 10).count, 10)
    }

    // MARK: - règles d'écran

    func testBlankTextIsShownAsAFile() {
        for blank in ["", " \t\r\n", "\u{A0}\u{2028}\u{3000}", "\u{200C}\u{200D}\u{AD}", "\u{1C}\u{1F}"] {
            XCTAssertTrue(DeliveredContent.isBlank(blank))
            XCTAssertEqual(DeliveredContent.onScreen(.text(text: blank, display: blank)), .file)
        }
        XCTAssertFalse(DeliveredContent.isBlank(" a "))
        XCTAssertFalse(DeliveredContent.isBlank("\u{202E}"))
        XCTAssertFalse(DeliveredContent.isBlank("\u{85}"))
        XCTAssertEqual(DeliveredContent.onScreen(link), link)
    }

    func testLongTextIsCutWithoutSplittingACharacter() {
        XCTAssertEqual(DeliveredContent.shown("abc", max: 3).part, "abc")
        XCTAssertFalse(DeliveredContent.shown("abc", max: 3).cut)
        XCTAssertEqual(DeliveredContent.shown("abcd", max: 3).part, "abc")
        XCTAssertTrue(DeliveredContent.shown("abcd", max: 3).cut)
        // U+1F600 vaut deux unités UTF-16 : il ne tient pas dans la dernière.
        XCTAssertEqual(DeliveredContent.shown("ab\u{1F600}", max: 3).part, "ab")
        let long = String(repeating: "a", count: 10_000)
        XCTAssertEqual(DeliveredContent.shown(long).part.utf16.count, 8_192)
        XCTAssertTrue(DeliveredContent.needsScroll(long))
        XCTAssertTrue(DeliveredContent.needsScroll(String(repeating: "a\r\n", count: 11)))
        XCTAssertFalse(DeliveredContent.needsScroll("Bonjour,\nà demain.\n"))
    }

    // MARK: - gestes

    func testEachTapAsksForOneEffect() throws {
        // Le texte copié et partagé est le texte reçu, jamais son rendu.
        let text = Delivered.text(text: "a\u{202E}b", display: "a\u{FFFD}b")
        let core: DeliveredContent.Core = { _, _ in self.linkJSON }
        XCTAssertEqual(DeliveredTap.effect(of: .copyText, on: text, core: core), .copy("a\u{202E}b"))
        XCTAssertEqual(DeliveredTap.effect(of: .shareText, on: text, core: core), .share("a\u{202E}b"))
        XCTAssertEqual(DeliveredTap.effect(of: .copyLink, on: link, core: core), .copy("https://example.com/page?q=1#haut"))
        let url = try XCTUnwrap(URL(string: "https://example.com/page?q=1#haut"))
        XCTAssertEqual(DeliveredTap.effect(of: .openLink, on: link, core: core), .open(url))
        // Bouton qui ne correspond pas au contenu : rien.
        XCTAssertEqual(DeliveredTap.effect(of: .openLink, on: text, core: core), .nothing)
        XCTAssertEqual(DeliveredTap.effect(of: .copyText, on: link, core: core), .nothing)
        XCTAssertEqual(DeliveredTap.effect(of: .openLink, on: .file, core: core), .nothing)
    }

    func testOnlyTheAddressGivenBackByTheCoreIsOpened() {
        func effect(_ shown: Delivered, _ answer: String?) -> DeliveredEffect {
            DeliveredTap.effect(of: .openLink, on: shown, core: { _, _ in answer })
        }
        XCTAssertEqual(effect(link, nil), .refused)
        XCTAssertEqual(effect(link, textJSON), .refused)
        XCTAssertEqual(effect(.link(url: "https://example.com/autre", host: "example.com"), linkJSON), .refused)
        XCTAssertEqual(effect(.link(url: "https://example.com/page?q=1#haut", host: "autre.example"), linkJSON), .refused)
    }

    func testOnlyHttpAndHttpsReachTheSystem() {
        XCTAssertNotNil(DeliveredContent.systemURL("http://[2001:db8::1]:8080/chemin"))
        XCTAssertNotNil(DeliveredContent.systemURL("https://example.com/a%20b?c=d&e=%C3%A9#f"))
        for refused in ["", "javascript:alert(1)", "file:///etc/hosts", "tel:123", "vorqalux://x", "https://example.com/a b"] {
            XCTAssertNil(DeliveredContent.systemURL(refused), refused)
        }
    }

    // MARK: - vraie bibliothèque

    func testHeadBytesMatchTheHeader() {
        XCTAssertEqual(VQ.deliveredHeadBytes, Int(VQRX_DELIVERED_HEAD_BYTES))
    }

    private func classify(_ name: String, _ bytes: Data) -> Delivered? {
        RxSession.classifyDelivered(name: name, bytes: bytes).map(DeliveredContent.parse)
    }

    func testLinkedLibraryClassifies() {
        XCTAssertEqual(classify("lien.txt", Data(" HTTPS://WWW.ExampIe.com/Page\n".utf8)),
                       .link(url: "https://WWW.ExampIe.com/Page", host: "www.exampie.com"))
        XCTAssertEqual(classify("note.txt", Data("a\u{202E}b".utf8)), .text(text: "a\u{202E}b", display: "a\u{FFFD}b"))
        XCTAssertEqual(classify("vide.txt", Data()), .text(text: "", display: ""))
        XCTAssertEqual(classify("zero.txt", Data([0x61, 0x00, 0x62])), .text(text: "a\u{0}b", display: "a\u{FFFD}b"))
        XCTAssertEqual(classify("script.txt", Data("javascript:alert(1)".utf8)),
                       .text(text: "javascript:alert(1)", display: "javascript:alert(1)"))
        XCTAssertEqual(classify("photo.jpg", Data("https://example.com/".utf8)), .file)
        XCTAssertEqual(classify("octets.txt", Data([0xFF, 0xFE, 0x00])), .file)
        XCTAssertEqual(classify("long.txt", Data(repeating: 0x61, count: 65_537)), .file)
    }

    func testLinkedLibraryRechecksTheShownAddress() throws {
        let shown = try XCTUnwrap(classify("lien.txt", Data("https://Example.com/A?b=c".utf8)))
        let url = try XCTUnwrap(URL(string: "https://Example.com/A?b=c"))
        XCTAssertEqual(DeliveredTap.effect(of: .openLink, on: shown, core: RxSession.classifyDelivered(name:bytes:)), .open(url))
        XCTAssertEqual(DeliveredTap.effect(of: .openLink, on: .link(url: "javascript:alert(1)", host: "x"),
                                           core: RxSession.classifyDelivered(name:bytes:)), .refused)
    }
}
