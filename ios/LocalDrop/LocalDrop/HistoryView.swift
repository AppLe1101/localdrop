//
//  HistoryView.swift
//  LocalDrop
//
//  Created by Ablochko on 09.11.2026.
//

import SwiftUI
import QuickLook

private enum GKind { case batch, burst, single }
private struct HGroup: Identifiable { let id: String; var items: [HistoryRecord]; var kind: GKind }

private func ru(_ n: Int, _ one: String, _ few: String, _ many: String) -> String {
    let a = n % 10, b = n % 100
    let w = a == 1 && b != 11 ? one : ((2...4).contains(a) && !(12...14).contains(b) ? few : many)
    return "\(n) \(w)"
}

private func makeGroups(_ rows: [HistoryRecord]) -> [HGroup] {
    var out: [HGroup] = []
    var byBatch: [UUID: Int] = [:]
    var burst: Int?
    for r in rows {
        if let b = r.batch {
            if let i = byBatch[b] { out[i].items.append(r) }
            else { byBatch[b] = out.count; out.append(HGroup(id: "b" + b.uuidString, items: [r], kind: .batch)) }
            burst = nil
            continue
        }
        if let i = burst, let last = out[i].items.last, last.isSend == r.isSend,
           last.peer == r.peer, last.date.timeIntervalSince(r.date) < 90 {
            out[i].items.append(r)
            out[i].kind = .burst
        } else {
            burst = out.count
            out.append(HGroup(id: "s" + r.id.uuidString, items: [r], kind: .single))
        }
    }
    return out
}

struct HistoryView: View {
    @EnvironmentObject private var model: LocalDropModel
    @State private var filter = 0
    @State private var range: ClosedRange<Date>?
    @State private var showCal = false
    @State private var open: Set<String> = []
    @State private var confirmClear = false
    @State private var previewURL: URL?

    private let cal = Calendar.current

    private var shown: [HistoryRecord] {
        model.history.filter { r in
            guard filter == 0 || (filter == 1) == r.isSend else { return false }
            guard let rg = range else { return true }
            let day = cal.startOfDay(for: r.date)
            return day >= cal.startOfDay(for: rg.lowerBound) && day <= cal.startOfDay(for: rg.upperBound)
        }
    }

    private var days: [(Date, [HGroup])] {
        let groups = makeGroups(shown)
        let dict = Dictionary(grouping: groups) { cal.startOfDay(for: $0.items[0].date) }
        return dict.keys.sorted(by: >).map { ($0, dict[$0]!) }
    }

    private var marks: Set<Date> { Set(model.history.map { cal.startOfDay(for: $0.date) }) }

    private func dayTitle(_ d: Date) -> String {
        if cal.isDateInToday(d) { return "Сегодня" }
        if cal.isDateInYesterday(d) { return "Вчера" }
        return d.formatted(date: .long, time: .omitted)
    }

