import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { markdown } from "@codemirror/lang-markdown";
import { syntaxHighlighting, defaultHighlightStyle } from "@codemirror/language";
import { EditorState, StateEffect, StateField, type Extension } from "@codemirror/state";
import {
  Decoration,
  EditorView,
  ViewPlugin,
  drawSelection,
  dropCursor,
  highlightActiveLine,
  highlightSpecialChars,
  keymap,
  lineNumbers,
  rectangularSelection,
  type DecorationSet,
} from "@codemirror/view";
import { forwardRef, useEffect, useImperativeHandle, useMemo, useRef, type ForwardedRef } from "react";
import type { SourceSpan } from "../../shared/contracts/report";
import type { EditorDiagnostic } from "./diagnosticMapping";

export type CodeMirrorReportEditorHandle = {
  scrollToDiagnostic(diagnostic: EditorDiagnostic): void;
  scrollToSpan(span: Pick<SourceSpan, "start" | "end">): void;
};

type CodeMirrorReportEditorProps = {
  source: string;
  diagnostics: EditorDiagnostic[];
  activeBlockSpan?: { start: number; end: number } | null;
  onSourceChange(source: string): void;
  onCursorOffsetChange?(offset: number): void;
};

const setDiagnosticsEffect = StateEffect.define<EditorDiagnostic[]>();
const setActiveBlockEffect = StateEffect.define<{ start: number; end: number } | null>();

const diagnosticField = StateField.define<DecorationSet>({
  create() {
    return Decoration.none;
  },
  update(decorations, transaction) {
    let next = decorations.map(transaction.changes);
    for (const effect of transaction.effects) {
      if (effect.is(setDiagnosticsEffect)) {
        next = buildDiagnosticDecorations(transaction.state, effect.value);
      }
    }
    return next;
  },
  provide(field) {
    return EditorView.decorations.from(field);
  },
});

const activeBlockField = StateField.define<DecorationSet>({
  create() {
    return Decoration.none;
  },
  update(decorations, transaction) {
    let next = decorations.map(transaction.changes);
    for (const effect of transaction.effects) {
      if (effect.is(setActiveBlockEffect)) {
        next = buildActiveBlockDecorations(transaction.state, effect.value);
      }
    }
    return next;
  },
  provide(field) {
    return EditorView.decorations.from(field);
  },
});

function CodeMirrorReportEditorImpl(
  {
    source,
    diagnostics,
    activeBlockSpan,
    onSourceChange,
    onCursorOffsetChange,
  }: CodeMirrorReportEditorProps,
  ref: ForwardedRef<CodeMirrorReportEditorHandle>,
) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const viewRef = useRef<EditorView | null>(null);
  const onChangeRef = useRef(onSourceChange);
  const onCursorOffsetChangeRef = useRef(onCursorOffsetChange);
  onChangeRef.current = onSourceChange;
  onCursorOffsetChangeRef.current = onCursorOffsetChange;

  const extensions = useMemo<Extension[]>(
    () => [
      lineNumbers(),
      highlightSpecialChars(),
      history(),
      drawSelection(),
      dropCursor(),
      rectangularSelection(),
      highlightActiveLine(),
      markdown(),
      syntaxHighlighting(defaultHighlightStyle, { fallback: true }),
      diagnosticField,
      activeBlockField,
      diagnosticTooltipPlugin,
      keymap.of([...defaultKeymap, ...historyKeymap]),
      EditorView.lineWrapping,
      EditorView.updateListener.of((update) => {
        if (update.docChanged) {
          onChangeRef.current(update.state.doc.toString());
        }
        if (update.selectionSet || update.focusChanged || update.docChanged) {
          onCursorOffsetChangeRef.current?.(update.state.selection.main.head);
        }
      }),
      EditorView.theme({
        "&": {
          backgroundColor: "#fbfcfd",
          color: "#16212f",
          height: "100%",
        },
        "&.cm-focused": {
          outline: "2px solid #2f6f9f",
          outlineOffset: "-2px",
        },
        ".cm-content": {
          caretColor: "#0f5f7a",
          fontFamily: '"SFMono-Regular", "Menlo", monospace',
          fontSize: "13px",
          lineHeight: "1.6",
          padding: "16px 0 56px",
        },
        ".cm-gutters": {
          backgroundColor: "#eef3f5",
          borderRight: "1px solid #d4dde2",
          color: "#637484",
        },
        ".cm-line": {
          padding: "0 16px",
        },
        ".cm-activeLine": {
          backgroundColor: "#dff0f5",
        },
        ".cm-activeLineGutter": {
          backgroundColor: "#deebef",
          color: "#17384a",
        },
        ".cm-selectionBackground": {
          backgroundColor: "#9ed0e4 !important",
        },
        ".cm-scroller": {
          overflow: "auto",
          scrollPaddingBlock: "56px",
        },
        ".cm-matchingBracket, .cm-nonmatchingBracket": {
          backgroundColor: "#fff1b8",
          color: "#16212f",
        },
      }),
    ],
    [],
  );

  useImperativeHandle(
    ref,
    () => ({
      scrollToDiagnostic(diagnostic) {
        const offset = scrollEditorToSpan(viewRef.current, diagnostic.reportSpan);
        if (offset !== null) {
          onCursorOffsetChangeRef.current?.(offset);
        }
      },
      scrollToSpan(span) {
        const offset = scrollEditorToSpan(viewRef.current, span);
        if (offset !== null) {
          onCursorOffsetChangeRef.current?.(offset);
        }
      },
    }),
    [],
  );

  useEffect(() => {
    if (!hostRef.current) {
      return;
    }

    const view = new EditorView({
      parent: hostRef.current,
      state: EditorState.create({
        doc: source,
        extensions,
      }),
    });
    viewRef.current = view;
    onCursorOffsetChangeRef.current?.(view.state.selection.main.head);

    return () => {
      view.destroy();
      viewRef.current = null;
    };
  }, [extensions]);

  useEffect(() => {
    const view = viewRef.current;
    if (!view || view.state.doc.toString() === source) {
      return;
    }

    view.dispatch({
      changes: {
        from: 0,
        to: view.state.doc.length,
        insert: source,
      },
    });
  }, [source]);

  useEffect(() => {
    const view = viewRef.current;
    if (!view) {
      return;
    }

    view.dispatch({
      effects: setDiagnosticsEffect.of(diagnostics),
    });
  }, [diagnostics]);

  useEffect(() => {
    const view = viewRef.current;
    if (!view) {
      return;
    }

    view.dispatch({
      effects: setActiveBlockEffect.of(activeBlockSpan ?? null),
    });
  }, [activeBlockSpan]);

  return <div className="source-editor" ref={hostRef} />;
}

