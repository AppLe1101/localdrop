//
//  SettingsView.swift
//  LocalDrop
//
//  Created by Ablochko on 09.11.2026.
//

import SwiftUI

private let privacyURL = URL(string: "https://ablochko.com/info/privacy.html")!
private let issuesURL = URL(string: "https://github.com/AppLe1101/localdrop/issues/new")!
private let webpageURL = URL(string: "https://ablochko.com/products/LocalDrop")!
private let telegramURL = URL(string: "https://t.me/ablofko")!

struct SettingsView: View {
    @EnvironmentObject private var model: LocalDropModel
    @AppStorage("theme") private var theme = "system"
    @AppStorage("haptics") private var haptics = true
    @AppStorage("keepAwake") private var keepAwake = true
    @AppStorage("onboarded") private var onboarded = true
    
    @State private var name = ""
    @State private var confirmClear = false
    @State private var copiedDiag = false
    @State private var copiedFP = false
    @FocusState private var isNameFocused: Bool

    private var version: String {
        let v = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "?"
        let b = Bundle.main.infoDictionary?["CFBundleVersion"] as? String ?? "?"
        return "\(v) (\(b))"
    }

    private var net: (title: String, subtitle: String, icon: String, color: Color) {
        if model.netAccess == .denied {
            return ("Нет доступа к сети", "Разрешите локальную сеть в настройках iOS", "network.slash", .red)
        }
        if !model.onLAN {
            return ("Нет подключения к Wi-Fi", "Подключитесь к локальной сети для обмена", "wifi.slash", .orange)
        }
        if model.netAccess == .granted {
            let count = model.peers.count
            let sub = count == 0 ? "Рядом пока никого нет" : "Устройств рядом: \(count)"
            return ("Сеть активна", sub, "dot.radiowaves.left.and.right", .green)
        }
        return ("Проверка сети…", "Поиск локального подключения", "ellipsis.circle", .secondary)
    }

    private var isNameDirty: Bool {
        let trimmed = name.trimmingCharacters(in: .whitespaces)
        return !trimmed.isEmpty && trimmed != model.myName
    }

    private func openIOSSettings() {
        if let u = URL(string: UIApplication.openSettingsURLString) {
            UIApplication.shared.open(u)
        }
    }

