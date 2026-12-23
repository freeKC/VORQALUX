import SwiftUI
import UIKit

/// Parcours « Recevoir » : la caméra s'ouvre tout de suite (autorisation demandée la première
/// fois). Chaque fichier annoncé est proposé : « Recevoir ce fichier ? », nom et taille,
/// « Recevoir » ou « Refuser » ; rien ne commence avant « Recevoir ». Puis recherche, réception
/// avec pourcentage, fichier reçu enregistré dans l'app Fichiers et « Ouvrir avec », ou texte ou
/// lien reçu montré comme tel (DeliveredBody).
struct ReceiveView: View {
    let onExit: () -> Void

    @StateObject private var model = ReceiveModel()
    @Environment(\.scenePhase) private var scenePhase
    @State private var showDetails = false
    @State private var shared: SharedItem?

    /// Ce que montre la feuille de partage : le fichier enregistré, ou le texte reçu tel quel.
    enum SharedItem {
        case file(URL), text(String)

        var items: [Any] {
            switch self {
            case let .file(url): return [url]
            case let .text(text): return [text]
            }
        }
    }

    var body: some View {
        ZStack {
            Brand.deepSpace.ignoresSafeArea()
            content
        }
        .foregroundColor(Brand.lightSurface)
        .onAppear {
            UIApplication.shared.isIdleTimerDisabled = true
            model.appear()
        }
        .onDisappear { UIApplication.shared.isIdleTimerDisabled = false }
        .onChange(of: scenePhase) { phase in
            model.setForeground(phase != .background)
        }
        .alert(L10n.tr("receive.ask_space_title"), isPresented: spaceAlert) {
            if let q = model.question {
                Button(L10n.tr("common.retry")) { model.closeSpaceQuestion(q.offer.id, retry: true, onExit: onExit) }
                Button(L10n.tr("common.cancel"), role: .cancel) { model.closeSpaceQuestion(q.offer.id, retry: false, onExit: onExit) }
            }
        } message: {
            if let q = model.question {
                Text(L10n.tr("receive.ask_space", q.offer.name, Format.bytes(q.offer.fileSize),
                             Format.bytes(ReceiveConsent.neededBytes(q.offer.fileSize)), Format.bytes(max(q.freeBytes, 0))))
            }
        }
        .sheet(isPresented: Binding(get: { shared != nil }, set: { if !$0 { shared = nil } })) {
            if let shared { ShareSheet(items: shared.items) }
        }
    }

    private var spaceAlert: Binding<Bool> {
        Binding(get: { model.question?.decision == .askSpace && model.phase == .capture }, set: { _ in })
    }

    private func leave() {
        model.leave(onExit: onExit)
    }

    @ViewBuilder
    private var content: some View {
        let stage = model.stage
        switch stage {
        case .cameraNeeded, .cameraRefused, .noCamera:
            MessagePage {
                Text(L10n.tr(stage == .cameraNeeded ? "receive.camera_needed"
                             : (stage == .cameraRefused ? "receive.camera_refused" : "receive.no_camera")))
                    .font(.title3)
                    .multilineTextAlignment(.center)
                if stage == .cameraNeeded {
                    PrimaryButton(title: L10n.tr("receive.allow_camera")) { model.allowCamera() }
                }
                if stage == .cameraRefused {
                    PrimaryButton(title: L10n.tr("receive.open_settings")) { model.openSettings() }
                }
                SecondaryButton(title: L10n.tr("common.cancel")) { leave() }
            }
        case .received, .notVerified:
            donePage(stage)
        case .failed where model.phase == .setup:
            MessagePage {
                Text(L10n.tr("receive.failed")).font(.title3).multilineTextAlignment(.center)
                PrimaryButton(title: L10n.tr("common.retry")) { model.retry() }
                SecondaryButton(title: L10n.tr("common.cancel")) { leave() }
                detailsBlock
            }
        default:
            cameraLayout(stage)
        }
    }

    // MARK: - caméra et panneau

    private func cameraLayout(_ stage: SimpleRxStage) -> some View {
        GeometryReader { geo in
            VStack(spacing: 0) {
                viewfinder(stage)
                    .frame(height: geo.size.height * 0.62)
                    .clipped()
                ScrollView {
                    statusPanel(stage)
                        .padding(16)
                }
                .frame(maxWidth: .infinity)
                .background(Brand.deepSpace)
            }
        }
    }

