import Foundation

/// Sens d'un fichier reçu, complet et VÉRIFIÉ (ADR 0019) : fichier ordinaire, petit texte ou lien.
/// Valeur rendue par le cœur (`vqrx_classify_delivered`) : l'application n'a aucune règle de
/// reconnaissance à elle.
enum Delivered: Equatable {
    /// Fichier ordinaire : écran de fin habituel.
    case file
    /// `text` : texte reçu, copié ou partagé tel quel, jamais montré. `display` : rendu du cœur à
    /// MONTRER (caractères invisibles et de sens d'écriture rendus visibles).
    case text(text: String, display: String)
    /// `url` : adresse rendue par le cœur, montrée en entier puis ouverte sur un geste seulement.
    /// `host` : site, en minuscules, montré seul sur sa ligne.
    case link(url: String, host: String)
}

/// Lecture de la réponse du cœur, règles d'ÉCRAN et garde de l'ouverture d'un lien (port de
/// DeliveredContent.kt). Logique pure : ni SwiftUI, ni UIKit, ni appel C.
enum DeliveredContent {
    /// Le cœur : nom assaini et octets du début du fichier, réponse JSON (nil : appel refusé).
    /// `RxSession.classifyDelivered` dans l'application, une fonction de substitution dans les essais.
    typealias Core = (String, Data) -> String?

    /// Schéma de la réponse (vorqalux.h, l. 334 à 344).
    static let schema = "vorqalux-delivered-1"
    /// Nom donné au cœur pour revalider une adresse (vorqalux.h, l. 351 et 352 : nom en .txt).
    static let recheckName = "lien.txt"
    /// Au plus 8 192 unités UTF-16 du rendu sont montrées ; « Copier » et « Partager » portent
    /// toujours le texte entier (ADR 0019, réalisation Android).
    static let displayMax = 8_192
    /// Les boutons sont inactifs une demi-seconde à l'apparition de l'écran : un petit texte finit
    /// aussitôt après l'accord, un second appui destiné à « Recevoir » ne doit rien copier ni
    /// ouvrir (même délai que l'application Windows).
    static let armDelayS = 0.5
    /// « Copié » reste affiché 2 s ; un même lien ne se rouvre pas avant 1 s (comme sous Windows).
    static let copiedS = 2.0
    static let reopenS = 1.0

    // MARK: - réponse du cœur

    /// Tout ce qui n'est pas un texte ou un lien complet et du bon schéma vaut `.file`.
    static func parse(_ json: String) -> Delivered {
        guard let data = json.data(using: .utf8),
              let root = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
              root["schema"] as? String == schema,
              let kind = root["kind"] as? String else { return .file }
        if kind == "text", let text = root["text"] as? String, let display = root["display"] as? String {
            return .text(text: text, display: display)
        }
        if kind == "link", let url = root["url"] as? String, let host = root["host"] as? String,
           !url.isEmpty, !host.isEmpty {
            return .link(url: url, host: host)
        }
        return .file
    }

    /// Début du fichier `url` : au plus `max` octets (tout le fichier s'il est plus court).
    static func readHead(of url: URL, max: Int = VQ.deliveredHeadBytes) throws -> Data {
        let handle = try FileHandle(forReadingFrom: url)
        defer { try? handle.close() }
        var head = Data()
        while head.count < max {
            let part = try handle.read(upToCount: max - head.count) ?? Data()
            if part.isEmpty { break }
            head.append(part)
        }
        return head
    }

    /// Contenu de l'écran de fin. Texte ou lien SEULEMENT si le SHA-256 relu est celui du manifeste
    /// (`passed`) et si le fichier publié est connu ; sinon `.file`, sans lire le fichier ni appeler
    /// le cœur. Le nom du fichier publié EST le nom assaini (crates/rx/src/session.rs :
    /// `final_dir.join(&safe_name)`). BLOQUANTE (lecture) : hors du fil principal.
    static func forFinal(passed: Bool, path: String?, core: Core) -> Delivered {
        guard passed, let path else { return .file }
        let url = URL(fileURLWithPath: path)
        guard let head = try? readHead(of: url),
              let json = core(url.lastPathComponent, head) else { return .file }
        return onScreen(parse(json))
    }

    // MARK: - règles d'écran

