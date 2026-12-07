---
name: document-processing
description: Read, extract, and generate documents — PDF, Word (docx), Excel (xlsx), PowerPoint (pptx), CSV, and plain text — from the command line. Use when the user shares a document, asks to extract data from a PDF/report/spreadsheet, or wants a generated document.
---

# Document Processing

## Read/extract (prefer CLI tools; install into the environment, not globally)

| Format | Extract text | Notes |
| --- | --- | --- |
| PDF | `pdftotext -layout in.pdf out.txt` (poppler) | `-layout` keeps tables readable. Scanned PDFs need OCR (`tesseract`). Page ranges: `-f N -l M`. |
| PDF forms/data | `pdfplumber` (python) | Best for tables: `page.extract_tables()`. |
| Word .docx | `pandoc in.docx -t markdown -o out.md` | Or python-docx for structured reads; .docx is a zip of XML — `unzip -p in.docx word/document.xml` works without tools. |
| Excel .xlsx | `openpyxl` / `python3 -c` script | Read values with `data_only=True` (else formulas). Big files: `read_only=True`. CSV export: `in2csv` or openpyxl loop. |
| PowerPoint .pptx | python-pptx | Slide-by-slide text extraction. |
| CSV/TSV | read directly | Check encoding (utf-8 vs utf-8-sig for Excel exports); sniff the delimiter. |

- Never assume a document's structure: first run a cheap probe (file size, page count `pdfinfo`, sheet names) and show the user what you found before bulk extraction.
- Large PDFs: extract per page range; don't load hundreds of pages into context — extract to a file, grep it, read targeted parts.
- Tables from PDFs are approximate — verify row counts against the visual layout when numbers matter.

## Generate

- **Markdown-first**: unless the user needs a specific binary format, produce markdown — it's readable everywhere.
- Word/docx: `pandoc report.md -o report.docx` (use a reference doc for styling).
- Excel: openpyxl — write headers, freeze panes, set column widths; numbers as numbers (not strings) so the user can compute.
- PDF: pandoc → PDF needs LaTeX; simpler path is HTML → print, or reportlab for programmatic generation.
- Charts inside documents: prefer generating a table plus a small chart image (matplotlib) rather than fighting layout.

## Office/Microsoft specifics

- .docx/.xlsx/.pptx are ZIP+XML: any tool can read them even without dedicated libraries (`unzip -l file.docx`).
- Excel dates are serial numbers with a 1900 epoch — convert with `openpyxl` utilities, don't hand-roll.
- Excel CSV exports: utf-8-sig BOM, embedded commas in quotes, sometimes semicolon delimiters (locale) — always verify before parsing.
- Never modify a user's original file: copy, transform, write alongside.
