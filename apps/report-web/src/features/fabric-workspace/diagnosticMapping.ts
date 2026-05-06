import type { CompileReportResponse, Diagnostic, SourceSpan } from "../../shared/contracts/report";

export type EditorDiagnostic = Diagnostic & {
  reportSpan: SourceSpan;
};

export function diagnosticsForReportSource(
  source: string,
  result: CompileReportResponse | null,
): EditorDiagnostic[] {
  if (!result) {
    return [];
  }

  const reportDiagnostics = result.diagnostics
    .filter((diagnostic) => diagnostic.code.startsWith("report."))
    .map((diagnostic) => withReportSpan(diagnostic, diagnostic.span))
    .filter((diagnostic): diagnostic is EditorDiagnostic => Boolean(diagnostic));

  const blockDiagnostics = result.blocks.flatMap((compiled) => {
    if (compiled.kind === "unsupported") {
      return [];
    }

    const contentStart = findBlockContentStart(source, compiled.block.source, compiled.block.span.start);
    return compiled.result.diagnostics
      .map((diagnostic) => {
        const reportSpan = diagnostic.span
          ? offsetBlockSpan(diagnostic.span, contentStart)
          : compiled.block.span;
        return withReportSpan(diagnostic, reportSpan);
      })
      .filter((diagnostic): diagnostic is EditorDiagnostic => Boolean(diagnostic));
  });

  return [...reportDiagnostics, ...blockDiagnostics];
}

function findBlockContentStart(source: string, blockSource: string, searchStart: number): number {
  const normalizedBlockSource = blockSource.trim();
  if (!normalizedBlockSource) {
    return searchStart;
  }

  const index = source.indexOf(normalizedBlockSource, searchStart);
  return index >= 0 ? index : searchStart;
}

function offsetBlockSpan(span: SourceSpan, contentStart: number): SourceSpan {
  return {
    ...span,
    start: contentStart + span.start,
    end: contentStart + span.end,
  };
}

function withReportSpan(diagnostic: Diagnostic, reportSpan?: SourceSpan | null): EditorDiagnostic | null {
  if (!reportSpan) {
    return null;
  }

  return {
    ...diagnostic,
    reportSpan: normalizeSpan(reportSpan),
  };
}

function normalizeSpan(span: SourceSpan): SourceSpan {
  if (span.end > span.start) {
    return span;
  }

  return {
    ...span,
    end: span.start + 1,
  };
}
