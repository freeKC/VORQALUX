import SwiftUI

/// Accueil, mêmes éléments et mêmes couleurs que l'application Android (HomeScreen, HomeActivity.kt) :
/// logo, deux gros boutons, « Envoyer » (bleu) et « Recevoir » (violet), une phrase sous chacun,
/// « À propos ».
struct HomeView: View {
    private enum Route: String, Identifiable {
        case send, receive
        var id: String { rawValue }
    }

    @State private var route: Route?
    @State private var showAbout = false

    var body: some View {
        ZStack {
            Brand.deepSpace.ignoresSafeArea()
            ScrollView {
                VStack(spacing: 16) {
                    Spacer(minLength: 24)
                    // Resources/Assets.xcassets/Logo.imageset, tiré de AppIcon/logo-accueil.svg.
                    Image(decorative: "Logo")
                        .resizable()
                        .frame(width: 96, height: 96)
                        .background(Brand.card)
                        .cornerRadius(24)
                    Text("VORQALUX")
                        .font(.system(size: 36, weight: .bold))
                        .foregroundColor(Brand.lightSurface)
                    Text(L10n.tr("home.sentence"))
                        .font(.callout.weight(.medium))
                        .foregroundColor(Brand.photonBlue)
                        .multilineTextAlignment(.center)
                        .padding(.bottom, 32)
                    PrimaryButton(title: L10n.tr("common.send"), tall: 72) { route = .send }
                    Text(L10n.tr("home.send_line"))
                        .font(.subheadline)
                        .foregroundColor(Brand.mutedDark)
                        .multilineTextAlignment(.center)
                    PrimaryButton(title: L10n.tr("common.receive"), tall: 72, fill: Brand.spectrum) { route = .receive }
                        .padding(.top, 24)
                    Text(L10n.tr("home.receive_line"))
                        .font(.subheadline)
                        .foregroundColor(Brand.mutedDark)
                        .multilineTextAlignment(.center)
                    Button(L10n.tr("common.about")) { showAbout = true }
                        .font(.footnote)
                        .foregroundColor(Brand.mutedDark)
                        .padding(.top, 40)
                }
                .padding(24)
            }
        }
        .fullScreenCover(item: $route) { r in
            switch r {
            case .send: SendView { route = nil }
            case .receive: ReceiveView { route = nil }
            }
        }
        .sheet(isPresented: $showAbout) { AboutView() }
    }
}

/// Accord donné à l'avertissement d'écran clignotant (seul réglage gardé, UserDefaults).
enum FlickerConsent {
    private static let key = "vq.flicker_consent"

    static var given: Bool {
        get { UserDefaults.standard.bool(forKey: key) }
        set { UserDefaults.standard.set(newValue, forKey: key) }
    }
}

struct AboutView: View {
    @Environment(\.dismiss) private var dismiss
    @State private var consent = FlickerConsent.given
    @State private var showDetails = false

    private var version: String {
        (Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String) ?? "-"
    }

    var body: some View {
        ZStack {
            Brand.deepSpace.ignoresSafeArea()
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    HStack {
                        Button("‹ " + L10n.tr("common.back")) { dismiss() }
                        Spacer()
                    }
                    Text(L10n.tr("common.about")).font(.title2.bold())
                    Text(L10n.tr("about.version", version))
                    Text(L10n.tr("about.offline")).foregroundColor(Brand.mutedDark)
                    Text(L10n.tr("about.credit"))
                        .foregroundColor(Brand.mutedDark)
                        .textSelection(.enabled)
                    VStack(alignment: .leading, spacing: 10) {
                        Text(L10n.tr("about.flicker_title")).font(.headline).foregroundColor(Brand.photonBlue)
                        Text(L10n.tr(consent ? "about.consent_given" : "about.consent_none"))
                            .font(.footnote)
                            .foregroundColor(Brand.mutedDark)
                        if consent {
                            Button(L10n.tr("about.withdraw")) {
                                FlickerConsent.given = false
                                consent = false
                            }
                        }
                    }
                    .padding(16)
                    .background(Brand.card)
                    .cornerRadius(12)
                    Button(L10n.tr("common.details")) { showDetails.toggle() }
                        .font(.footnote)
                        .foregroundColor(Brand.mutedDark)
                    if showDetails {
                        ForEach(Array(EngineInfo.lines().enumerated()), id: \.offset) { _, line in
                            Text(line).font(.system(.caption2, design: .monospaced)).foregroundColor(Brand.mutedDark)
                        }
                        .textSelection(.enabled)
                    }
                }
                .padding(24)
            }
        }
        .foregroundColor(Brand.lightSurface)
    }
}
