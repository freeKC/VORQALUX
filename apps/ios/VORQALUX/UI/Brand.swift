import SwiftUI

/// Couleurs du kit VORQALUX v1 (assets/palette.json, assets/CHARTE.md).
enum Brand {
    static let deepSpace = Color(hex: 0x071827)
    static let photonBlue = Color(hex: 0x43DDFF)
    static let spectrum = Color(hex: 0x9274FF)
    static let verified = Color(hex: 0x259D7D)
    /// Petits textes de réussite sur fond sombre.
    static let verifiedText = Color(hex: 0x59D5B0)
    static let mutedDark = Color(hex: 0xA6BBD0)
    static let warning = Color(hex: 0xD99A45)
    static let lightSurface = Color(hex: 0xF1F5F9)
    static let card = Color(hex: 0x0D2236)
    static let error = Color(hex: 0xFF8A80)
}

extension Color {
    init(hex: UInt32) {
        self.init(.sRGB,
                  red: Double((hex >> 16) & 0xFF) / 255,
                  green: Double((hex >> 8) & 0xFF) / 255,
                  blue: Double(hex & 0xFF) / 255,
                  opacity: 1)
    }
}

/// Bouton principal pleine largeur (bornée à 420 points).
struct PrimaryButton: View {
    let title: String
    var tall: CGFloat = 56
    var fill: Color = Brand.photonBlue
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Text(title)
                .font(.title3.weight(.semibold))
                .frame(maxWidth: 420, minHeight: tall)
        }
        .buttonStyle(.borderedProminent)
        .tint(fill)
        .foregroundColor(Brand.deepSpace)
    }
}

/// Bouton secondaire pleine largeur (bornée).
struct SecondaryButton: View {
    let title: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Text(title).frame(maxWidth: 420, minHeight: 44)
        }
        .buttonStyle(.bordered)
        .tint(Brand.lightSurface)
    }
}
