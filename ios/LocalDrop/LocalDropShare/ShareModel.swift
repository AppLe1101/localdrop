import SwiftUI
import UIKit
import UniformTypeIdentifiers
import Combine

struct PeerState {
    enum Phase { case idle, waiting, active, done, rejected, failed, cancelled }
    var phase: Phase = .idle
    var done: UInt64 = 0
    var total: UInt64 = 0
    var code: String?
    var error: String?
}

private func errText(_ e: Error) -> String {
    if case LdError.Failed(let msg) = e { return msg }
    return "\(e)"
}

@MainActor
final class ShareModel: ObservableObject, EventListener {
    @Published var peers: [FfiPeer] = []
    @Published var selected: Set<String> = []
    @Published var states: [String: PeerState] = [:]
    @Published var preparing = true
    @Published var summary = ""
    @Published var message: String?
    @Published var netAccess: NetAccess = .unknown
    @Published var searchTimedOut = false
    @Published var savedForApp = false

    private var items: [URL] = []
    private var text: String?
    private var totalSize: UInt64 = 0
    private var core: LocalDrop?
    private let discovery = Discovery()
    private let probe = LocalNetProbe()
    private var ids: [UInt64: String] = [:]
    private var meta: [UInt64: (name: String, size: UInt64, peer: String)] = [:]
    private var batch: UUID?
    private var tmp: URL?

    var hasContent: Bool { !items.isEmpty || text != nil }
    var hasActive: Bool { states.values.contains { $0.phase == .waiting || $0.phase == .active } }
    var started: Bool { !states.isEmpty }
    var allFinished: Bool { started && !hasActive }
    var pending: [FfiPeer] {
        peers.filter { selected.contains($0.id) && (states[$0.id] == nil || states[$0.id]?.phase == .idle) }
    }
    var canFallback: Bool {
        (netAccess == .denied || searchTimedOut) && !started && !preparing && hasContent && !savedForApp
    }

    func start() {
        guard Paths.isReady else {
            message = "Откройте LocalDrop один раз, чтобы включить быструю отправку."
            return
        }
        do {
            let c = try LocalDrop.newSender(dataDir: Paths.coreDir.path, deviceName: Paths.deviceName)
            core = c
            c.start(listener: self)
            discovery.onFound = { [weak self] p in self?.found(p) }
            discovery.onLost = { [weak self] id in self?.lost(id) }
            discovery.startBrowsing(fp: c.fingerprintHex())
            probe.onChange = { [weak self] a in Task { @MainActor in self?.netAccess = a } }
            probe.start()
            Task {
                try? await Task.sleep(for: .seconds(8))
                if peers.isEmpty { searchTimedOut = true }
            }
        } catch {
            message = errText(error)
        }
    }

    private func found(_ p: FfiPeer) {
        core?.peerFound(peer: p)
        peers.removeAll { $0.id == p.id }
        peers.append(p)
        peers.sort { $0.name.localizedCompare($1.name) == .orderedAscending }
    }

    private func lost(_ id: String) {
        if let s = states[id], s.phase == .waiting || s.phase == .active { return }
        core?.peerLost(id: id)
        peers.removeAll { $0.id == id }
        selected.remove(id)
    }

    func prepare(_ inputs: [NSExtensionItem]) async {
        defer { preparing = false }
        guard let root = Paths.groupURL else {
            message = "Не настроена общая папка приложения (App Group)"
            return
        }
        let fm = FileManager.default
        let dir = root.appendingPathComponent("Share/\(UUID().uuidString)")
        try? fm.createDirectory(at: dir, withIntermediateDirectories: true)
        tmp = dir

        var texts: [String] = []
        for p in inputs.flatMap({ $0.attachments ?? [] }) { await save(p, to: dir, texts: &texts) }

        for sub in (try? fm.contentsOfDirectory(at: dir, includingPropertiesForKeys: nil)) ?? [] {
            items += (try? fm.contentsOfDirectory(at: sub, includingPropertiesForKeys: nil)) ?? []
        }
        if let e = fm.enumerator(at: dir, includingPropertiesForKeys: [.isRegularFileKey, .fileSizeKey]) {
            for case let u as URL in e {
                let v = try? u.resourceValues(forKeys: [.isRegularFileKey, .fileSizeKey])
                if v?.isRegularFile == true { totalSize += UInt64(v?.fileSize ?? 0) }
            }
        }
        if !items.isEmpty {
            summary = "Объектов: \(items.count) · " + ByteCountFormatter.string(fromByteCount: Int64(totalSize), countStyle: .file)
        } else if !texts.isEmpty {
            let t = texts.joined(separator: "\n")
            text = t
            summary = "Текст: «\(t.prefix(40))\(t.count > 40 ? "…" : "")»"
        } else {
            message = "Нечего отправлять"
        }
    }