    private var rangeLabel: String {
        guard let r = range else { return "Все даты" }
        let a = r.lowerBound.formatted(.dateTime.day().month(.abbreviated))
        let b = r.upperBound.formatted(.dateTime.day().month(.abbreviated))
        return cal.isDate(r.lowerBound, inSameDayAs: r.upperBound) ? a : "\(a) – \(b)"
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 22) {
                    filterCard

                    if shown.isEmpty {
                        emptyStateCard
                    } else {
                        ForEach(days, id: \.0) { day, groups in
                            daySection(day: day, groups: groups)
                        }
                    }
                }
                .padding(.horizontal, 16)
                .padding(.top, 8)
                .padding(.bottom, 32)
            }
            .background(AppBackground())
            .navigationTitle("История")
            .toolbar {
                if !model.history.isEmpty {
                    Button(role: .destructive) {
                        confirmClear = true
                    } label: {
                        Text("Очистить")
                            .font(.subheadline.weight(.semibold))
                    }
                }
            }
            .confirmationDialog("Удалить всю историю? Сами файлы останутся.", isPresented: $confirmClear,
                                titleVisibility: .visible) {
                Button("Очистить", role: .destructive) { model.clearHistory() }
            }
            .sheet(isPresented: $showCal) {
                RangeCalendar(range: $range, marks: marks)
                    .presentationDetents([.medium])
                    .presentationCornerRadius(28)
            }
        }
        .quickLookPreview($previewURL)
    }

    // MARK: - Фильтры и календарь
    private var filterCard: some View {
        VStack(spacing: 12) {
            HStack(spacing: 8) {
                FilterPill(title: "Все", icon: "tray.full.fill", isSelected: filter == 0) {
                    withAnimation(.snappy(duration: 0.2)) { filter = 0 }
                }
                FilterPill(title: "Отправленные", icon: "arrow.up.circle.fill", isSelected: filter == 1) {
                    withAnimation(.snappy(duration: 0.2)) { filter = 1 }
                }
                FilterPill(title: "Полученные", icon: "arrow.down.circle.fill", isSelected: filter == 2) {
                    withAnimation(.snappy(duration: 0.2)) { filter = 2 }
                }
            }

            HStack(spacing: 10) {
                Button {
                    showCal = true
                } label: {
                    HStack(spacing: 8) {
                        Image(systemName: "calendar")
                            .font(.system(size: 14, weight: .semibold))
                        Text(rangeLabel)
                            .font(.system(size: 14, weight: .semibold))
                    }
                    .foregroundStyle(range == nil ? Color.primary : Color.white)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 9)
                    .background(
                        range == nil ? Color.primary.opacity(0.06) : Color.accentColor,
                        in: Capsule()
                    )
                    .optionalRangeGlass(active: range != nil)
                }
                .buttonStyle(.plain)

                if range != nil {
                    Button {
                        withAnimation(.snappy(duration: 0.2)) { range = nil }
                    } label: {
                        Text("Сбросить")
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(.secondary)
                            .padding(.horizontal, 12)
                            .padding(.vertical, 8)
                            .background(Color.primary.opacity(0.05), in: Capsule())
                    }
                    .buttonStyle(.plain)
                    .transition(.scale.combined(with: .opacity))
                }

                Spacer()

                if !shown.isEmpty {
                    Text(ru(shown.count, "запись", "записи", "записей"))
                        .font(.caption.weight(.medium))
                        .foregroundStyle(.secondary)
                }
            }
        }
        .padding(14)
        .historyCardStyle()
        .animation(.snappy(duration: 0.2), value: range != nil)
    }

    // MARK: - Пустое состояние
    private var emptyStateCard: some View {
        VStack(spacing: 12) {
            ZStack {
                Circle()
                    .fill(Color.accentColor.opacity(0.1))
                    .frame(width: 64, height: 64)
                Image(systemName: range == nil ? "clock.badge.questionmark" : "calendar.badge.exclamationmark")
                    .font(.system(size: 26, weight: .semibold))
                    .foregroundStyle(Color.accentColor)
            }

            Text(range == nil ? "История пуста" : "За этот период ничего нет")
                .font(.system(size: 17, weight: .semibold))

            Text("Здесь появятся ваши передачи")
                .font(.subheadline)
                .foregroundStyle(.secondary)

            if range != nil {
                Button {
                    withAnimation(.snappy(duration: 0.2)) { range = nil }
                } label: {
                    Text("Показать все даты")
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 16)
                        .padding(.vertical, 9)
                        .background(Color.accentColor, in: Capsule())
                        .optionalRangeGlass(active: true)
                }
                .buttonStyle(.plain)
                .padding(.top, 4)
            }
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 36)
        .padding(.horizontal, 20)
        .historyCardStyle()
    }

    // MARK: - Секция дня
    private func daySection(day: Date, groups: [HGroup]) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(dayTitle(day).uppercased())
                .font(.system(size: 11, weight: .bold))
                .tracking(0.7)
                .foregroundStyle(.secondary)
                .padding(.horizontal, 8)

            VStack(spacing: 8) {
                ForEach(Array(groups.enumerated()), id: \.element.id) { idx, g in
                    if idx > 0 {
                        Divider().padding(.leading, 14)
                    }

                    if g.items.count == 1 {
                        HistoryRow(
                            r: g.items[0],
                            onPreview: { previewURL = $0 },
                            onDelete: {
                                withAnimation(.snappy) { model.deleteRecords([g.items[0].id]) }
                            }
                        )
                    } else {
                        let isExpanded = open.contains(g.id)
                        VStack(spacing: 0) {
                            Button {
                                withAnimation(.easeInOut(duration: 0.18)) {
                                    if isExpanded { open.remove(g.id) } else { open.insert(g.id) }
                                }
                            } label: {
                                GroupHeader(g: g, isExpanded: isExpanded)
                            }
                            .buttonStyle(.plain)
                            .contextMenu {
                                Button(role: .destructive) {
                                    withAnimation(.snappy) { model.deleteRecords(g.items.map(\.id)) }
                                } label: {
                                    Label("Удалить группу", systemImage: "trash")
                                }
                            }

                            if isExpanded {
                                VStack(spacing: 6) {
                                    ForEach(g.items) { r in
                                        HistoryRow(
                                            r: r,
                                            byPeer: g.kind == .batch,
                                            isNested: true,
                                            onPreview: { previewURL = $0 },
                                            onDelete: {
                                                model.deleteRecords([r.id])
                                            }
                                        )
                                    }
                                }
                                .padding(.horizontal, 8)
                                .padding(.bottom, 8)
                                .transition(.opacity)
                            }
                        }
                    }
                }
            }
            .padding(.vertical, 6)
            .historyCardStyle()
        }
    }
}

