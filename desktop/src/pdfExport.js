// Professional PDF report ("Aufmaß / Flächenberechnung") built with jsPDF.
// Uses the same calculation functions as the project page, passed in via `calc`.
import { jsPDF } from "jspdf";
import { autoTable } from "jspdf-autotable";

const BLUE = [37, 99, 235];
const NAVY = [15, 23, 42];
const GRAY = [100, 116, 139];
const LIGHT = [241, 245, 249];
const BORDER = [226, 232, 240];
const RED = [185, 28, 28];
const GREEN = [21, 128, 61];

const MARGIN = 18;

const num = (v, digits = 2) =>
  v == null || Number.isNaN(v)
    ? "–"
    : Number(v).toLocaleString("de-DE", {
        minimumFractionDigits: digits,
        maximumFractionDigits: digits,
      });
const minus = (v) => (v > 0 ? `–${num(v)}` : num(0));
const opt = (v) => (v == null || v === 0 ? "–" : num(v));

const COMPANY = {
  logo: "H & G",
  name: "Thermo-Bau GmbH",
  address: "Mittelstr. 99, D-40721 Hilden",
};

// "H & G" monogram (placeholder until the real logo file is available)
function drawLogo(doc, x, y, size) {
  doc.setFillColor(...BLUE);
  doc.roundedRect(x, y, size, size, 1.8, 1.8, "F");
  doc.setFont("helvetica", "bold");
  doc.setFontSize(10.5);
  doc.setTextColor(255, 255, 255);
  doc.text(COMPANY.logo, x + size / 2, y + size / 2 + 1.3, { align: "center" });
}

function header(doc, project, pageWidth) {
  drawLogo(doc, MARGIN, 13, 13);
  doc.setFont("helvetica", "bold");
  doc.setFontSize(13);
  doc.setTextColor(...NAVY);
  doc.text(COMPANY.name, MARGIN + 16, 19);
  doc.setFont("helvetica", "normal");
  doc.setFontSize(8.5);
  doc.setTextColor(...GRAY);
  doc.text(COMPANY.address, MARGIN + 16, 24);

  doc.setDrawColor(...BLUE);
  doc.setLineWidth(0.6);
  doc.line(MARGIN, 30, pageWidth - MARGIN, 30);
}

function footer(doc, project, created, pageWidth, pageHeight) {
  const total = doc.getNumberOfPages();
  for (let i = 1; i <= total; i++) {
    doc.setPage(i);
    if (i > 1) header(doc, project, pageWidth);
    doc.setDrawColor(...BORDER);
    doc.setLineWidth(0.3);
    doc.line(MARGIN, pageHeight - 14, pageWidth - MARGIN, pageHeight - 14);
    doc.setFont("helvetica", "normal");
    doc.setFontSize(7.5);
    doc.setTextColor(...GRAY);
    doc.text(`${project.name} · Erstellt am ${created}`, MARGIN, pageHeight - 9);
    doc.text(`Seite ${i} von ${total}`, pageWidth - MARGIN, pageHeight - 9, { align: "right" });
  }
}

function sectionTitle(doc, y, text, color, pageHeight) {
  if (y > pageHeight - 50) {
    doc.addPage();
    y = 40;
  }
  doc.setFillColor(...color);
  doc.rect(MARGIN, y - 3.6, 1.2, 4.6, "F");
  doc.setFont("helvetica", "bold");
  doc.setFontSize(10);
  doc.setTextColor(...NAVY);
  doc.text(text, MARGIN + 3.5, y);
  return y + 3;
}

// Let the sum label run across the empty cells next to it.
function spanLabel(row) {
  let n = 1;
  while (n < row.length && row[n] === "") n++;
  return [{ content: row[0], colSpan: n }, ...row.slice(n)];
}

