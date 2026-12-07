// اختبار نهاي إلى-نهاية عبر InMemoryTransport (نمط node-repl-host) —
// يتحقق: tools/list + إنشاء ملفات حقيقية (docx/xlsx/pptx/pdf) + قراءتها.
import { Client, InMemoryTransport } from "@modelcontextprotocol/client";
import { mkdtempSync, readFileSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { buildOfficeServer } from "../src/server.js";

async function main(): Promise<void> {
  const workdir = mkdtempSync(join(tmpdir(), "office-tools-smoke-"));
  process.env.ZCODE_WORKSPACE_ROOT = workdir;
  const server = buildOfficeServer();
  const client = new Client({ name: "office-smoke", version: "0.1.0" });
  const [clientTransport, serverTransport] = InMemoryTransport.createLinkedPair();
  await server.connect(serverTransport);
  await client.connect(clientTransport);
  // التقاط الإطار الخام القادم من الخادم قبل تحقق العميل
  const rawOnMessage = clientTransport.onmessage;
  clientTransport.onmessage = (message) => {
    if ("result" in message && (message as { id?: number }).id !== undefined) {
      console.error("SERVER FRAME:", JSON.stringify(message, null, 0));
    }
    rawOnMessage(message);
  };

  const tools = await client.listTools();
  const names = tools.tools.map((tool) => tool.name);
  console.log("TOOLS:", names.join(", "));
  if (names.length < 9) throw new Error(`expected >=9 tools, got ${names.length}`);

  const call = async (name: string, args: Record<string, unknown>): Promise<string> => {
    let result: unknown;
    try {
      result = await client.callTool({ name, arguments: args });
    } catch (error) {
      throw new Error(
        `${name} transport error: ${String(error)} | ${JSON.stringify((error as { data?: unknown }).data ?? null).slice(0, 600)}`,
      );
    }
    const isError = (result as { isError?: boolean }).isError === true;
    const text = (result as { content?: { type: string; text: string }[] }).content
      ?.map((block) => block.text ?? JSON.stringify(block))
      .join("\n") ?? "";
    if (isError) throw new Error(`${name} failed: ${text.slice(0, 400)}`);
    return text;
  };

  const docxText = await call("create_docx", {
    path: "doc/report.docx",
    title: "تقرير تجريبي",
    blocks: [
      { type: "heading", level: 1, text: "المقدمة" },
      { type: "paragraph", text: "هذا ملف وورد أُنشئ داخل التطبيق بالكامل." },
      { type: "table", headers: ["البند", "القيمة"], rows: [["أ", "1"], ["ب", "2"]] },
    ],
  });
  console.log("docx:", docxText);
  if (!existsSync(join(workdir, "doc/report.docx"))) throw new Error("docx missing");

  const xlsxText = await call("create_xlsx", {
    path: "data/sheet.xlsx",
    sheets: [
      {
        name: "المبيعات",
        rows: [
          [{ value: "الشهر", bold: true, fill: "388CFF" }, { value: "الإيراد", bold: true, fill: "388CFF" }],
          ["يناير", 1000],
          ["فبراير", 1500],
        ],
        freezeHeader: true,
      },
    ],
  });
  console.log("xlsx:", xlsxText);

  const readBack = await call("read_xlsx", { path: "data/sheet.xlsx" });
  console.log("xlsx-read:", readBack.split("\n")[0]);

  const pptxText = await call("create_pptx", {
    path: "deck/pres.pptx",
    slides: [
      { title: "العنوان الرئيسي", bullets: [{ text: "نقطة أولى" }, { text: "نقطة ثانية", level: 1 }] },
    ],
  });
  console.log("pptx:", pptxText);

  const pdfText = await call("create_pdf", {
    path: "doc/out.pdf",
    pages: [
      {
        blocks: [
          { type: "text", text: "Hello PDF", sizePt: 18, bold: true },
          { type: "text", text: "مرحبا بالعالم من التطبيق", sizePt: 14, align: "right", y: 700 },
        ],
      },
    ],
  });
  console.log("pdf:", pdfText);

  const outline = await call("read_docx_outline", { path: "doc/report.docx" });
  console.log("docx-outline:", outline.split("\n")[0]);

  console.log("SMOKE ALL GREEN");
  await client.close();
}

void main().catch((error) => {
  console.error("SMOKE FAIL:", error instanceof Error ? error.message : String(error));
  process.exit(1);
});