    private func openFiles() {
        let path = documentsURL().appendingPathComponent("LocalDrop").path
        if let enc = path.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed),
           let u = URL(string: "shareddocuments://" + enc) {
            UIApplication.shared.open(u)
        }
    }

    private func modeIcon(for mode: ReceiveMode) -> String {
        let title = mode.title.lowercased()
        if title.contains("никто") || title.contains("выкл") || title.contains("off") {
            return "nosign"
        } else if title.contains("контакт") || title.contains("избран") || title.contains("доверен") {
            return "person.crop.circle.badge.checkmark"
        }
        return "antenna.radiowaves.left.and.right"
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 22) {
                    deviceHeroCard
                    receiveModeSection
                    networkAndFilesSection
                    appearanceSection
                    supportSection
                    dangerAndFooterSection
                }
                .padding(.horizontal, 16)
                .padding(.top, 8)
                .padding(.bottom, 32)
            }
            .scrollDismissesKeyboard(.interactively)
            .background(AppBackground())
            .navigationTitle("Настройки")
            .onAppear {
                name = model.myName
                copiedDiag = false
                copiedFP = false
            }
            .confirmationDialog("Удалить всю историю передач?", isPresented: $confirmClear, titleVisibility: .visible) {
                Button("Очистить историю", role: .destructive) {
                    model.clearHistory()
                }
            } message: {
                Text("Записи об отправленных и принятых файлах будут удалены без возможности восстановления.")
            }
        }
    }

    // MARK: device card
    private var deviceHeroCard: some View {
        VStack(spacing: 16) {
            HStack(spacing: 14) {
                ZStack {
                    RoundedRectangle(cornerRadius: 18, style: .continuous)
                        .fill(
                            LinearGradient(
                                colors: [Color.accentColor.opacity(0.22), Color.accentColor.opacity(0.08)],
                                startPoint: .topLeading,
                                endPoint: .bottomTrailing
                            )
                        )
                        .frame(width: 54, height: 54)
                        .overlay(
                            RoundedRectangle(cornerRadius: 18, style: .continuous)
                                .strokeBorder(Color.accentColor.opacity(0.25), lineWidth: 1)
                        )

                    Image(systemName: "iphone.gen3")
                        .font(.system(size: 24, weight: .semibold))
                        .foregroundStyle(Color.accentColor)
                }

                VStack(alignment: .leading, spacing: 4) {
                    Text("ИМЯ ЭТОГО УСТРОЙСТВА")
                        .font(.system(size: 10, weight: .bold))
                        .tracking(0.8)
                        .foregroundStyle(.secondary)

                    HStack(spacing: 8) {
                        TextField("Имя устройства", text: $name)
                            .font(.system(size: 18, weight: .semibold))
                            .submitLabel(.done)
                            .focused($isNameFocused)
                            .onSubmit { saveDeviceName() }

                        if isNameDirty {
                            Button(action: saveDeviceName) {
                                Text("Сохранить")
                                    .font(.system(size: 13, weight: .semibold))
                                    .foregroundStyle(.white)
                                    .padding(.horizontal, 14)
                                    .padding(.vertical, 7)
                                    .background(Color.accentColor, in: Capsule())
                                    .optionalSaveGlass()
                            }
                            .transition(.scale.combined(with: .opacity))
                        } else if !isNameFocused {
                            Button {
                                isNameFocused = true
                            } label: {
                                Image(systemName: "pencil")
                                    .font(.system(size: 13, weight: .medium))
                                    .foregroundStyle(.secondary)
                                    .padding(7)
                                    .background(.primary.opacity(0.05), in: Circle())
                            }
                        }
                    }
                }
            }

            Divider()
                .opacity(0.5)

            Button {
                UIPasteboard.general.string = model.fpShort
                Haptics.success()
                withAnimation(.snappy) { copiedFP = true }
                DispatchQueue.main.asyncAfter(deadline: .now() + 2) {
                    withAnimation { copiedFP = false }
                }
            } label: {
                HStack(spacing: 8) {
                    Image(systemName: "checkmark.shield.fill")
                        .font(.system(size: 14))
                        .foregroundStyle(.secondary)

                    Text("Отпечаток")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)

                    Spacer()

                    Text(copiedFP ? "Скопировано" : model.fpShort)
                        .font(.system(size: 13, weight: .medium, design: .monospaced))
                        .foregroundStyle(copiedFP ? .green : .primary)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 5)
                        .background(.primary.opacity(0.05), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                }
            }
            .buttonStyle(.plain)
        }
        .padding(16)
        .settingsCardStyle()
        .animation(.snappy, value: isNameDirty)
    }

    private func saveDeviceName() {
        model.setName(name)
        isNameFocused = false
        Haptics.success()
    }

    // MARK: file accept
    private var receiveModeSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeaderLabel(title: "Доступность и приём")

            VStack(spacing: 8) {
                ForEach(ReceiveMode.allCases, id: \.self) { mode in
                    let isSelected = model.mode == mode
                    Button {
                        withAnimation(.snappy(duration: 0.25)) {
                            model.setMode(mode)
                        }
                    } label: {
                        HStack(spacing: 12) {
                            Image(systemName: modeIcon(for: mode))
                                .font(.system(size: 16, weight: .semibold))
                                .foregroundStyle(isSelected ? .white : .accentColor)
                                .frame(width: 34, height: 34)
                                .background(
                                    isSelected ? Color.accentColor : Color.accentColor.opacity(0.12),
                                    in: RoundedRectangle(cornerRadius: 12, style: .continuous)
                                )

                            Text(mode.title)
                                .font(.system(size: 16, weight: isSelected ? .semibold : .regular))
                                .foregroundStyle(.primary)

                            Spacer()

                            Image(systemName: isSelected ? "checkmark.circle.fill" : "circle")
                                .font(.system(size: 20))
                                .foregroundStyle(isSelected ? Color.accentColor : Color.secondary.opacity(0.35))
                        }
                        .padding(.horizontal, 14)
                        .padding(.vertical, 11)
                        .background(
                            RoundedRectangle(cornerRadius: 18, style: .continuous)
                                .fill(isSelected ? Color.accentColor.opacity(0.08) : Color.clear)
                        )
                        .overlay(
                            RoundedRectangle(cornerRadius: 18, style: .continuous)
                                .strokeBorder(isSelected ? Color.accentColor.opacity(0.35) : Color.clear, lineWidth: 1)
                        )
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(8)
            .settingsCardStyle()

            Text(model.mode.hint)
                .font(.footnote)
                .foregroundStyle(.secondary)
                .padding(.horizontal, 6)
        }
    }

    // MARK: net & files
    private var networkAndFilesSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeaderLabel(title: "Подключение и хранилище")

            VStack(spacing: 0) {
                HStack(spacing: 12) {
                    SettingsIconBadge(icon: net.icon, color: net.color)

                    VStack(alignment: .leading, spacing: 2) {
                        Text(net.title)
                            .font(.system(size: 16, weight: .medium))
                        Text(net.subtitle)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }

                    Spacer()

                    if model.netAccess == .granted && model.onLAN {
                        Text("\(model.peers.count)")
                            .font(.system(size: 13, weight: .bold, design: .rounded))
                            .foregroundStyle(.green)
                            .padding(.horizontal, 11)
                            .padding(.vertical, 5)
                            .background(Color.green.opacity(0.14), in: Capsule())
                    }
                }
                .padding(14)

                if model.netAccess == .denied {
                    Divider().padding(.leading, 56)
                    Button(action: openIOSSettings) {
                        HStack {
                            Text("Открыть настройки iOS")
                                .font(.system(size: 15, weight: .medium))
                                .foregroundStyle(Color.accentColor)
                            Spacer()
                            Image(systemName: "arrow.up.forward")
                                .font(.system(size: 13, weight: .semibold))
                                .foregroundStyle(Color.accentColor)
                        }
                        .padding(.horizontal, 14)
                        .padding(.vertical, 12)
                    }
                }

                Divider().padding(.leading, 56)

                Button(action: openFiles) {
                    HStack(spacing: 12) {
                        SettingsIconBadge(icon: "folder.fill", color: .blue)

                        VStack(alignment: .leading, spacing: 2) {
                            Text("Открыть папку в «Файлах»")
                                .font(.system(size: 16, weight: .medium))
                                .foregroundStyle(.primary)
                            Text("На iPhone → LocalDrop")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }

                        Spacer()

                        Image(systemName: "chevron.right")
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(.tertiary)
                    }
                    .padding(14)
                }
                .buttonStyle(.plain)
            }
            .settingsCardStyle()

            Text("Приём работает, пока приложение открыто: iOS приостанавливает сетевую активность в фоне.")
                .font(.footnote)
                .foregroundStyle(.secondary)
                .padding(.horizontal, 6)
        }
    }

    // MARK: appearance
    private var appearanceSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeaderLabel(title: "Оформление и поведение")

            VStack(spacing: 0) {
                VStack(alignment: .leading, spacing: 10) {
                    Text("Тема оформления")
                        .font(.system(size: 14, weight: .medium))
                        .foregroundStyle(.secondary)

                    HStack(spacing: 10) {
                        ThemeOptionPill(title: "Системная", icon: "circle.lefthalf.filled", tag: "system", selection: $theme)
                        ThemeOptionPill(title: "Светлая", icon: "sun.max.fill", tag: "light", selection: $theme)
                        ThemeOptionPill(title: "Тёмная", icon: "moon.stars.fill", tag: "dark", selection: $theme)
                    }
                }
                .padding(14)

                Divider().padding(.leading, 56)

                Toggle(isOn: $haptics) {
                    HStack(spacing: 12) {
                        SettingsIconBadge(icon: "iphone.radiowaves.left.and.right", color: .purple)
                        Text("Тактильный отклик")
                            .font(.system(size: 16))
                    }
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 10)

                Divider().padding(.leading, 56)

                Toggle(isOn: $keepAwake) {
                    HStack(spacing: 12) {
                        SettingsIconBadge(icon: "sun.min.fill", color: .orange)
                        VStack(alignment: .leading, spacing: 1) {
                            Text("Не гасить экран")
                                .font(.system(size: 16))
                            Text("Во время активной передачи")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                    }
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 10)
            }
            .settingsCardStyle()
        }
    }

    // MARK: faq
    private var supportSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeaderLabel(title: "Помощь и информация")

            VStack(spacing: 0) {
                Button {
                    UIPasteboard.general.string = model.diagnostics()
                    Haptics.success()
                    withAnimation(.snappy) { copiedDiag = true }
                    DispatchQueue.main.asyncAfter(deadline: .now() + 2.5) {
                        withAnimation { copiedDiag = false }
                    }
                } label: {
                    SettingsRowContent(
                        icon: copiedDiag ? "checkmark" : "doc.on.doc.fill",
                        color: copiedDiag ? .green : .indigo,
                        title: copiedDiag ? "Диагностика скопирована" : "Скопировать диагностику",
                        trailingIcon: copiedDiag ? nil : "doc.on.clipboard"
                    )
                }
                .buttonStyle(.plain)

                Divider().padding(.leading, 56)

                Button {
                    onboarded = false
                } label: {
                    SettingsRowContent(
                        icon: "sparkles",
                        color: .cyan,
                        title: "Показать экран приветствия"
                    )
                }
                .buttonStyle(.plain)

                Divider().padding(.leading, 56)

                Link(destination: issuesURL) {
                    SettingsRowContent(
                        icon: "exclamationmark.bubble.fill",
                        color: .pink,
                        title: "Сообщить о проблеме",
                        trailingIcon: "arrow.up.right"
                    )
                }

                Divider().padding(.leading, 56)

                Link(destination: privacyURL) {
                    SettingsRowContent(
                        icon: "hand.raised.fill",
                        color: .blue,
                        title: "Политика конфиденциальности",
                        trailingIcon: "arrow.up.right"
                    )
                }

                Divider().padding(.leading, 56)

                Link(destination: webpageURL) {
                    SettingsRowContent(
                        icon: "globe",
                        color: .teal,
                        title: "Страница приложения",
                        trailingIcon: "arrow.up.right"
                    )
                }
                
                Divider().padding(.leading, 56)
                
                Link(destination: telegramURL) {
                    SettingsRowContent(
                        icon: "paperplane.fill",
                        color: .teal,
                        title: "Telegram канал",
                        trailingIcon: "arrow.up.right"
                    )
                }
            }
            .settingsCardStyle()
        }
    }

    // MARK: info & clear
    private var dangerAndFooterSection: some View {
        VStack(spacing: 20) {
            Button(role: .destructive) {
                confirmClear = true
            } label: {
                HStack(spacing: 8) {
                    Image(systemName: "trash.fill")
                        .font(.system(size: 14, weight: .semibold))
                    Text("Очистить историю передач")
                        .font(.system(size: 15, weight: .semibold))
                }
                .foregroundStyle(.red)
                .frame(maxWidth: .infinity)
                .padding(.vertical, 15)
                .background(Color.red.opacity(0.1), in: RoundedRectangle(cornerRadius: 20, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 20, style: .continuous)
                        .strokeBorder(Color.red.opacity(0.2), lineWidth: 1)
                )
                .optionalDangerGlass()
            }

            VStack(spacing: 4) {
                Text("LocalDrop")
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(.secondary)

                Text("Версия \(version) • Протокол v\(protocolVersion())")
                    .font(.caption)
                    .foregroundStyle(.tertiary)
            }
            .padding(.top, 4)
        }
    }
}