// Fixed column widths: first column (name) takes the rest, every number
// column has the same width; header, values and sum are right-aligned in it.
function table(doc, startY, color, head, body, foot) {
  const total = doc.internal.pageSize.getWidth() - 2 * MARGIN;
  const numCols = head.length - 1;
  const numW = numCols >= 6 ? 19.5 : 23;
  const columnStyles = { 0: { cellWidth: total - numCols * numW } };
  for (let i = 1; i <= numCols; i++) columnStyles[i] = { cellWidth: numW, halign: "right" };
  autoTable(doc, {
    tableWidth: total,
    startY,
    head: [head],
    body,
    foot: foot ? [spanLabel(foot)] : undefined,
    margin: { left: MARGIN, right: MARGIN, top: 38, bottom: 22 },
    theme: "plain",
    styles: {
      font: "helvetica",
      fontSize: 8.5,
      textColor: NAVY,
      cellPadding: { top: 2.2, bottom: 2.2, left: 2.5, right: 2.5 },
      lineColor: BORDER,
      lineWidth: { bottom: 0.2 },
    },
    headStyles: {
      fillColor: LIGHT,
      textColor: GRAY,
      fontStyle: "bold",
      fontSize: 7.5,
      lineWidth: { bottom: 0.4 },
      lineColor: color,
    },
    footStyles: {
      fillColor: [255, 255, 255],
      textColor: NAVY,
      fontStyle: "bold",
      lineWidth: { top: 0.4 },
      lineColor: color,
    },
    columnStyles,
    showFoot: "lastPage",
    didParseCell: (data) => {
      if (data.column.index > 0) data.cell.styles.halign = "right";
    },
  });
  return doc.lastAutoTable.finalY + 9;
}

