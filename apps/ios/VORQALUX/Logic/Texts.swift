import Foundation

/// Textes de l'interface (Localizable.strings, français et anglais). Mêmes libellés que
/// l'application Android en français (apps/android/.../start/PlainText.kt) ; aucun terme
/// technique hors de « Détails ».
enum L10n {
    /// Paquet des chaînes (les tests en choisissent un par langue).
    static var bundle: Bundle = .main

    static func tr(_ key: String) -> String {
        NSLocalizedString(key, tableName: nil, bundle: bundle, value: key, comment: "")
    }

    static func tr(_ key: String, _ args: CVarArg...) -> String {
        String(format: tr(key), locale: locale, arguments: args)
    }

    /// Langue de l'interface, pour les nombres et les unités. Les textes suivent celle que le système
    /// retient : la première langue du téléphone qui est le français ou l'anglais, sinon la région de
    /// développement (Info.plist, CFBundleDevelopmentRegion : anglais, comme sur Android).
    static var language: Lang { pick(bundle.preferredLocalizations.first) }

    /// Français si le système a retenu le français ; anglais sinon.
    static func pick(_ localization: String?) -> Lang {
        localization?.hasPrefix("fr") == true ? .fr : .en
    }

    static var locale: Locale { Locale(identifier: language == .en ? "en" : "fr") }
}

enum Lang: Equatable {
    case fr, en
}

/// Mise en forme des grandeurs affichées (unités binaires, comme sur Android : 1 Kio = 1024 o).
enum Format {
    /// « 512 o », « 1,50 Kio », « 12,3 Mio » ; en anglais « 512 B », « 1.50 KiB », « 12.3 MiB ».
    static func bytes(_ n: Int64, lang: Lang = L10n.language) -> String {
        let units = lang == .en ? ["KiB", "MiB", "GiB", "TiB", "PiB"] : ["Kio", "Mio", "Gio", "Tio", "Pio"]
        if abs(Double(n)) < 1024 { return lang == .en ? "\(n) B" : "\(n) o" }
        var v = Double(n) / 1024
        var i = 0
        while abs(v) >= 1024, i < units.count - 1 {
            v /= 1024
            i += 1
        }
        let digits = abs(v) >= 100 ? 0 : (abs(v) >= 10 ? 1 : 2)
        var text = String(format: "%.\(digits)f", locale: Locale(identifier: "en_US_POSIX"), v)
        if lang == .fr { text = text.replacingOccurrences(of: ".", with: ",") }
        return "\(text) \(units[i])"
    }

    static func bytes(_ n: UInt64, lang: Lang = L10n.language) -> String {
        bytes(Int64(clamping: n), lang: lang)
    }

    /// Pourcentage entier : « 42 % » (français), « 42% » (anglais).
    static func percent(_ p: Int, lang: Lang = L10n.language) -> String {
        lang == .en ? "\(p)%" : "\(p) %"
    }

    /// Durée pour l'estimation d'un envoi : « 40 s », « 3 min », « 1 h 05 min ».
    static func duration(seconds: Int64) -> String {
        let s = max(seconds, 1)
        if s < 60 { return "\(s) s" }
        if s < 3600 { return "\(s / 60) min" }
        return "\(s / 3600) h " + String(format: "%02d", Int((s % 3600) / 60)) + " min"
    }
}

/// Phrases composées (mêmes règles que PlainText.kt).
enum Phrases {
    /// « Moins d'une minute restante », « Environ 1 min restante », « Environ 3 min restantes »,
    /// « Environ 1 h 05 min restantes ».
    static func remaining(seconds: Int64) -> String {
        let s = max(seconds, 0)
        if s < 60 { return L10n.tr("remaining.less_than_minute") }
        if s < 90 { return L10n.tr("remaining.one_minute") }
        if s < 3600 { return L10n.tr("remaining.minutes", Int((s + 30) / 60)) }
        let m = (s + 30) / 60
        return L10n.tr("remaining.hours", Int(m / 60), String(format: "%02d", Int(m % 60)))
    }

    /// « Durée estimée : au moins 40 s ».
    static func estimated(seconds: Int64) -> String {
        L10n.tr("send.estimated", Format.duration(seconds: seconds))
    }

    /// « photo.jpg, 1,90 Mio ».
    static func file(_ name: String, size: UInt64) -> String {
        L10n.tr("receive.file", name, Format.bytes(size))
    }
}