export const CodeMirrorReportEditor = forwardRef(CodeMirrorReportEditorImpl);

function scrollEditorToSpan(
  view: EditorView | null,
  span: Pick<SourceSpan, "start" | "end">,
): number | null {
  if (!view) {
    return null;
  }

  const from = clampRangeStart(span.start, view.state.doc.length);
  const to = clampRangeEnd(Math.max(span.end, from + 1), from, view.state.doc.length);

  view.dispatch({
    selection: { anchor: from, head: to },
    effects: EditorView.scrollIntoView(from, { y: "center" }),
  });
  view.focus();
  return from;
}

function buildDiagnosticDecorations(state: EditorState, diagnostics: EditorDiagnostic[]): DecorationSet {
  const decorations = diagnostics.flatMap((diagnostic) => {
    const from = clampRangeStart(diagnostic.reportSpan.start, state.doc.length);
    const to = clampRangeEnd(Math.max(diagnostic.reportSpan.end, from + 1), from, state.doc.length);
    const className = `cm-diagnostic cm-diagnostic-${diagnostic.severity}`;
    const mark = Decoration.mark({
      class: className,
      attributes: {
        title: `${diagnostic.code}: ${diagnostic.message}`,
      },
    }).range(from, to);

    return [mark];
  });

  return Decoration.set(decorations, true);
}

function buildActiveBlockDecorations(
  state: EditorState,
  span: { start: number; end: number } | null,
): DecorationSet {
  if (!span) {
    return Decoration.none;
  }

  const from = clampRangeStart(span.start, state.doc.length);
  const to = clampRangeEnd(span.end, from, state.doc.length);
  const decorations = [];
  const firstLine = state.doc.lineAt(from);
  const lastLine = state.doc.lineAt(to);

  for (let lineNumber = firstLine.number; lineNumber <= lastLine.number; lineNumber += 1) {
    const line = state.doc.line(lineNumber);
    decorations.push(
      Decoration.line({
        class: "cm-active-block-line",
      }).range(line.from),
    );
  }

  return Decoration.set(decorations, true);
}

function clampRangeStart(position: number, docLength: number): number {
  if (docLength === 0) {
    return 0;
  }

  return Math.max(0, Math.min(position, docLength - 1));
}

function clampRangeEnd(position: number, from: number, docLength: number): number {
  return Math.max(from + 1, Math.min(position, docLength));
}

const diagnosticTooltipPlugin = ViewPlugin.fromClass(
  class {
    constructor(view: EditorView) {
      view.dom.setAttribute("data-diagnostic-surface", "true");
    }
  },
);
