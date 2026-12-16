// Render macOS System Settings icons with the real system IconServices / IconRendering pipeline
// (run on macOS 27, e.g. GitHub Actions `xcode-27` runner).
//
// Usage: render-icones-macos <out-dir> <mode> [<mode> ...]
//   modes:
//     direct  - NSWorkspace.shared.icon(forFile:) on every .appex in ExtensionKit/Extensions
//     recipes - fake .app bundles with CFBundleIcons / ISGraphicIconConfiguration for WacOS
//               categories that have no direct System Settings extension bundle (Battery, etc.)
//     fake    - minimal .app bundles carrying each extension's CFBundleIcons / CFBundleIcon*
import AppKit
import Foundation
import UniformTypeIdentifiers

let fm = FileManager.default
let args = CommandLine.arguments
guard args.count >= 3 else {
    fputs("usage: render-icones-macos <out-dir> <mode>...\n", stderr)
    exit(2)
}
let outRoot = URL(fileURLWithPath: args[1], isDirectory: true)
let modes = Array(args.dropFirst(2))
let tag = ProcessInfo.processInfo.environment["STYLE_TAG"] ?? "light-default"
let px = Int(ProcessInfo.processInfo.environment["ICON_PX"] ?? "512") ?? 512
let lsregister = "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
let extsDir = "/System/Library/ExtensionKit/Extensions"

try? fm.createDirectory(at: outRoot, withIntermediateDirectories: true)

func render(_ image: NSImage, to url: URL) -> Bool {
    guard let cg = CGContext(data: nil, width: px, height: px, bitsPerComponent: 8, bytesPerRow: 0,
                             space: CGColorSpaceCreateDeviceRGB(),
                             bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return false }
    cg.clear(CGRect(x: 0, y: 0, width: px, height: px))
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(cgContext: cg, flipped: false)
    image.draw(in: NSRect(x: 0, y: 0, width: px, height: px), from: .zero,
               operation: .sourceOver, fraction: 1.0)
    NSGraphicsContext.restoreGraphicsState()
    guard let cgimg = cg.makeImage() else { return false }
    let rep = NSBitmapImageRep(cgImage: cgimg)
    guard let data = rep.representation(using: .png, properties: [:]) else { return false }
    do { try data.write(to: url); return true } catch { return false }
}

@discardableResult
func runQuiet(_ launchPath: String, _ arguments: [String]) -> Int32 {
    let p = Process()
    p.executableURL = URL(fileURLWithPath: launchPath)
    p.arguments = arguments
    p.standardOutput = FileHandle.nullDevice
    p.standardError = FileHandle.nullDevice
    do { try p.run(); p.waitUntilExit(); return p.terminationStatus } catch { return -1 }
}

let safeTag = tag.replacingOccurrences(of: "[^A-Za-z0-9._-]", with: "_", options: .regularExpression)
let fakeRoot = URL(fileURLWithPath: "/tmp/icones-fakeapps-\(safeTag)-\(getpid())", isDirectory: true)
try? fm.createDirectory(at: fakeRoot, withIntermediateDirectories: true)

func makeFakeApp(name: String, bundleID: String, fake: [String: Any]) -> URL {
    let appURL = fakeRoot.appendingPathComponent(name, isDirectory: true)
    let contents = appURL.appendingPathComponent("Contents", isDirectory: true)
    let macos = contents.appendingPathComponent("MacOS", isDirectory: true)
    try? fm.createDirectory(at: macos, withIntermediateDirectories: true)
    let exeURL = macos.appendingPathComponent("fake")
    try? "#!/bin/sh\nexit 0\n".write(to: exeURL, atomically: true, encoding: .utf8)
    try? fm.setAttributes([.posixPermissions: 0o755], ofItemAtPath: exeURL.path)
    var info = fake
    info["CFBundleIdentifier"] = bundleID
    info["CFBundleExecutable"] = "fake"
    info["CFBundlePackageType"] = "APPL"
    info["CFBundleVersion"] = "1"
    info["CFBundleShortVersionString"] = "1.0"
    info["CFBundleDevelopmentRegion"] = "en"
    let ok = (NSDictionary(dictionary: info) as NSDictionary).write(to: contents.appendingPathComponent("Info.plist"), atomically: true)
    if !ok { print("WARN: could not write Info.plist for \(name)") }
    runQuiet(lsregister, ["-f", appURL.path])
    return appURL
}