export function buildProjectPdf(project, calc, LEIBUNG_TYPES) {
  const doc = new jsPDF({ unit: "mm", format: "a4" });
  const pageWidth = doc.internal.pageSize.getWidth();
  const pageHeight = doc.internal.pageSize.getHeight();
  const created = new Date().toLocaleDateString("de-DE", {
    day: "2-digit", month: "2-digit", year: "numeric",
  });
  doc.setProperties({ title: `B. V. – ${project.name}`, creator: COMPANY.name });

  header(doc, project, pageWidth);

  // Title block: "B. V. – <Projektname>"
  doc.setFont("helvetica", "bold");
  doc.setFontSize(20);
  doc.setTextColor(...NAVY);
  const title = doc.splitTextToSize(`B. V. – ${project.name}`, pageWidth - 2 * MARGIN).slice(0, 2);
  doc.text(title, MARGIN, 45);
  let ty = 45 + (title.length - 1) * 8.5;
  const info = [
    ["Erstellt am", created],
    ["Bereiche", String(project.pages.length)],
  ];
  info.forEach(([k, v], i) => {
    const x = MARGIN + i * 55;
    doc.setFont("helvetica", "normal");
    doc.setTextColor(...GRAY);
    doc.setFontSize(9.5);
    doc.text(k, x, ty + 11);
    doc.setTextColor(...NAVY);
    doc.setFontSize(13);
    doc.setFont("helvetica", "bold");
    doc.text(v, x, ty + 17.5);
  });
  doc.setFont("helvetica", "normal");

  let y = ty + 32;

  project.pages.forEach((page, idx) => {
    // Page (Bereich) heading
    if (y > pageHeight - 60) {
      doc.addPage();
      y = 40;
    }
    doc.setFillColor(...NAVY);
    doc.roundedRect(MARGIN, y - 5.5, pageWidth - 2 * MARGIN, 9, 1.2, 1.2, "F");
    doc.setFont("helvetica", "bold");
    doc.setFontSize(10.5);
    doc.setTextColor(255, 255, 255);
    doc.text(`${idx + 1}. ${page.name}`, MARGIN + 4, y);
    y += 12;

    const windows = calc.windowsOf(page, "standard");
    const balkon = calc.windowsOf(page, "balkon");
    const empty =
      page.walls.length + page.windows.length + page.extras.length === 0;
    if (empty) {
      doc.setFont("helvetica", "italic");
      doc.setFontSize(9);
      doc.setTextColor(...GRAY);
      doc.text("Keine Einträge vorhanden.", MARGIN, y);
      y += 10;
    }

    if (page.walls.length > 0) {
      y = sectionTitle(doc, y, "Wandflächen", BLUE, pageHeight);
      y = table(
        doc, y, BLUE,
        ["Bezeichnung", "Breite (m)", "Höhe (m)", "Anzahl", "Fläche (m²)"],
        page.walls.map((w) => [w.name, num(w.width), num(w.height), String(w.count), num(calc.calcWallArea(w))]),
        ["Summe Wandflächen", "", "", "", num(calc.getTotalWallArea(page))],
      );
    }

    if (windows.length > 0) {
      y = sectionTitle(doc, y, "Fenster", [217, 119, 6], pageHeight);
      y = table(
        doc, y, [217, 119, 6],
        ["Bezeichnung", "Breite (m)", "Höhe (m)", "m²/Stk.", "Anzahl", "Abzug (m²)"],
        windows.map((w) => {
          const single = calc.windowSingleArea(w);
          return [w.name, num(w.width), num(w.height), num(single), String(w.count),
            single <= 2.5 ? "0,00 *" : minus(calc.calcWindowArea(w))];
        }),
        ["Summe Abzug Fenster", "", "", "", "", minus(calc.getWindowDeduction(page, "standard"))],
      );
    }

    if (balkon.length > 0) {
      y = sectionTitle(doc, y, "Balkonfenster", [8, 145, 178], pageHeight);
      y = table(
        doc, y, [8, 145, 178],
        ["Bezeichnung", "Breite", "Höhe", "– Breite 2", "– Höhe 2", "m²/Stk.", "Anz.", "Abzug (m²)"],
        balkon.map((w) => {
          const single = calc.windowSingleArea(w);
          return [w.name, num(w.width), num(w.height), opt(w.width2), opt(w.height2), num(single),
            String(w.count), single <= 2.5 ? "0,00 *" : minus(calc.calcWindowArea(w))];
        }),
        ["Summe Abzug Balkonfenster", "", "", "", "", "", "", minus(calc.getWindowDeduction(page, "balkon"))],
      );
    }

    LEIBUNG_TYPES.forEach((lt) => {
      const rows = calc.extrasOf(page, lt.type);
      if (rows.length === 0) return;
      y = sectionTitle(doc, y, lt.title, [5, 150, 105], pageHeight);
      y = table(
        doc, y, [5, 150, 105],
        ["Bezeichnung", "Breite (m)", "Höhe (m)", "Höhe 2 (m)", "Anzahl", "Länge (lfm)"],
        rows.map((e) => [e.name, opt(e.width), opt(e.height), opt(e.height2 ?? e.height),
          String(e.count), num(calc.calcExtraArea(e))]),
        [`Summe ${lt.title}`, "", "", "", "", num(calc.getTotalLeibung(page, lt.type))],
      );
    });

    // Bereichs-Ergebnis
    if (!empty) {
      const boxW = 82;
      const x = pageWidth - MARGIN - boxW;
      const lines = [
        ["Wandflächen", `${num(calc.getTotalWallArea(page))} m²`, NAVY],
        ["Abzug Fenster", `${minus(calc.getTotalWindowDeduction(page))} m²`, RED],
      ];
      const h = 8 + lines.length * 5.5 + 9;
      if (y - 4 + h > pageHeight - 17) {
        doc.addPage();
        y = 40;
      }
      doc.setFillColor(...LIGHT);
      doc.roundedRect(x, y - 4, boxW, h, 1.5, 1.5, "F");
      doc.setFontSize(8.5);
      lines.forEach(([k, v, c], i) => {
        doc.setFont("helvetica", "normal");
        doc.setTextColor(...GRAY);
        doc.text(k, x + 4, y + 2 + i * 5.5);
        doc.setTextColor(...c);
        doc.text(v, x + boxW - 4, y + 2 + i * 5.5, { align: "right" });
      });
      const ty = y + 2 + lines.length * 5.5 + 3;
      doc.setDrawColor(...BORDER);
      doc.line(x + 4, ty - 3.5, x + boxW - 4, ty - 3.5);
      doc.setFont("helvetica", "bold");
      doc.setFontSize(10);
      doc.setTextColor(...BLUE);
      doc.text(`Ergebnis ${page.name}`.slice(0, 30), x + 4, ty + 1.5);
      doc.text(`${num(calc.getPageTotal(page))} m²`, x + boxW - 4, ty + 1.5, { align: "right" });
      y += h + 10;
    }
  });

  // Zusammenfassung (Übersicht, Gesamtergebnis, Hinweise) bleibt zusammen auf einer Seite
  const needed = 20 + project.pages.length * 7.5 + 12 + 82;
  if (y + needed > pageHeight - 22) {
    doc.addPage();
    y = 44;
  }
  const W = pageWidth - 2 * MARGIN;
  doc.setFont("helvetica", "bold");
  doc.setFontSize(14);
  doc.setTextColor(...NAVY);
  doc.text("Zusammenfassung", MARGIN, y);
  y += 5;
  y = table(
    doc, y, BLUE,
    ["Bereich", "Wandflächen (m²)", "Abzug Fenster (m²)", "Ergebnis (m²)"],
    project.pages.map((p, i) => [
      `${i + 1}. ${p.name}`,
      num(calc.getTotalWallArea(p)),
      minus(calc.getTotalWindowDeduction(p)),
      num(calc.getPageTotal(p)),
    ]),
    [
      "Gesamt",
      num(project.pages.reduce((a, p) => a + calc.getTotalWallArea(p), 0)),
      minus(project.pages.reduce((a, p) => a + calc.getTotalWindowDeduction(p), 0)),
      num(calc.getProjectTotal()),
    ],
  ) - 2;
  doc.setFillColor(...BLUE);
  doc.roundedRect(MARGIN, y, W, 30, 2, 2, "F");
  doc.setFont("helvetica", "normal");
  doc.setFontSize(8);
  doc.setTextColor(219, 234, 254);
  doc.text("GESAMTFLÄCHE ZUR ABRECHNUNG", MARGIN + 6, y + 9);
  doc.setFontSize(8.5);
  doc.text("Alle Bereiche, Wandflächen abzüglich Fenster > 2,5 m²", MARGIN + 6, y + 14);
  doc.setFont("helvetica", "bold");
  doc.setFontSize(24);
  doc.setTextColor(255, 255, 255);
  doc.text(`${num(calc.getProjectTotal())} m²`, MARGIN + W - 6, y + 19.5, { align: "right" });
  y += 36;

  // Leibungen totals
  const cardW = (W - 6) / 2;
  LEIBUNG_TYPES.forEach((lt, i) => {
    const x = MARGIN + i * (cardW + 6);
    doc.setFillColor(236, 253, 245);
    doc.roundedRect(x, y, cardW, 16, 1.5, 1.5, "F");
    doc.setFont("helvetica", "normal");
    doc.setFontSize(7.5);
    doc.setTextColor(4, 120, 87);
    doc.text(lt.title.toUpperCase(), x + 4, y + 6);
    doc.setFont("helvetica", "bold");
    doc.setFontSize(12);
    doc.setTextColor(...GREEN);
    doc.text(`${num(calc.getProjectLeibung(lt.type))} lfm`, x + cardW - 4, y + 12, { align: "right" });
  });
  y += 24;

  // Notes
  doc.setFont("helvetica", "normal");
  doc.setFontSize(7.5);
  doc.setTextColor(...GRAY);
  const notes = [
    "* Fenster und Balkonfenster mit einer Fläche bis 2,5 m² pro Stück werden nicht abgezogen, da keine zusätzliche Isolierung nötig ist. Größere Fenster werden vollständig von der Wandfläche abgezogen.",
    "Balkonfenster: Fläche pro Stück = Breite × Höhe – Breite 2 × Höhe 2.",
    "Leibungen in laufenden Metern: (Höhe + Breite + Höhe 2) × Anzahl. Ist Höhe 2 leer, wird Höhe verwendet. Leibungen sind nicht in der Gesamtfläche enthalten.",
  ];
  notes.forEach((n) => {
    const lines = doc.splitTextToSize(n, W);
    doc.text(lines, MARGIN, y);
    y += lines.length * 3.2 + 1.2;
  });

  footer(doc, project, created, pageWidth, pageHeight);
  return doc;
}