    private func save(_ p: NSItemProvider, to dir: URL, texts: inout [String]) async {
        func has(_ t: UTType) -> Bool { p.hasItemConformingToTypeIdentifier(t.identifier) }
        let fileish = has(.fileURL) || has(.image) || has(.movie) || has(.pdf)
        if !fileish, has(.url) {
            if let u = try? await p.loadItem(forTypeIdentifier: UTType.url.identifier) as? URL { texts.append(u.absoluteString) }
            return
        }
        if !fileish, has(.plainText) {
            if let s = try? await p.loadItem(forTypeIdentifier: UTType.plainText.identifier) as? String { texts.append(s) }
            return
        }
        let ti = p.registeredTypeIdentifiers.first { UTType($0)?.conforms(to: .item) == true } ?? UTType.item.identifier
        await withCheckedContinuation { (cont: CheckedContinuation<Void, Never>) in
            p.loadFileRepresentation(forTypeIdentifier: ti) { url, _ in
                if let url {
                    let sub = dir.appendingPathComponent(UUID().uuidString)
                    try? FileManager.default.createDirectory(at: sub, withIntermediateDirectories: true)
                    try? FileManager.default.copyItem(at: url, to: sub.appendingPathComponent(url.lastPathComponent))
                }
                cont.resume()
            }
        }
    }

    func toggle(_ p: FfiPeer) {
        guard states[p.id] == nil || states[p.id]?.phase == .idle else { return }
        Haptics.tick()
        if selected.contains(p.id) { selected.remove(p.id) } else { selected.insert(p.id) }
    }

    func selectAll(_ on: Bool) {
        let free = peers.filter { states[$0.id] == nil }.map(\.id)
        if on { selected.formUnion(free) } else { selected.subtract(free) }
    }

    func send() {
        guard let core, !preparing else { return }
        let targets = pending
        guard !targets.isEmpty else { return }
        if batch == nil && targets.count > 1 { batch = UUID() }
        let isText = items.isEmpty && text != nil
        let title = isText ? "Текст" : (items.count == 1 ? items[0].lastPathComponent : "Объектов: \(items.count)")
        for p in targets {
            do {
                let id = isText
                    ? try core.sendText(peerId: p.id, text: text ?? "", allowConflict: false)
                    : try core.sendFiles(peerId: p.id, paths: items.map(\.path), allowConflict: false)
                ids[id] = p.id
                meta[id] = (title, totalSize, p.name)
                states[p.id] = PeerState(phase: .waiting)
            } catch {
                states[p.id] = PeerState(phase: .failed, error: errText(error))
            }
        }
    }

    func cancelAll() {
        for (id, peer) in ids where states[peer]?.phase == .waiting || states[peer]?.phase == .active {
            _ = core?.cancel(id: id)
        }
    }

    func saveForApp() {
        guard let root = Paths.groupURL, let dir = tmp else { return }
        let fm = FileManager.default
        if items.isEmpty, let t = text {
            try? t.write(to: dir.appendingPathComponent("text-\(UUID().uuidString).ldtext"), atomically: true, encoding: .utf8)
        }
        let inbox = root.appendingPathComponent("Inbox")
        try? fm.createDirectory(at: inbox, withIntermediateDirectories: true)
        if (try? fm.moveItem(at: dir, to: inbox.appendingPathComponent(dir.lastPathComponent))) != nil {
            tmp = nil
            savedForApp = true
        }
    }

    func cleanup() {
        cancelAll()
        discovery.stop()
        probe.stop()
        core?.shutdown()
        if let tmp { try? FileManager.default.removeItem(at: tmp) }
    }

    nonisolated func onEvent(event: FfiEvent) {
        Task { @MainActor in self.handle(event) }
    }

    private func set(_ id: UInt64, _ change: (inout PeerState) -> Void) {
        guard let peer = ids[id] else { return }
        var s = states[peer] ?? PeerState()
        change(&s)
        states[peer] = s
    }

    private func finish(_ id: UInt64, _ status: String, _ phase: PeerState.Phase, error: String? = nil) {
        set(id) { $0.phase = phase; $0.code = nil; $0.error = error }
        if let m = meta[id] {
            let isText = items.isEmpty && text != nil
            writeOutbox(HistoryRecord(isSend: true, name: m.name, size: m.size, peer: m.peer, status: status,
                                      error: error, text: isText ? text : nil, batch: batch))
        }
        if phase == .done { Haptics.success() }
    }

    private func handle(_ e: FfiEvent) {
        switch e {
        case let .peerCode(id, code, _, trusted): set(id) { $0.code = trusted ? nil : code }
        case let .started(id, _, name, size, peerName):
            meta[id] = (name, size, peerName)
            set(id) { $0.total = size }
        case let .progress(id, done, total): set(id) { $0.phase = .active; $0.done = done; $0.total = total; $0.code = nil }
        case let .finished(id, _): finish(id, "done", .done)
        case let .rejected(id): finish(id, "rejected", .rejected)
        case let .cancelled(id): finish(id, "cancelled", .cancelled)
        case let .failed(id, error): finish(id, "failed", .failed, error: error)
        case let .nameConflict(id):
            finish(id, "failed", .failed,
                   error: "Имя устройства раньше имело другой отпечаток. Повторите отправку из приложения LocalDrop.")
        default: break
        }
    }

    private func writeOutbox(_ r: HistoryRecord) {
        guard let root = Paths.groupURL else { return }
        let dir = root.appendingPathComponent("Outbox")
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        if let d = try? JSONEncoder().encode(r) {
            try? d.write(to: dir.appendingPathComponent(r.id.uuidString + ".json"), options: .atomic)
            OutboxBell.post()
        }
    }
}