    private func viewfinder(_ stage: SimpleRxStage) -> some View {
        ZStack(alignment: .bottom) {
            Color.black
            if model.phase == .capture {
                CameraPreview(session: model.camera.session, captureSize: model.captureSize)
            } else {
                ProgressView().tint(Brand.photonBlue)
            }
            if stage == .searching || stage == .receiving || stage == .opening {
                Text(L10n.tr("receive.aim"))
                    .font(.headline)
                    .foregroundColor(.white)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 6)
                    .background(Color.black.opacity(0.65))
                    .cornerRadius(8)
                    .padding(.bottom, 24)
            }
        }
    }

    private func title(_ stage: SimpleRxStage) -> String {
        if model.exiting { return L10n.tr("receive.closing") }
        switch stage {
        case .opening: return L10n.tr("receive.opening")
        case .searching: return L10n.tr("receive.searching")
        case .question:
            return L10n.tr(model.question?.decision == .askSpace ? "receive.ask_space_title" : "receive.ask_title")
        case .verifying: return L10n.tr("receive.verifying")
        default: return L10n.tr("receive.receiving")
        }
    }

    @ViewBuilder
    private func statusPanel(_ stage: SimpleRxStage) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(title(stage)).font(.title2.bold())
            if let q = model.question, stage == .question, q.decision == .ask, !model.exiting {
                Text(Phrases.file(q.offer.name, size: q.offer.fileSize))
                    .font(.headline)
                    .lineLimit(3)
                if q.offer.fileSize > ReceiveConsent.largeBytes {
                    Text(L10n.tr("receive.ask_large")).font(.subheadline).foregroundColor(Brand.mutedDark)
                }
                PrimaryButton(title: L10n.tr("common.receive")) { model.acceptAnnounced(q.offer.id) }
                SecondaryButton(title: L10n.tr("receive.refuse")) { model.refuseAnnounced(q.offer.id) }
            } else if let f = model.shownFile,
                      [SimpleRxStage.receiving, .verifying, .cameraError, .storageLow].contains(stage) {
                Text(Phrases.file(f.name, size: f.fileSize)).lineLimit(2)
                let pct = stage == .verifying ? 99 : (model.meter?.percent ?? 0)
                ProgressView(value: Double(pct), total: 100).tint(Brand.verified)
                Text(Format.percent(pct)).font(.title2).foregroundColor(Brand.verifiedText)
                if stage == .receiving, let s = model.meter?.remainingSeconds {
                    Text(Phrases.remaining(seconds: s)).foregroundColor(Brand.mutedDark)
                }
                if model.resumed {
                    Text(L10n.tr("receive.resumed")).font(.subheadline).foregroundColor(Brand.verifiedText)
                }
            }
            switch stage {
            case .searching:
                if !model.refused.isEmpty {
                    Text(L10n.tr("receive.refused_line")).font(.subheadline).foregroundColor(Brand.mutedDark)
                }
                TimelineView(.periodic(from: Date(), by: 1)) { context in
                    if !model.refusedSeen, let since = model.searchingSince,
                       context.date.timeIntervalSince(since) * 1000 > Double(SimpleReceive.searchHintMs) {
                        Text(L10n.tr("receive.search_hint")).font(.subheadline).foregroundColor(Brand.warning)
                    }
                }
            case .receiving:
                if model.meter?.signal == .lost {
                    Text(L10n.tr("receive.signal_lost")).font(.headline).foregroundColor(Brand.warning)
                } else if model.meter?.signal == .far {
                    Text(L10n.tr("receive.get_closer")).font(.headline).foregroundColor(Brand.warning)
                }
            case .cameraError:
                Text(L10n.tr("receive.camera_busy")).font(.subheadline).foregroundColor(Brand.error)
                PrimaryButton(title: L10n.tr("common.retry")) { model.retry() }
            case .storageLow:
                Text(L10n.tr("receive.storage_low")).font(.subheadline).foregroundColor(Brand.error)
                PrimaryButton(title: L10n.tr("common.retry")) { model.retry() }
            case .failed:
                Text(L10n.tr("receive.failed")).font(.subheadline).foregroundColor(Brand.error)
                PrimaryButton(title: L10n.tr("common.retry")) { model.retry() }
            default:
                EmptyView()
            }
            // « Annuler » toujours visible (la partie déjà reçue est gardée pour une reprise).
            SecondaryButton(title: L10n.tr("common.cancel")) { leave() }
                .disabled(model.exiting)
            detailsBlock
        }
    }

    // MARK: - fin

    private func donePage(_ stage: SimpleRxStage) -> some View {
        MessagePage {
            if stage == .received, model.delivered != .file {
                DeliveredBody(delivered: model.delivered) { shared = .text($0) }
                deliveredSaveLine
            } else if stage == .received {
                Text(L10n.tr("receive.received")).font(.largeTitle.bold()).foregroundColor(Brand.verifiedText)
                switch model.save {
                case let .saved(f):
                    Text(L10n.tr("receive.saved")).font(.headline).foregroundColor(Brand.verifiedText)
                        .multilineTextAlignment(.center)
                    Text(Phrases.file(f.name, size: f.size)).font(.headline).multilineTextAlignment(.center)
                    if f.name != f.wanted {
                        Text(L10n.tr("receive.renamed", f.name)).font(.subheadline).foregroundColor(Brand.mutedDark)
                            .multilineTextAlignment(.center)
                    }
                    PrimaryButton(title: L10n.tr("receive.open_with")) { shared = .file(f.url) }
                case .mismatch:
                    Text(L10n.tr("receive.saved_bad")).foregroundColor(Brand.error).multilineTextAlignment(.center)
                    PrimaryButton(title: L10n.tr("common.retry")) { model.retrySave() }
                case .failed:
                    Text(L10n.tr("receive.save_failed")).foregroundColor(Brand.error).multilineTextAlignment(.center)
                    PrimaryButton(title: L10n.tr("common.retry")) { model.retrySave() }
                case .idle, .saving:
                    Text(L10n.tr("receive.received_ok")).foregroundColor(Brand.mutedDark).multilineTextAlignment(.center)
                    Text(L10n.tr("receive.saving")).foregroundColor(Brand.mutedDark)
                    ProgressView().tint(Brand.photonBlue)
                }
            } else {
                Text(L10n.tr("receive.not_verified")).font(.title3).foregroundColor(Brand.error)
                    .multilineTextAlignment(.center)
                PrimaryButton(title: L10n.tr("common.retry")) { model.retry() }
            }
            SecondaryButton(title: L10n.tr("common.finish")) { leave() }
                .disabled(model.exiting)
            detailsBlock
        }
    }

    /// Texte ou lien : le fichier est enregistré comme d'habitude, une ligne le dit (ADR 0019, Q2).
    @ViewBuilder
    private var deliveredSaveLine: some View {
        switch model.save {
        case let .saved(f):
            Text(L10n.tr("receive.also_saved", f.name)).font(.subheadline).foregroundColor(Brand.mutedDark)
                .multilineTextAlignment(.center)
        case .mismatch:
            Text(L10n.tr("receive.saved_bad")).foregroundColor(Brand.error).multilineTextAlignment(.center)
            SecondaryButton(title: L10n.tr("common.retry")) { model.retrySave() }
        case .failed:
            Text(L10n.tr("receive.save_failed")).foregroundColor(Brand.error).multilineTextAlignment(.center)
            SecondaryButton(title: L10n.tr("common.retry")) { model.retrySave() }
        case .idle, .saving:
            Text(L10n.tr("receive.saving")).font(.subheadline).foregroundColor(Brand.mutedDark)
        }
    }

    @ViewBuilder
    private var detailsBlock: some View {
        Button(L10n.tr("common.details")) { showDetails.toggle() }
            .font(.footnote)
            .foregroundColor(Brand.mutedDark)
        if showDetails {
            VStack(alignment: .leading, spacing: 4) {
                ForEach(Array(model.details.enumerated()), id: \.offset) { _, line in
                    Text(line).font(.system(.caption2, design: .monospaced)).foregroundColor(Brand.mutedDark)
                }
            }
            .textSelection(.enabled)
        }
    }
}

/// Page de message centrée, titre « Recevoir ».
struct MessagePage<Content: View>: View {
    @ViewBuilder let content: () -> Content

    var body: some View {
        ScrollView {
            VStack(spacing: 16) {
                Spacer(minLength: 24)
                Text(L10n.tr("common.receive")).font(.title2).foregroundColor(Brand.photonBlue)
                content()
            }
            .frame(maxWidth: .infinity)
            .padding(24)
        }
    }
}

/// Feuille de partage du système (« Ouvrir avec »). « Enregistrer l'image » est retiré : il
/// demanderait l'accès à Photos (NSPhotoLibraryAddUsageDescription) ; le fichier est déjà dans
/// l'app Fichiers, d'où la personne peut l'ajouter à Photos si elle le veut.
struct ShareSheet: UIViewControllerRepresentable {
    let items: [Any]

    func makeUIViewController(context: Context) -> UIActivityViewController {
        let vc = UIActivityViewController(activityItems: items, applicationActivities: nil)
        vc.excludedActivityTypes = [.saveToCameraRoll]
        return vc
    }

    func updateUIViewController(_ uiViewController: UIActivityViewController, context: Context) {}
}
