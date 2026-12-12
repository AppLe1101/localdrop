import Foundation
import UIKit

enum Paths {
    static var groupURL: URL? {
        FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: Inbox.group)
    }

    private static var appSupport: URL {
        (try? FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask,
                                      appropriateFor: nil, create: true)) ?? URL(fileURLWithPath: NSTemporaryDirectory())
    }

    static var coreDir: URL {
        (groupURL ?? appSupport).appendingPathComponent("localdrop", isDirectory: true)
    }

    static var isReady: Bool {
        FileManager.default.fileExists(atPath: coreDir.appendingPathComponent(".ready").path)
    }

    static var defaults: UserDefaults { UserDefaults(suiteName: Inbox.group) ?? .standard }

    static var deviceName: String {
        defaults.string(forKey: "deviceName") ?? UIDevice.current.name
    }

    static func migrateCore() {
        let fm = FileManager.default
        try? fm.createDirectory(at: coreDir, withIntermediateDirectories: true)
        guard groupURL != nil else { return }
        let old = appSupport.appendingPathComponent("localdrop")
        for n in ["identity", "trusted.json"] {
            let from = old.appendingPathComponent(n)
            let to = coreDir.appendingPathComponent(n)
            if fm.fileExists(atPath: from.path), !fm.fileExists(atPath: to.path) {
                try? fm.moveItem(at: from, to: to)
            }
        }
    }

    static func markReady() {
        try? Data().write(to: coreDir.appendingPathComponent(".ready"))
    }
}

enum OutboxBell {
    private static var handler: (() -> Void)?
    private static let name = "com.localdrop.outbox" as CFString

    static func post() {
        CFNotificationCenterPostNotification(CFNotificationCenterGetDarwinNotifyCenter(),
                                             CFNotificationName(name), nil, nil, true)
    }

    static func observe(_ h: @escaping () -> Void) {
        handler = h
        CFNotificationCenterAddObserver(
            CFNotificationCenterGetDarwinNotifyCenter(), nil,
            { _, _, _, _, _ in OutboxBell.handler?() },
            name, nil, .deliverImmediately)
    }
}
