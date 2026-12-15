//
//  RootView.swift
//  LocalDrop
//
//  Created by Ablochko on 09.11.2026.
//

import SwiftUI

struct RootView: View {
    @AppStorage("onboarded") private var onboarded = false
    @AppStorage("theme") private var theme = "system"
    @StateObject private var model = LocalDropModel()
    @Environment(\.scenePhase) private var phase
    @State private var tab = 0
    @State private var selection = 0

    var body: some View {
        TabView(selection: $tab) {
            radarTab
            devicesTab
            historyTab
            settingsTab
        }
        .tint(.brand)
        .minimizeTabBar()
        .environmentObject(model)
        .task { if onboarded {model.start()} }
        .fullScreenCover(isPresented: Binding(get:{!onboarded}, set: { _ in })) {
            OnboardingView {onboarded = true; model.start()}.interactiveDismissDisabled()
        }
        .preferredColorScheme(theme == "light" ? .light : theme == "dark" ? .dark : nil)
        .onChange(of: phase) { _, new in
            if new == .active {
                model.refreshDiscovery()
                model.importInbox()
                model.importOutbox()
                model.reloadDevices()
            } else if new == .background {
                model.didEnterBackground()
            }
        }
        .onChange(of: model.inboxArrived) { _, _ in tab = 0 }
        .sheet(item: Binding(get: { model.incoming.first }, set: { _ in })) { req in
            IncomingSheet(req: req) { model.respond(req, $0) }
                .interactiveDismissDisabled()
        }
        .alert("Возможная подмена устройства", isPresented: Binding(
            get: { model.conflictPeer != nil }, set: { if !$0 { model.conflictPeer = nil } })
        ) {
            Button("Отмена", role: .cancel) {}
            Button("Всё равно отправить", role: .destructive) {
                if let p = model.conflictPeer { model.confirmConflict(p) }
            }
        } message: {
            Text("Устройство с таким именем раньше имело другой отпечаток. Это может быть переустановка приложения, а может быть подмена.")
        }
        .overlay(alignment: .top) {
            if let b = model.banner {
                BannerView(b: b) { model.banner = nil }
                    .task(id: b.id) {
                        try? await Task.sleep(for: .seconds(b.copyText == nil ? 4 : 10))
                        if model.banner?.id == b.id { model.banner = nil }
                    }
                    .transition(.move(edge: .top).combined(with: .scale(scale: 0.92)).combined(with: .opacity))
            }
        }
        .animation(.spring(duration: 0.45, bounce: 0.35), value: model.banner?.id)
    }
    
    @ViewBuilder
    private var radarTab: some View {
        ContentView()
            .tabItem {
                tabIcon("dot.radiowaves.left.and.right", isSelected: tab == 0)
            }
            .tag(0)
    }

    @ViewBuilder
    private var devicesTab: some View {
        DevicesView()
            .tabItem {
                tabIcon("laptopcomputer.and.iphone", isSelected: tab == 1)
            }
            .tag(1)
    }

    @ViewBuilder
    private var historyTab: some View {
        HistoryView()
            .tabItem {
                tabIcon("clock", isSelected: tab == 2)
            }
            .tag(2)
    }

    @ViewBuilder
    private var settingsTab: some View {
        SettingsView()
            .tabItem {
                tabIcon("gearshape", rotate: true, isSelected: tab == 3)
            }
            .tag(3)
    }

    @ViewBuilder
    private func tabIcon(_ systemName: String, rotate: Bool = false, isSelected: Bool) -> some View {
        let base = Image(systemName: systemName)
        if #available(iOS 18.0, *) {
            if rotate {
                base.symbolEffect(.rotate.byLayer, options: .nonRepeating, value: isSelected)
            } else {
                base.symbolEffect(.bounce.up.byLayer, options: .nonRepeating, value: isSelected)
            }
        } else {
            base
        }
    }
}