// MARK: additional UI components

private struct SectionHeaderLabel: View {
    let title: String
    var body: some View {
        Text(title.uppercased())
            .font(.system(size: 11, weight: .bold))
            .tracking(0.7)
            .foregroundStyle(.secondary)
            .padding(.horizontal, 8)
    }
}

private struct SettingsIconBadge: View {
    let icon: String
    let color: Color

    var body: some View {
        Image(systemName: icon)
            .font(.system(size: 14, weight: .semibold))
            .foregroundStyle(.white)
            .frame(width: 32, height: 32)
            .background(color.gradient, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
    }
}

private struct SettingsRowContent: View {
    let icon: String
    let color: Color
    let title: String
    var trailingIcon: String? = "chevron.right"

    var body: some View {
        HStack(spacing: 12) {
            SettingsIconBadge(icon: icon, color: color)

            Text(title)
                .font(.system(size: 16))
                .foregroundStyle(.primary)

            Spacer()

            if let trailingIcon {
                Image(systemName: trailingIcon)
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(.tertiary)
            }
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 11)
        .contentShape(Rectangle())
    }
}

private struct ThemeOptionPill: View {
    let title: String
    let icon: String
    let tag: String
    @Binding var selection: String

    private var isSelected: Bool { selection == tag }

    var body: some View {
        Button {
            withAnimation(.snappy(duration: 0.2)) {
                selection = tag
            }
        } label: {
            VStack(spacing: 6) {
                Image(systemName: icon)
                    .font(.system(size: 18, weight: .medium))
                    .foregroundStyle(isSelected ? Color.accentColor : .secondary)

                Text(title)
                    .font(.system(size: 12, weight: isSelected ? .semibold : .medium))
                    .foregroundStyle(isSelected ? .primary : .secondary)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 12)
            .background(
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .fill(isSelected ? Color.accentColor.opacity(0.12) : Color.primary.opacity(0.04))
            )
            .overlay(
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .strokeBorder(isSelected ? Color.accentColor.opacity(0.45) : Color.clear, lineWidth: 1.5)
            )
            .optionalPillGlass(isSelected: isSelected)
        }
        .buttonStyle(.plain)
    }
}

private extension View {
    func settingsCardStyle() -> some View {
        self
            .background(Color.surface, in: RoundedRectangle(cornerRadius: 24, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 24, style: .continuous)
                    .strokeBorder(Color.primary.opacity(0.06), lineWidth: 1)
            )
            .shadow(color: .black.opacity(0.03), radius: 10, x: 0, y: 4)
    }

    @ViewBuilder
    func optionalSaveGlass() -> some View {
        if #available(iOS 26.0, *) {
            self.glassEffect(.regular.tint(Color.accentColor), in: .capsule)
        } else {
            self
        }
    }

    @ViewBuilder
    func optionalPillGlass(isSelected: Bool) -> some View {
        if #available(iOS 26.0, *), isSelected {
            self.glassEffect(.regular.tint(Color.accentColor.opacity(0.35)), in: .rect(cornerRadius: 14))
        } else {
            self
        }
    }

    @ViewBuilder
    func optionalDangerGlass() -> some View {
        if #available(iOS 26.0, *) {
            self.glassEffect(.regular.tint(Color.red.opacity(0.25))).glass(interactive: true)
        } else {
            self
        }
    }
}
