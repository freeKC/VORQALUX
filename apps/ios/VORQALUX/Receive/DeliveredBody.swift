import SwiftUI
import UIKit

/// Gestes de l'écran de fin d'un texte ou d'un lien. SEUL endroit qui touche au presse-papiers et
/// ouvre une adresse ; `perform` n'est appelée que dans l'action d'un bouton de DeliveredBody.
/// Fil principal seulement.
final class DeliveredGestures: ObservableObject {
    /// Boutons actifs (DeliveredContent.armDelayS après l'apparition de l'écran).
    @Published private(set) var armed = false
    /// La copie vient d'être faite : le bouton le dit.
    @Published private(set) var copied = false
    /// Un lien vient d'être ouvert : le bouton attend DeliveredContent.reopenS.
    @Published private(set) var opening = false
    /// Clé du message d'échec du dernier geste.
    @Published private(set) var problemKey: String?
    private var copies = 0

    /// Écran apparu.
    func appeared() {
        DispatchQueue.main.asyncAfter(deadline: .now() + DeliveredContent.armDelayS) { self.armed = true }
    }

    /// Le geste `action` sur `delivered` ; `share` montre la feuille de partage du système.
    func perform(_ action: DeliveredAction, on delivered: Delivered, share: (String) -> Void) {
        problemKey = nil
        switch DeliveredTap.effect(of: action, on: delivered, core: RxSession.classifyDelivered(name:bytes:)) {
        case .nothing:
            break
        case let .copy(text):
            // iOS ne rend aucun échec de copie.
            UIPasteboard.general.string = text
            confirmCopy()
        case let .share(text):
            share(text)
        case let .open(url):
            openAddress(url)
        case .refused:
            tell("receive.link_refused")
        }
    }

    private func confirmCopy() {
        copies += 1
        let mine = copies
        copied = true
        UIAccessibility.post(notification: .announcement, argument: L10n.tr("common.copied"))
        DispatchQueue.main.asyncAfter(deadline: .now() + DeliveredContent.copiedS) {
            if mine == self.copies { self.copied = false }
        }
    }

    /// Navigateur ou application associée au site, choisis par le système.
    private func openAddress(_ url: URL) {
        opening = true
        DispatchQueue.main.asyncAfter(deadline: .now() + DeliveredContent.reopenS) { self.opening = false }
        UIApplication.shared.open(url, options: [:]) { opened in
            DispatchQueue.main.async {
                if !opened { self.tell("receive.link_open_none") }
            }
        }
    }

    private func tell(_ key: String) {
        problemKey = key
        UIAccessibility.post(notification: .announcement, argument: L10n.tr(key))
    }
}

/// Haut de l'écran de fin d'un texte ou d'un lien reçu (ADR 0019 § 2, port de DeliveredBody.kt) :
/// « Texte reçu » avec « Copier » et « Partager », ou « Lien reçu » avec le site seul sur sa ligne,
/// l'adresse entière, « Ouvrir le lien » et « Copier l'adresse ». Rien n'est ouvert, copié ni
/// partagé sans un appui ; aucun expéditeur n'est nommé ; aucun aperçu, aucune requête réseau.
/// `Text(verbatim:)` pour tout ce qui est reçu : ni Markdown, ni lien détecté.
struct DeliveredBody: View {
    let delivered: Delivered
    let onShare: (String) -> Void

    @StateObject private var gestures = DeliveredGestures()

    var body: some View {
        VStack(spacing: 16) {
            switch delivered {
            case let .text(text: _, display: display):
                textPanel(display)
            case let .link(url: url, host: host):
                linkPanel(url: url, host: host)
            case .file:
                EmptyView()
            }
            if let key = gestures.problemKey {
                Text(L10n.tr(key)).foregroundColor(Brand.error).multilineTextAlignment(.center)
            }
        }
        .onAppear { gestures.appeared() }
    }

    private func perform(_ action: DeliveredAction) {
        gestures.perform(action, on: delivered, share: onShare)
    }

    private func title(_ key: String) -> some View {
        Text(L10n.tr(key))
            .font(.largeTitle.bold())
            .foregroundColor(Brand.verifiedText)
            .multilineTextAlignment(.center)
            .accessibilityAddTraits(.isHeader)
    }

    private func note(_ key: String) -> some View {
        Text(L10n.tr(key)).font(.subheadline).foregroundColor(Brand.mutedDark).multilineTextAlignment(.center)
    }

    // MARK: - texte

    @ViewBuilder
    private func textPanel(_ display: String) -> some View {
        let shown = DeliveredContent.shown(display)
        title("receive.text_title")
        textFrame(shown.part)
        if shown.cut { note("receive.text_long") }
        PrimaryButton(title: L10n.tr(gestures.copied ? "common.copied" : "common.copy"),
                      fill: gestures.copied ? Brand.verifiedText : Brand.photonBlue) { perform(.copyText) }
            .disabled(!gestures.armed)
        SecondaryButton(title: L10n.tr("common.share")) { perform(.shareText) }
            .disabled(!gestures.armed)
    }

    /// Texte court montré en entier ; texte long dans un cadre défilant de hauteur fixe.
    @ViewBuilder
    private func textFrame(_ part: String) -> some View {
        if DeliveredContent.needsScroll(part) {
            ScrollView { receivedText(part) }
                .frame(height: 320)
                .background(Brand.card)
                .cornerRadius(12)
        } else {
            receivedText(part)
                .background(Brand.card)
                .cornerRadius(12)
        }
    }

    private func receivedText(_ part: String) -> some View {
        Text(verbatim: part)
            .font(.body)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(16)
    }

    // MARK: - lien

    @ViewBuilder
    private func linkPanel(url: String, host: String) -> some View {
        title("receive.link_title")
        note("receive.link_site")
        // Site seul sur sa ligne, en entier (jamais tronqué), en minuscules (rendu du cœur).
        Text(verbatim: host)
            .font(.title2.bold())
            .multilineTextAlignment(.center)
            .fixedSize(horizontal: false, vertical: true)
        note("receive.link_address")
        Text(verbatim: url)
            .font(.system(.body, design: .monospaced))
            .multilineTextAlignment(.center)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity)
            .padding(12)
            .background(Brand.card)
            .cornerRadius(12)
        note("receive.link_check")
        PrimaryButton(title: L10n.tr("receive.open_link")) { perform(.openLink) }
            .disabled(!gestures.armed || gestures.opening)
        SecondaryButton(title: L10n.tr(gestures.copied ? "common.copied" : "receive.copy_address")) { perform(.copyLink) }
            .disabled(!gestures.armed)
    }
}