private struct FilterPill: View {
    let title: String
    let icon: String
    let isSelected: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 6) {
                Image(systemName: icon)
                    .font(.system(size: 12, weight: .semibold))
                Text(title)
                    .font(.system(size: 13, weight: isSelected ? .semibold : .medium))
                    .lineLimit(1)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 9)
            .padding(.horizontal, 8)
            .foregroundStyle(isSelected ? .white : .primary)
            .background(
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .fill(isSelected ? Color.accentColor : Color.primary.opacity(0.05))
            )
            .optionalFilterGlass(isSelected: isSelected)
        }
        .buttonStyle(.plain)
    }
}

private struct GroupHeader: View {
    let g: HGroup
    let isExpanded: Bool

    var body: some View {
        let it = g.items
        let done = it.filter { $0.status == "done" }.count
        let rej = it.filter { $0.status == "rejected" || $0.status == "cancelled" }.count
        let bad = it.filter { $0.status == "failed" }.count
        let peers = Array(Set(it.map(\.peer))).sorted()
        let names = Set(it.map { $0.text != nil ? "Текст" : $0.name })
        let who = it[0].isSend ? "Кому" : "От кого"
        let title = g.kind == .batch
            ? (names.count == 1 ? names.first! : "Передач: \(it.count)")
            : ru(it.count, "файл", "файла", "файлов")
        let sub = g.kind == .batch
            ? "\(who): \(peers.prefix(3).joined(separator: ", "))\(peers.count > 3 ? " и ещё \(peers.count - 3)" : "") · \(ru(peers.count, "устройство", "устройства", "устройств"))"
            : "\(who): \(peers.first ?? "")"

        HStack(spacing: 12) {
            ZStack {
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .fill(Color.accentColor.opacity(0.14))
                    .frame(width: 42, height: 42)
                Image(systemName: it[0].isSend ? "arrow.up.right" : "arrow.down.left")
                    .font(.system(size: 16, weight: .bold))
                    .foregroundStyle(Color.accentColor)
            }

            VStack(alignment: .leading, spacing: 3) {
                Text(title)
                    .font(.system(size: 15, weight: .semibold))
                    .lineLimit(1)
                Text("\(sub) · \(it[0].date.formatted(date: .omitted, time: .shortened))")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }

            Spacer(minLength: 4)

            HStack(spacing: 5) {
                if done > 0 { StatusBadge(text: "✓ \(done)", color: .green) }
                if rej > 0 { StatusBadge(text: "✕ \(rej)", color: .orange) }
                if bad > 0 { StatusBadge(text: "! \(bad)", color: .red) }
            }

            Image(systemName: "chevron.down")
                .font(.system(size: 12, weight: .semibold))
                .foregroundStyle(.tertiary)
                .rotationEffect(.degrees(isExpanded ? 180 : 0))
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
        .contentShape(Rectangle())
    }
}

private struct StatusBadge: View {
    let text: String
    let color: Color

    var body: some View {
        Text(text)
            .font(.system(size: 11, weight: .bold, design: .rounded))
            .foregroundStyle(color)
            .padding(.horizontal, 7)
            .padding(.vertical, 3)
            .background(color.opacity(0.14), in: Capsule())
    }
}

struct HistoryRow: View {
    let r: HistoryRecord
    var byPeer = false
    var isNested = false
    var onPreview: ((URL) -> Void)? = nil
    var onDelete: (() -> Void)? = nil

