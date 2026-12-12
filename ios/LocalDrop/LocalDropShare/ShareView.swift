import SwiftUI
import UIKit

private struct ShareCell: View {
    let peer: FfiPeer
    let st: PeerState?
    let picked: Bool

    var body: some View {
        let phase = st?.phase ?? .idle
        let total = st?.total ?? 0
        let f = total > 0 ? Double(st?.done ?? 0) / Double(total) : 0
        VStack(spacing: 5) {
            ZStack {
                AvatarView(name: peer.name, size: 60)
                if phase == .waiting || phase == .active {
                    ProgressRing(fraction: f, waiting: phase == .waiting, size: 74)
                }
            }
            .frame(width: 80, height: 80)
            .overlay(alignment: .topTrailing) { badge(phase) }
            .opacity(phase == .idle && !picked ? 0.85 : 1)

            Text(peer.name).font(.footnote.weight(.medium)).lineLimit(1)
            caption(phase, f)
        }
        .frame(maxWidth: .infinity)
        .contentShape(Rectangle())
    }

    @ViewBuilder private func badge(_ p: PeerState.Phase) -> some View {
        switch p {
        case .idle:
            Image(systemName: picked ? "checkmark.circle.fill" : "circle")
                .font(.title3).foregroundStyle(picked ? Color.brand : .secondary)
                .background(.background, in: Circle())
        case .done:
            Image(systemName: "checkmark.circle.fill").font(.title3)
                .foregroundStyle(.white, .green).background(.background, in: Circle())
        case .rejected, .cancelled:
            Image(systemName: "exclamationmark.circle.fill").font(.title3)
                .foregroundStyle(.white, .orange).background(.background, in: Circle())
        case .failed:
            Image(systemName: "xmark.circle.fill").font(.title3)
                .foregroundStyle(.white, .red).background(.background, in: Circle())
        default:
            EmptyView()
        }
    }

    @ViewBuilder private func caption(_ p: PeerState.Phase, _ f: Double) -> some View {
        switch p {
        case .waiting:
            if let c = st?.code {
                Text(c).font(.system(.callout, design: .rounded).weight(.bold)).monospacedDigit()
                    .foregroundStyle(Color.brand)
            } else {
                Text("Ждём ответа…").font(.caption2).foregroundStyle(.secondary)
            }
        case .active:
            Text("\(Int(f * 100))%").font(.caption2.weight(.semibold)).monospacedDigit().foregroundStyle(Color.brand)
        case .done: Text("Отправлено").font(.caption2).foregroundStyle(.green)
        case .rejected: Text("Отклонено").font(.caption2).foregroundStyle(.orange)
        case .cancelled: Text("Отменено").font(.caption2).foregroundStyle(.orange)
        case .failed:
            Text(st?.error ?? "Ошибка").font(.caption2).foregroundStyle(.red)
                .lineLimit(2).multilineTextAlignment(.center)
        case .idle: Text(" ").font(.caption2)
        }
    }
}

struct ShareView: View {
    @ObservedObject var model: ShareModel
    let close: () -> Void
    @State private var confirmClose = false

    private var freeIDs: [String] { model.peers.filter { model.states[$0.id] == nil }.map(\.id) }
    private var allPicked: Bool { !freeIDs.isEmpty && freeIDs.allSatisfy { model.selected.contains($0) } }

