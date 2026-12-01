//
//  FileThumb.swift
//  LocalDrop
//
//  Created by Ablochko on 01.12.2026.
//

import SwiftUI
import QuickLookThumbnailing
import UniformTypeIdentifiers

func fileSymbol(_ name: String) -> (String, Color) {
    let ext = (name as NSString).pathExtension.lowercased()
    guard let t = UTType(filenameExtension: ext) else { return ("doc.fill", .gray) }
    if t.conforms(to: .image) { return ("photo.fill", .green) }
    if t.conforms(to: .movie) || t.conforms(to: .video) { return ("film.fill", .red) }
    if t.conforms(to: .audio) { return ("music.note", .orange) }
    if t.conforms(to: .pdf) { return ("doc.richtext.fill", .red) }
    if t.conforms(to: .archive) { return ("archivebox.fill", .purple) }
    if t.conforms(to: .spreadsheet) { return ("tablecells.fill", .green) }
    if t.conforms(to: .sourceCode) { return ("chevron.left.forwardslash.chevron.right", .cyan) }
    if t.conforms(to: .text) { return ("doc.text.fill", .gray) }
    return ("doc.fill", .blue)
}

struct FileThumb: View {
    let url: URL?
    let name: String
    var size: CGFloat = 40
    @State private var image: UIImage?

    var body: some View {
        Group {
            if let image {
                Image(uiImage: image).resizable().scaledToFill()
                    .frame(width: size, height: size).clipShape(RoundedRectangle(cornerRadius: size * 0.25, style: .continuous))
            } else {
                let s = fileSymbol(name)
                Image(systemName: s.0).font(.system(size: size * 0.45)).foregroundStyle(s.1)
                    .frame(width: size, height: size)
                    .background(s.1.opacity(0.16), in: RoundedRectangle(cornerRadius: size * 0.25, style: .continuous))
            }
        }
        .task(id: url) {
            guard let url else { return }
            let req = QLThumbnailGenerator.Request(fileAt: url, size: CGSize(width: size, height: size),
                                                   scale: UIScreen.main.scale, representationTypes: .thumbnail)
            if let rep = try? await QLThumbnailGenerator.shared.generateBestRepresentation(for: req) {
                image = rep.uiImage
            }
        }
    }
}

struct IncomingPreviewView: View {
    let preview: String?
    let name: String
    var body: some View {
        if let p = preview, p.hasPrefix("img:"), let d = Data(base64Encoded: String(p.dropFirst(4))), let img = UIImage(data: d) {
            Image(uiImage: img).resizable().scaledToFit().frame(maxHeight: 150)
                .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
        } else if let p = preview, p.hasPrefix("txt:") {
            Text(String(p.dropFirst(4))).font(.system(.caption, design: .monospaced)).lineLimit(6)
                .frame(maxWidth: .infinity, alignment: .leading)
        } else {
            FileThumb(url: nil, name: name, size: 64)
        }
    }
}