    private var fileURL: URL? {
        guard let rel = r.relPath else { return nil }
        let u = documentsURL().appendingPathComponent(rel)
        return FileManager.default.fileExists(atPath: u.path) ? u : nil
    }

    private var label: String {
        r.text.map { "Текст: " + $0.replacingOccurrences(of: "\n", with: " ").prefix(50) } ?? r.name
    }

    var body: some View {
        HStack(spacing: 12) {
            if !byPeer {
                if r.text != nil {
                    ZStack {
                        RoundedRectangle(cornerRadius: 14, style: .continuous)
                            .fill(Color.accentColor.opacity(0.12))
                            .frame(width: 42, height: 42)
                        Image(systemName: "text.bubble.fill")
                            .font(.system(size: 17, weight: .semibold))
                            .foregroundStyle(Color.accentColor)
                    }
                } else {
                    FileThumb(url: r.isSend ? nil : fileURL, name: r.name, size: 42)
                }
            }

            VStack(alignment: .leading, spacing: 3) {
                Text(byPeer ? r.peer : label)
                    .font(.system(size: 15, weight: .medium))
                    .lineLimit(1)
                Text((byPeer ? label : "\(r.isSend ? "Кому" : "От кого"): \(r.peer)") +
                     " · " + r.date.formatted(date: .omitted, time: .shortened))
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                if let e = r.error {
                    Text(e)
                        .font(.caption)
                        .foregroundStyle(.red)
                        .lineLimit(2)
                }
            }

            Spacer(minLength: 4)

            switch r.status {
            case "rejected":
                StatusBadge(text: "Отклонено", color: .orange)
            case "failed":
                StatusBadge(text: "Ошибка", color: .red)
            case "cancelled":
                StatusBadge(text: "Отменено", color: .orange)
            default:
                if let t = r.text {
                    Button {
                        UIPasteboard.general.string = t
                        Haptics.success()
                    } label: {
                        Image(systemName: "doc.on.doc")
                            .font(.system(size: 14, weight: .semibold))
                            .foregroundStyle(Color.accentColor)
                            .frame(width: 34, height: 34)
                            .background(Color.accentColor.opacity(0.1), in: Circle())
                    }
                    .buttonStyle(.plain)
                } else if let u = fileURL {
                    ShareLink(item: u) {
                        Image(systemName: "square.and.arrow.up")
                            .font(.system(size: 14, weight: .semibold))
                            .foregroundStyle(Color.accentColor)
                            .frame(width: 34, height: 34)
                            .background(Color.accentColor.opacity(0.1), in: Circle())
                    }
                    .buttonStyle(.plain)
                }
            }
        }
        .padding(.horizontal, isNested ? 12 : 14)
        .padding(.vertical, isNested ? 9 : 10)
        .background(
            isNested
                ? RoundedRectangle(cornerRadius: 18, style: .continuous).fill(Color.primary.opacity(0.035))
                : nil
        )
        .contentShape(Rectangle())
        .onTapGesture { if let u = fileURL { onPreview?(u) } }
        .contextMenu {
            if let u = fileURL {
                Button { onPreview?(u) } label: {
                    Label("Открыть", systemImage: "eye")
                }
                ShareLink(item: u) {
                    Label("Поделиться", systemImage: "square.and.arrow.up")
                }
            }
            if let t = r.text {
                Button {
                    UIPasteboard.general.string = t
                    Haptics.success()
                } label: {
                    Label("Скопировать текст", systemImage: "doc.on.doc")
                }
            }
            if let onDelete {
                Divider()
                Button(role: .destructive, action: onDelete) {
                    Label("Удалить", systemImage: "trash")
                }
            }
        }
    }
}

struct RangeCalendar: View {
    @Binding var range: ClosedRange<Date>?
    let marks: Set<Date>
    @Environment(\.dismiss) private var dismiss
    @State private var month = Date()
    @State private var anchor: Date?

    private var cal: Calendar { var c = Calendar.current; c.firstWeekday = 2; return c }
    private var today: Date { cal.startOfDay(for: Date()) }

    private var first: Date { cal.date(from: cal.dateComponents([.year, .month], from: month))! }
    private var cells: [Date?] {
        let lead = (cal.component(.weekday, from: first) - cal.firstWeekday + 7) % 7
        let n = cal.range(of: .day, in: .month, for: first)!.count
        return Array(repeating: nil, count: lead) + (0..<n).map { cal.date(byAdding: .day, value: $0, to: first) }
    }

