# reev_doc_preview

Document previews behind `MdContext.documentPreviewBuilder`. Ported from the web app's preview pane
(previewPaneOfficeContent / Docx / Pptx / Pdf, lib/officeFilePreview.ts).

| Kind | Implementation | Verified |
|---|---|---|
| DOCX | WebView, bundled docx-preview 0.4.0 + jszip 3.10.1 (same render options and fit-to-width as the web) | page in headless Chromium (test/fixtures/sample.docx, ../../docview-selftest.png); Dart adapter NOT run on a device |
| PPTX | WebView, bundled @aiden0z/pptx-renderer 1.2.4 (esbuild IIFE of its browser build, windowed list) | same |
| XLSX | native read-only grid (`parseXlsx` + `SheetGridView`): tabs, column letters, row numbers, dates/percent/bools, RTL cells; values only (no formulas/charts/styles); caps 5000 rows x 200 cols, zip-bomb guards | unit + widget tests |
| PDF | package `reev_pdf_preview` (pdfrx 3.2, PDFium): page nav, zoom, link safety | real PDFium render test (needs `clang` on PATH to build native assets) |
| legacy .doc | not ported (web uses a wasm editor engine); no card exists for it | n/a |

Security posture (same as the image builder): the host reads the bytes (`DocPreviewHost.readFile`, 25 MB cap, optional
size probe before reading); no token or URL reaches a view. WebView: JS only, CSP `default-src 'none'` (no network),
every navigation after the first load refused, bytes passed as <= 256 KiB base64 chunks, links filtered in the page AND again in
Dart (`sanitizeDocumentHref`, port of the TS one): only http(s) reaches `onOpenUrl`, anchors stay in-document.

Wiring:
```dart
MdContext(renderCitations: true, workspacePath: ws, onOpenFile: ...,
  documentPreviewBuilder: (d) => DocumentPreviewPane(
    path: d.link.path, host: host, dark: dark,
    pdfBuilder: pdfPreviewBuilder(host, d.link.path)));   // from reev_pdf_preview
```
Not done: PPTX element selection / reference action bar and PDF export (deferred per design), search in documents.
Third-party licenses are in assets/docview/LICENSE.*.
