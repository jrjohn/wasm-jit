// Minimal iOS host for seed-native: the hero sky's .wasm, interpreted by wasmi
// and painted by tiny-skia inside Rust, blitted here as a CGImage each frame.
import UIKit

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    func application(_ application: UIApplication,
                     configurationForConnecting session: UISceneSession,
                     options: UIScene.ConnectionOptions) -> UISceneConfiguration {
        let c = UISceneConfiguration(name: nil, sessionRole: session.role)
        c.delegateClass = SceneDelegate.self
        return c
    }
}

final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?
    func scene(_ scene: UIScene, willConnectTo session: UISceneSession,
               options connectionOptions: UIScene.ConnectionOptions) {
        guard let ws = scene as? UIWindowScene else { return }
        let w = UIWindow(windowScene: ws)
        w.rootViewController = SeedViewController()
        w.makeKeyAndVisible()
        window = w
    }
}

final class SeedViewController: UIViewController {
    private let imageView = UIImageView()
    private let label = UILabel()
    private var canvas: SeedCanvas?
    private var link: CADisplayLink?
    private var t0 = CACurrentMediaTime()
    private var times: [Double] = []
    private let dark = ProcessInfo.processInfo.arguments.contains("dark")

    override func viewDidLoad() {
        super.viewDidLoad()
        // the page's --bg for each theme (arcana.boo)
        view.backgroundColor = dark ? UIColor(red: 0x0b/255, green: 0x11/255, blue: 0x1a/255, alpha: 1)
                                    : UIColor(red: 0xec/255, green: 0xef/255, blue: 0xf3/255, alpha: 1)
        imageView.frame = view.bounds
        imageView.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.addSubview(imageView)
        label.frame = CGRect(x: 12, y: 60, width: 380, height: 60)
        label.numberOfLines = 2
        label.font = .monospacedSystemFont(ofSize: 12, weight: .regular)
        label.textColor = dark ? .white : .black
        view.addSubview(label)
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        let name = dark ? "homepage-dark" : "homepage-light"
        do {
            let url = Bundle.main.url(forResource: name, withExtension: "wasm")!
            let wasm = try Data(contentsOf: url)
            let b = view.bounds.size
            canvas = try SeedCanvas(wasm: wasm, cssWidth: UInt32(b.width), cssHeight: UInt32(b.height),
                                    scale: Float(min(UIScreen.main.scale, 2)))
            label.text = "seed-native · \(name).wasm (\(wasm.count) B)\nwasmi + tiny-skia via UniFFI"
        } catch {
            label.text = "load failed: \(error)"
            return
        }
        link = CADisplayLink(target: self, selector: #selector(tick))
        link?.add(to: .main, forMode: .common)
    }

    @objc private func tick() {
        guard let canvas else { return }
        let s = CACurrentMediaTime()
        do {
            let f = try canvas.render(t: 5.0 + (s - t0), wJitter: 0.5)
            imageView.image = Self.image(f)
        } catch {
            label.text = "frame failed: \(error)"; link?.invalidate(); return
        }
        times.append((CACurrentMediaTime() - s) * 1000)
        if times.count == 120 {
            let sorted = times.sorted()
            let msg = String(format: "frame (render+blit) median %.2f ms · p95 %.2f ms",
                             sorted[60], sorted[113])
            print("SEEDNATIVE \(msg)")
            label.text = (label.text?.components(separatedBy: "\n").first ?? "") + "\n" + msg
            times.removeAll()
        }
    }

    /// Premultiplied RGBA from Rust → CGImage with no per-pixel work.
    private static func image(_ f: SeedFrame) -> UIImage? {
        guard let provider = CGDataProvider(data: f.rgba as CFData),
              let cg = CGImage(width: Int(f.width), height: Int(f.height), bitsPerComponent: 8,
                               bitsPerPixel: 32, bytesPerRow: Int(f.width) * 4,
                               space: CGColorSpaceCreateDeviceRGB(),
                               bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
                               provider: provider, decode: nil, shouldInterpolate: false,
                               intent: .defaultIntent) else { return nil }
        return UIImage(cgImage: cg, scale: UIScreen.main.scale > 2 ? 2 : UIScreen.main.scale, orientation: .up)
    }
}