    private func pick(_ d: Date) {
        if let a = anchor { range = min(a, d)...max(a, d); anchor = nil }
        else { anchor = d; range = d...d }
    }
    private func preset(_ back: Int, _ to: Int = 0) {
        range = cal.date(byAdding: .day, value: -back, to: today)!...cal.date(byAdding: .day, value: -to, to: today)!
        anchor = nil
    }

    var body: some View {
        VStack(spacing: 14) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    Button("Сегодня") { preset(0) }
                    Button("Вчера") { preset(1, 1) }
                    Button("7 дней") { preset(6) }
                    Button("30 дней") { preset(29) }
                }
                .buttonStyle(.bordered)
                .font(.footnote.weight(.medium))
                .padding(.horizontal)
            }

            HStack {
                Button { month = cal.date(byAdding: .month, value: -1, to: month)! } label: {
                    Image(systemName: "chevron.left")
                        .frame(width: 34, height: 34)
                        .background(Color.primary.opacity(0.05), in: Circle())
                }
                .buttonStyle(.plain)

                Spacer()

                Text(first.formatted(.dateTime.month(.wide).year()))
                    .font(.headline)

                Spacer()

                Button { month = cal.date(byAdding: .month, value: 1, to: month)! } label: {
                    Image(systemName: "chevron.right")
                        .frame(width: 34, height: 34)
                        .background(Color.primary.opacity(0.05), in: Circle())
                }
                .buttonStyle(.plain)
            }
            .padding(.horizontal)

            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 0), count: 7), spacing: 6) {
                ForEach(["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"], id: \.self) {
                    Text($0).font(.caption2.weight(.semibold)).foregroundStyle(.secondary)
                }
                ForEach(Array(cells.enumerated()), id: \.offset) { _, d in
                    if let d { dayCell(d) } else { Color.clear.frame(height: 40) }
                }
            }
            .padding(.horizontal, 10)

            HStack {
                Button("Все даты") { range = nil; anchor = nil; dismiss() }
                    .font(.subheadline.weight(.medium))
                Spacer()
                Button("Готово") { dismiss() }
                    .buttonStyle(.borderedProminent)
            }
            .padding(.horizontal)
            Spacer(minLength: 0)
        }
        .padding(.top, 18)
        .onAppear { if let r = range { month = r.upperBound } }
    }

    private func dayCell(_ d: Date) -> some View {
        let inR = range.map { d >= cal.startOfDay(for: $0.lowerBound) && d <= cal.startOfDay(for: $0.upperBound) } ?? false
        let edge = range.map { cal.isDate(d, inSameDayAs: $0.lowerBound) || cal.isDate(d, inSameDayAs: $0.upperBound) } ?? false
        return Button { pick(d) } label: {
            VStack(spacing: 2) {
                Text("\(cal.component(.day, from: d))")
                    .font(.system(size: 15, weight: cal.isDateInToday(d) ? .bold : .regular).monospacedDigit())
                Circle()
                    .fill(marks.contains(d) ? (edge ? Color.white : Color.accentColor) : .clear)
                    .frame(width: 4, height: 4)
            }
            .frame(maxWidth: .infinity, minHeight: 40)
            .foregroundStyle(edge ? Color.white : .primary)
            .background(
                edge ? Color.accentColor : (inR ? Color.accentColor.opacity(0.18) : .clear),
                in: RoundedRectangle(cornerRadius: 14, style: .continuous)
            )
        }
        .buttonStyle(.plain)
    }
}

private extension View {
    func historyCardStyle() -> some View {
        self
            .background(Color.surface, in: RoundedRectangle(cornerRadius: 24, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 24, style: .continuous)
                    .strokeBorder(Color.primary.opacity(0.06), lineWidth: 1)
            )
            .shadow(color: .black.opacity(0.03), radius: 10, x: 0, y: 4)
    }

    @ViewBuilder
    func optionalFilterGlass(isSelected: Bool) -> some View {
        if #available(iOS 26.0, *), isSelected {
            self.glassEffect(.regular.tint(Color.accentColor.opacity(0.35)), in: .rect(cornerRadius: 14))
        } else {
            self
        }
    }

    @ViewBuilder
    func optionalRangeGlass(active: Bool) -> some View {
        if #available(iOS 26.0, *), active {
            self.glassEffect(.regular.tint(Color.accentColor), in: .capsule)
        } else {
            self
        }
    }
}
