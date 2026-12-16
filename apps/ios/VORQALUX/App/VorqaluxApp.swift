import SwiftUI
import UIKit

@main
struct VorqaluxApp: App {
    @UIApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate

    var body: some Scene {
        WindowGroup {
            HomeView()
                .preferredColorScheme(.dark)
                .tint(Brand.photonBlue)
        }
    }
}

/// Orientation permise : portrait partout, paysage pendant l'émission seulement.
final class AppDelegate: NSObject, UIApplicationDelegate {
    func application(_ application: UIApplication,
                     supportedInterfaceOrientationsFor window: UIWindow?) -> UIInterfaceOrientationMask {
        OrientationLock.mask
    }
}

/// Masque courant, lu et écrit sur le fil principal seulement.
enum OrientationLock {
    static var mask: UIInterfaceOrientationMask = .portrait
}

/// Changement d'orientation demandé à la scène (iOS 16 : requestGeometryUpdate).
enum Orientation {
    /// `mask` : .landscape pendant l'émission, .portrait sinon. `failed` est appelé si le
    /// système refuse (sur le fil principal).
    static func request(_ mask: UIInterfaceOrientationMask, failed: (() -> Void)? = nil) {
        OrientationLock.mask = mask
        guard let scene = UIApplication.shared.connectedScenes.compactMap({ $0 as? UIWindowScene }).first else {
            failed?()
            return
        }
        for window in scene.windows {
            window.rootViewController?.setNeedsUpdateOfSupportedInterfaceOrientations()
            var top = window.rootViewController?.presentedViewController
            while let vc = top {
                vc.setNeedsUpdateOfSupportedInterfaceOrientations()
                top = vc.presentedViewController
            }
        }
        scene.requestGeometryUpdate(.iOS(interfaceOrientations: mask)) { _ in
            DispatchQueue.main.async { failed?() }
        }
    }
}