// CoreTypes references that render the real system icon for WacOS categories without a 1:1 extension.
let typeIcons: [(String, String)] = [
    ("energia", "com.apple.graphic-icon.battery"),
    ("energia_alt", "com.apple.graphic-icon.energy"),
    ("protetor", "com.apple.graphic-icon.photo-library"),
    ("protetor_alt", "com.apple.graphic-icon.screenshots"),
    ("ilha", "com.apple.graphic-icon.desktop"),
    ("experimental", "com.apple.graphic-icon.r-and-d"),
    ("conta", "com.apple.graphic-icon.account"),
    ("conta_alt", "com.apple.graphic-icon.people"),
    ("nuvem_backup", "com.apple.graphic-icon.icloud-backup"),
    ("nuvem_pcc", "com.apple.graphic-icon.private-cloud-compute"),
]

if modes.contains("types") {
    let modeDir = outRoot.appendingPathComponent("types", isDirectory: true)
    try? fm.createDirectory(at: modeDir, withIntermediateDirectories: true)
    var ok = 0
    for (name, tid) in typeIcons {
        guard let ut = UTType(tid) else { print("WARN: no UTType \(tid)"); continue }
        let icon = NSWorkspace.shared.icon(for: ut)
        if render(icon, to: modeDir.appendingPathComponent(name + ".png")) { ok += 1 }
        else { print("WARN: render failed \(name)") }
    }
    print("MODE types style=\(tag) rendered \(ok)/\(typeIcons.count)")
}

// WacOS categories that are not a direct 1:1 System Settings extension bundle (or need the
// system's own recipe for that sidebar icon). Values are the inner ISGraphicIconConfiguration dict.
let recipes: [(String, [String: Any])] = [
    // Battery: CoreTypes declares com.apple.graphic-icon.battery (green + battery.100)
    ("energia", ["ISTypeIdentifier": "com.apple.graphic-icon.battery"]),
    ("protetor", ["ISEnclosureColor": "cyan", "ISSymbolColor": "white", "ISSymbolName": "photo.on.rectangle.angled"]),
    ("ilha", ["ISEnclosureColor": "black", "ISSymbolColor": "white", "ISSymbolName": "menubar.dock.rectangle"]),
    ("experimental", ["ISEnclosureColor": "orange", "ISSymbolColor": "white", "ISSymbolName": "sparkles"]),
    ("conta", ["ISEnclosureColor": "gray", "ISSymbolColor": "white", "ISSymbolName": "person.fill"]),
    // iCloud style cloud: white tile + blue cloud (system will turn it into dark/clear/tinted)
    ("nuvem", ["ISEnclosureColor": "white", "ISSymbolColor": "blue", "ISSymbolName": "icloud.fill"]),
    ("nuvem_cyan", ["ISEnclosureColor": "cyan", "ISSymbolColor": "white", "ISSymbolName": "icloud.fill"]),
    // Touch ID fallback if the direct extension render is missing
    ("senha_recipe", ["ISSymbolColor": "pink", "ISSymbolName": "touchid"]),
]

let extNames = (try? fm.contentsOfDirectory(atPath: extsDir))?.filter { $0.hasSuffix(".appex") }.sorted() ?? []

if modes.contains("recipes") {
    // StackOverflow approach: register exported UTTypes conforming to com.apple.graphic-icon,
    // then ask NSWorkspace for the icon of the UTType.
    let modeDir = outRoot.appendingPathComponent("recipes", isDirectory: true)
    try? fm.createDirectory(at: modeDir, withIntermediateDirectories: true)
    let decls: [[String: Any]] = recipes.map { (name, cfg) in
        ["UTTypeIdentifier": "com.wacos.icon.\(name)",
         "UTTypeConformsTo": ["com.apple.graphic-icon"],
         "UTTypeIcons": ["ISGraphicIconConfiguration": cfg]]
    }
    let helper = makeFakeApp(name: "recipehelper", bundleID: "com.wacos.recipehelper.\(safeTag)",
                             fake: ["CFBundleName": "RecipeHelper", "CFBundleDisplayName": "RecipeHelper",
                                    "UTExportedTypeDeclarations": decls])
    var ok = 0
    for (name, _) in recipes {
        let ut = UTType(exportedAs: "com.wacos.icon.\(name)", conformingTo: UTType("com.apple.graphic-icon"))
        let icon = NSWorkspace.shared.icon(for: ut)
        if render(icon, to: modeDir.appendingPathComponent(name + ".png")) { ok += 1 }
    }
    let reps = NSWorkspace.shared.icon(forFile: helper.path).representations.map { "\($0.pixelsWide)x\($0.pixelsHigh)" }.joined(separator: ",")
    print("MODE recipes style=\(tag) rendered \(ok)/\(recipes.count) helper=\(helper.lastPathComponent) reps=[\(reps)]")
}

