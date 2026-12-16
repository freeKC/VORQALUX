import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// Parcours « Envoyer » : choisir un fichier, préparation avec progression, avertissement de
/// scintillement validé UNE fois (« J'ai compris »), ensuite compte à rebours de 2 s ; émission
/// plein écran ; fin : « Émission arrêtée », l'émetteur ne sait jamais si le fichier est arrivé.
struct SendView: View {
    let onExit: () -> Void

    @StateObject private var model = SendModel()
    @Environment(\.scenePhase) private var scenePhase
    @State private var picking = false
    @State private var showDetails = false

    var body: some View {
        ZStack {
            Brand.deepSpace.ignoresSafeArea()
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    HStack {
                        Button("‹ " + L10n.tr("common.back")) { model.finish(onExit: onExit) }
                        Spacer()
                    }
                    Text(L10n.tr("common.send")).font(.title2.bold())
                    content
                }
                .padding(16)
            }
        }
        .foregroundColor(Brand.lightSurface)
        .sheet(isPresented: $picking) {
            DocumentPicker { url in
                picking = false
                if let url { model.picked(url) }
            }
            .ignoresSafeArea()
        }
        .fullScreenCover(isPresented: emitting) {
            if let tx = model.tx {
                EmitterScreen(tx: tx) { cause in model.emissionEnded(cause) }
                    .ignoresSafeArea()
                    .statusBarHidden(true)
                    .persistentSystemOverlays(.hidden)
            } else {
                Color.black.ignoresSafeArea()
                    .onAppear { model.emissionEnded(.failed) }
            }
        }
        .onChange(of: scenePhase) { phase in
            model.setActive(phase == .active)
        }
    }

    private var emitting: Binding<Bool> {
        Binding(get: { model.phase == .emitting }, set: { _ in })
    }

    @ViewBuilder
    private var content: some View {
        if model.unavailable {
            para(L10n.tr("send.unavailable"))
            SecondaryButton(title: L10n.tr("common.finish")) { model.finish(onExit: onExit) }
            details
        } else {
            switch model.phase {
            case .idle:
                para(L10n.tr("send.intro"))
                PrimaryButton(title: L10n.tr("common.choose_file"), tall: 64) { picking = true }
            case .preparing:
                Text(L10n.tr("common.preparing")).font(.title3.bold())
                if let name = model.fileName { para(name) }
                if let f = model.prepFraction {
                    ProgressView(value: f).tint(Brand.photonBlue)
                    Text(Format.percent(Int(f * 100))).foregroundColor(Brand.mutedDark)
                } else {
                    ProgressView().tint(Brand.photonBlue)
                }
                SecondaryButton(title: L10n.tr("common.cancel")) { model.cancelPreparation() }
            case .warning, .emitting:
                warning
            case .done, .failed:
                ending
            }
        }
    }

    @ViewBuilder
    private var warning: some View {
        switch model.step {
        case .safetyScreen:
            Text(L10n.tr("send.safety_title")).font(.title3.bold()).foregroundColor(Brand.warning)
            para(L10n.tr("send.safety_text"))
            para(L10n.tr("send.safety_how"))
            fileAndEstimate
            para(L10n.tr("send.instruction"))
            PrimaryButton(title: L10n.tr("common.i_understand")) { model.acceptWarning() }
            SecondaryButton(title: L10n.tr("common.cancel")) { model.decline() }
        case .countdown:
            Text(L10n.tr("send.flicker_soon")).font(.title3.bold()).foregroundColor(Brand.warning)
            if let c = model.countdown { Text(L10n.tr("send.countdown", c)).font(.title2) }
            fileAndEstimate
            para(L10n.tr("send.instruction"))
            SecondaryButton(title: L10n.tr("common.cancel")) { model.decline() }
        case .manual:
            Text(L10n.tr("send.flicker_soon")).font(.title3.bold()).foregroundColor(Brand.warning)
            para(L10n.tr("send.auto_stopped"))
            fileAndEstimate
            para(L10n.tr("send.instruction"))
            PrimaryButton(title: L10n.tr("common.start")) { model.startManually() }
            SecondaryButton(title: L10n.tr("common.cancel")) { model.decline() }
        }
    }

    @ViewBuilder
    private var fileAndEstimate: some View {
        if let name = model.fileName { Text(name).font(.headline) }
        if let s = model.estimateSeconds {
            Text(Phrases.estimated(seconds: s)).foregroundColor(Brand.mutedDark)
        }
    }

    @ViewBuilder
    private var ending: some View {
        let emitted = model.stopCause != nil && model.phase == .done
        if emitted {
            Text(L10n.tr("send.stopped")).font(.title3.bold())
            if let name = model.fileName { Text(name).font(.headline) }
            para(L10n.tr("send.stopped_line"))
        }
        if let key = model.adviceKey {
            Text(L10n.tr(key)).font(.headline).foregroundColor(Brand.warning)
        }
        if emitted {
            PrimaryButton(title: L10n.tr("send.again")) { model.sendAgain() }
                .disabled(model.fileName == nil)
        } else {
            PrimaryButton(title: L10n.tr("common.choose_file")) {
                model.reset()
                picking = true
            }
        }
        SecondaryButton(title: L10n.tr("common.finish")) { model.finish(onExit: onExit) }
        details
    }

    @ViewBuilder
    private var details: some View {
        if let d = model.detail {
            Button(L10n.tr("common.details")) { showDetails.toggle() }
                .font(.footnote)
                .foregroundColor(Brand.mutedDark)
            if showDetails {
                Text(d).font(.system(.caption2, design: .monospaced)).foregroundColor(Brand.mutedDark)
                    .textSelection(.enabled)
            }
        }
    }

    private func para(_ text: String) -> some View {
        Text(text).font(.body).fixedSize(horizontal: false, vertical: true)
    }
}

/// Sélecteur de documents du système, en COPIE : le fichier choisi est copié dans le dossier
/// temporaire de l'application (aucun accès durable au fichier d'origine), supprimé à la fin.
struct DocumentPicker: UIViewControllerRepresentable {
    let onPick: (URL?) -> Void

    func makeCoordinator() -> Coordinator { Coordinator(onPick: onPick) }

    func makeUIViewController(context: Context) -> UIDocumentPickerViewController {
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: [UTType.item], asCopy: true)
        picker.allowsMultipleSelection = false
        picker.delegate = context.coordinator
        return picker
    }

    func updateUIViewController(_ uiViewController: UIDocumentPickerViewController, context: Context) {}

    final class Coordinator: NSObject, UIDocumentPickerDelegate {
        let onPick: (URL?) -> Void

        init(onPick: @escaping (URL?) -> Void) {
            self.onPick = onPick
        }

        func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
            onPick(urls.first)
        }

        func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
            onPick(nil)
        }
    }
}