    var body: some View {
        NavigationStack {
            ZStack {
                AppBackground()
                content
            }
            .navigationTitle("Отправить через LocalDrop")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(model.hasActive ? "Отменить" : "Закрыть") {
                        if model.hasActive { confirmClose = true } else { close() }
                    }
                }
            }
            .safeAreaInset(edge: .bottom) { bar }
            .confirmationDialog("Отменить передачи?", isPresented: $confirmClose, titleVisibility: .visible) {
                Button("Отменить и закрыть", role: .destructive) { close() }
                Button("Продолжить", role: .cancel) {}
            }
        }
    }

    @ViewBuilder private var content: some View {
        if let m = model.message, model.peers.isEmpty {
            ContentUnavailableView(m, systemImage: "exclamationmark.triangle")
        } else {
            ScrollView {
                VStack(spacing: 14) {
                    HStack(spacing: 8) {
                        if model.preparing { ProgressView() } else { Image(systemName: "paperclip").foregroundStyle(.secondary) }
                        Text(model.preparing ? "Подготовка…" : model.summary).font(.footnote).lineLimit(1)
                        Spacer()
                    }
                    .padding(12)
                    .glass(16)

                    if model.canFallback { fallback }

                    if model.peers.isEmpty && !model.canFallback {
                        VStack(spacing: 8) {
                            ProgressView()
                            Text("Ищем устройства…").font(.footnote).foregroundStyle(.secondary)
                            Text("Откройте LocalDrop на другом устройстве в этой же сети")
                                .font(.caption).foregroundStyle(.tertiary).multilineTextAlignment(.center)
                        }
                        .padding(.top, 32)
                    }

                    LazyVGrid(columns: [GridItem(.adaptive(minimum: 96), spacing: 8)], spacing: 14) {
                        ForEach(model.peers, id: \.id) { p in
                            Button { model.toggle(p) } label: {
                                ShareCell(peer: p, st: model.states[p.id], picked: model.selected.contains(p.id))
                            }
                            .buttonStyle(.plain)
                        }
                    }

                    if model.savedForApp {
                        Label("Сохранено. Откройте LocalDrop и выберите устройство.", systemImage: "checkmark.circle")
                            .font(.footnote).foregroundStyle(.green).padding(.top, 8)
                    }
                }
                .padding(.horizontal).padding(.top, 8).padding(.bottom, 100)
            }
        }
    }

    /// Расширению не удалось увидеть сеть: сохраняем и отправляем из приложения
    private var fallback: some View {
        VStack(spacing: 10) {
            Text(model.netAccess == .denied ? "Нет доступа к локальной сети" : "Устройства не найдены")
                .font(.subheadline.weight(.semibold))
            Text(model.netAccess == .denied
                 ? "Расширению нужен доступ к локальной сети. Можно сохранить и отправить из приложения LocalDrop."
                 : "Проверьте, что LocalDrop открыт на другом устройстве. Либо сохраните и отправьте из приложения.")
                .font(.caption).foregroundStyle(.secondary).multilineTextAlignment(.center)
            Button("Сохранить для приложения") { model.saveForApp() }
                .buttonStyle(PillButtonStyle(prominent: true))
        }
        .padding(14)
        .frame(maxWidth: .infinity)
        .glass(18)
    }

    private var bar: some View {
        HStack(spacing: 10) {
            if model.allFinished || model.savedForApp {
                Button { close() } label: { Text("Готово").frame(maxWidth: .infinity) }
                    .buttonStyle(PillButtonStyle(prominent: true))
            } else {
                if model.peers.count > 1 && !model.hasActive {
                    Button(allPicked ? "Снять все" : "Выбрать все") { model.selectAll(!allPicked) }
                        .buttonStyle(PillButtonStyle())
                }
                Button { model.send() } label: {
                    Label(model.pending.isEmpty ? "Выберите устройства" : "Отправить (\(model.pending.count))",
                          systemImage: "paperplane.fill")
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(PillButtonStyle(prominent: true))
                .disabled(model.pending.isEmpty || model.preparing)
            }
        }
        .padding(.horizontal, 16).padding(.vertical, 10)
        .background(.bar)
    }
}

final class ShareViewController: UIViewController {
    private let model = ShareModel()

    override func viewDidLoad() {
        super.viewDidLoad()
        let host = UIHostingController(rootView: ShareView(model: model) { [weak self] in self?.close() })
        addChild(host)
        host.view.frame = view.bounds
        host.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.addSubview(host.view)
        host.didMove(toParent: self)

        let inputs = (extensionContext?.inputItems as? [NSExtensionItem]) ?? []
        model.start()
        Task { await model.prepare(inputs) }
    }

    private func close() {
        model.cleanup()
        extensionContext?.completeRequest(returningItems: nil)
    }
}