if modes.contains("recipes_fake") {
    // Fallback: one minimal .app per recipe carrying CFBundleIcons directly.
    let modeDir = outRoot.appendingPathComponent("recipes_fake", isDirectory: true)
    try? fm.createDirectory(at: modeDir, withIntermediateDirectories: true)
    var ok = 0
    for (idx, (name, cfg)) in recipes.enumerated() {
        let bid = "com.wacos.icons.\(name).\(safeTag)"
        let appURL = makeFakeApp(name: String(format: "%03d", idx) + "-" + name, bundleID: bid,
                                 fake: ["CFBundleName": "WacOS \(name)", "CFBundleDisplayName": "WacOS \(name)",
                                        "CFBundleIcons": ["ISGraphicIconConfiguration": cfg]])
        let icon = NSWorkspace.shared.icon(forFile: appURL.path)
        if render(icon, to: modeDir.appendingPathComponent(name + ".png")) { ok += 1 }
    }
    print("MODE recipes_fake style=\(tag) rendered \(ok)/\(recipes.count)")
}

if modes.contains("direct") || modes.contains("fake") {
    var meta: [[String: Any]] = []
    for mode in modes where mode == "direct" || mode == "fake" {
        let modeDir = outRoot.appendingPathComponent(mode, isDirectory: true)
        try? fm.createDirectory(at: modeDir, withIntermediateDirectories: true)
        var ok = 0
        for (idx, name) in extNames.enumerated() {
            let extPath = "\(extsDir)/\(name)"
            let plistURL = URL(fileURLWithPath: extPath).appendingPathComponent("Contents/Info.plist")
            guard let info = NSDictionary(contentsOf: plistURL) as? [String: Any] else { continue }
            guard let bundleID = info["CFBundleIdentifier"] as? String else { continue }
            let outURL = modeDir.appendingPathComponent(bundleID + ".png")

            var icon: NSImage? = nil
            if mode == "direct" {
                icon = NSWorkspace.shared.icon(forFile: extPath)
            } else {
                let stem = name.replacingOccurrences(of: ".appex", with: "")
                var fake: [String: Any] = [:]
                for k in ["CFBundleIcons", "CFBundleIconFile", "CFBundleIconName", "CFBundleName",
                          "CFBundleDisplayName", "CFBundleSymbolName", "CFBundleIconFiles"] {
                    if let v = info[k] { fake[k] = v }
                }
                let appURL = makeFakeApp(name: String(format: "%03d", idx) + "-" + stem, bundleID: bundleID + "." + safeTag, fake: fake)
                icon = NSWorkspace.shared.icon(forFile: appURL.path)
            }
            guard let image = icon else { continue }
            if render(image, to: outURL) { ok += 1 }
        }
        print("MODE \(mode) style=\(tag) rendered \(ok)/\(extNames.count)")
    }
    for name in extNames {
        let extPath = "\(extsDir)/\(name)"
        let plistURL = URL(fileURLWithPath: extPath).appendingPathComponent("Contents/Info.plist")
        guard let info = NSDictionary(contentsOf: plistURL) as? [String: Any] else { continue }
        var entry: [String: Any] = [
            "file": name,
            "bundleID": info["CFBundleIdentifier"] as? String ?? "",
            "name": info["CFBundleName"] as? String ?? "",
        ]
        for k in ["CFBundleIcons", "CFBundleIconFile", "CFBundleIconName", "CFBundleSymbolName"] {
            if let v = info[k] { entry[k] = v }
        }
        meta.append(entry)
    }
    if let data = try? JSONSerialization.data(withJSONObject: meta, options: [.prettyPrinted, .sortedKeys]) {
        try? data.write(to: outRoot.appendingPathComponent("extensions-\(safeTag).json"))
    }
}
try? fm.removeItem(at: fakeRoot)