    /// Un texte vide ou fait de blancs n'a rien à montrer : il est présenté comme un fichier.
    static func onScreen(_ delivered: Delivered) -> Delivered {
        if case let .text(text: text, display: _) = delivered, isBlank(text) { return .file }
        return delivered
    }

    /// Blancs : catégories Unicode Zs, Zl et Zp, U+0009 à U+000D, U+001C à U+001F, et les trois
    /// caractères de format que le rendu garde (U+200C, U+200D, U+00AD).
    static func isBlank(_ text: String) -> Bool {
        text.unicodeScalars.allSatisfy(isBlankScalar)
    }

    private static func isBlankScalar(_ scalar: Unicode.Scalar) -> Bool {
        switch scalar.value {
        case 0x09...0x0D, 0x1C...0x1F, 0x200C, 0x200D, 0xAD: return true
        default: break
        }
        switch scalar.properties.generalCategory {
        case .spaceSeparator, .lineSeparator, .paragraphSeparator: return true
        default: return false
        }
    }

    /// Partie MONTRÉE d'un rendu : au plus `max` unités UTF-16, sans couper un caractère ; `cut`
    /// vrai si le texte a été coupé.
    static func shown(_ display: String, max: Int = DeliveredContent.displayMax) -> (part: String, cut: Bool) {
        var units = 0
        var part = ""
        for scalar in display.unicodeScalars {
            units += scalar.value > 0xFFFF ? 2 : 1
            if units > max { return (part, true) }
            part.unicodeScalars.append(scalar)
        }
        return (display, false)
    }

    /// Le texte montré est assez long pour défiler dans un cadre : les boutons restent proches.
    static func needsScroll(_ part: String) -> Bool {
        part.utf16.count > 400 || part.unicodeScalars.filter { $0 == "\n" }.count > 10
    }

    // MARK: - ouverture d'un lien

    /// Garde du geste « Ouvrir le lien », appelée DANS le geste (vorqalux.h, l. 351 et 352) :
    /// l'adresse montrée repasse par le cœur ; elle n'est rendue que si le cœur y voit un lien et
    /// si l'adresse et le site qu'il rend sont, à l'octet, ceux qui sont montrés. nil : rien à ouvrir.
    static func recheckedURL(url: String, host: String, core: Core) -> URL? {
        guard let json = core(recheckName, Data(url.utf8)),
              case let .link(url: againURL, host: againHost) = parse(json),
              againURL.utf8.elementsEqual(url.utf8),
              againHost.utf8.elementsEqual(host.utf8) else { return nil }
        return systemURL(againURL)
    }

    /// Garde de frontière : http ou https seulement, et une adresse que le système garde telle
    /// quelle (Foundation peut réécrire une adresse qu'elle juge mal formée : elle est refusée).
    static func systemURL(_ address: String) -> URL? {
        guard address.hasPrefix("http://") || address.hasPrefix("https://"),
              let url = URL(string: address), url.absoluteString == address else { return nil }
        return url
    }
}

/// Bouton de l'écran de fin d'un texte ou d'un lien.
enum DeliveredAction: Equatable {
    case copyText, shareText, openLink, copyLink
}

/// Ce qu'un geste demande au système : au plus UN effet, exécuté par DeliveredGestures.
enum DeliveredEffect: Equatable {
    case nothing
    case copy(String)
    case share(String)
    case open(URL)
    /// Adresse refusée à la revalidation : rien n'est ouvert, un message le dit.
    case refused
}

enum DeliveredTap {
    /// Effet du geste `action` sur le contenu montré : le texte reçu tel quel (jamais son rendu),
    /// l'adresse du cœur, ou l'adresse revalidée. À n'appeler que dans l'action d'un bouton.
    static func effect(of action: DeliveredAction, on delivered: Delivered, core: DeliveredContent.Core) -> DeliveredEffect {
        switch (action, delivered) {
        case let (.copyText, .text(text: text, display: _)):
            return .copy(text)
        case let (.shareText, .text(text: text, display: _)):
            return .share(text)
        case let (.copyLink, .link(url: url, host: _)):
            return .copy(url)
        case let (.openLink, .link(url: url, host: host)):
            guard let checked = DeliveredContent.recheckedURL(url: url, host: host, core: core) else { return .refused }
            return .open(checked)
        default:
            return .nothing
        }
    }
}
