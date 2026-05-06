import { useEffect, useState, type MouseEvent } from "react";
import type { FigureArtifactV1 } from "../../shared/contracts/report";
import { loadFigureOutEngine } from "../wasm-loader/engines/figureoutEngine";

type SvgStaticFigurePreviewProps = {
  artifact: FigureArtifactV1;
};

type SvgRenderResponse = {
  svg?: string;
  error?: string;
};

type FigureSizePreset = "standard" | "wide" | "tall";

type SelectedFigureMark = {
  atomId?: string;
  metricKey?: string;
  seriesKey?: string;
  semanticUnitId?: string;
  x?: string;
};

type HoveredFigureMark = SelectedFigureMark & {
  clientX: number;
  clientY: number;
};

const FIGURE_SIZE_PRESETS: Record<FigureSizePreset, { label: string; width: number; height: number }> = {
  standard: { label: "4:3", width: 760, height: 520 },
  wide: { label: "Wide", width: 900, height: 520 },
  tall: { label: "Tall", width: 760, height: 620 },
};

export function SvgStaticFigurePreview({ artifact }: SvgStaticFigurePreviewProps) {
  const [sizePreset, setSizePreset] = useState<FigureSizePreset>("standard");
  const [selectedMark, setSelectedMark] = useState<SelectedFigureMark | null>(null);
  const [hoveredMark, setHoveredMark] = useState<HoveredFigureMark | null>(null);
  const [state, setState] = useState<
    | { status: "loading" }
    | { status: "ready"; svg: string }
    | { status: "failed"; message: string }
  >({ status: "loading" });
  const renderSize = FIGURE_SIZE_PRESETS[sizePreset];

  useEffect(() => {
    let cancelled = false;
    setState({ status: "loading" });
    setSelectedMark(null);
    setHoveredMark(null);

    loadFigureOutEngine()
      .then((engine) => {
        const response = JSON.parse(
          engine.render_figure_svg_json(
            JSON.stringify({
              artifact,
              options: { width: renderSize.width, height: renderSize.height, size_preset: sizePreset },
            }),
          ),
        ) as SvgRenderResponse;
        if (cancelled) {
          return;
        }
        if (response.error) {
          setState({ status: "failed", message: response.error });
        } else {
          setState({ status: "ready", svg: response.svg ?? "" });
        }
      })
      .catch((caught) => {
        if (!cancelled) {
          setState({ status: "failed", message: caught instanceof Error ? caught.message : String(caught) });
        }
      });

    return () => {
      cancelled = true;
    };
  }, [artifact, renderSize.height, renderSize.width]);

  const toolbar = (
    <div className="svg-static-figure-toolbar">
      <div className="segmented-control" aria-label="Figure size">
        {Object.entries(FIGURE_SIZE_PRESETS).map(([key, preset]) => (
          <button
            className={sizePreset === key ? "active" : undefined}
            key={key}
            onClick={() => setSizePreset(key as FigureSizePreset)}
            type="button"
          >
            {preset.label}
          </button>
        ))}
      </div>
    </div>
  );

  function handleFigureClick(event: MouseEvent<HTMLDivElement>) {
    const mark = eventMark(event);
    if (!mark) {
      setSelectedMark(null);
      return;
    }

    setSelectedMark(markData(mark));
  }

  function handleFigureMouseMove(event: MouseEvent<HTMLDivElement>) {
    const mark = eventMark(event);
    if (!mark) {
      setHoveredMark(null);
      return;
    }

    setHoveredMark({
      ...markData(mark),
      clientX: event.clientX,
      clientY: event.clientY,
    });
  }

  const markInspector = selectedMark ? <FigureMarkInspector mark={selectedMark} /> : null;
  const hoverTooltip = hoveredMark ? <FigureMarkTooltip mark={hoveredMark} /> : null;

  if (state.status === "loading") {
    return (
      <>
        {toolbar}
        <div className="svg-static-figure-host muted">Rendering SVG...</div>
      </>
    );
  }

  if (state.status === "failed") {
    return (
      <>
        {toolbar}
        {markInspector}
        <div className="svg-static-figure-host error-text">{state.message}</div>
      </>
    );
  }

  return (
    <>
      {toolbar}
      {markInspector}
      {hoverTooltip}
      <div
        className="svg-static-figure-host"
        dangerouslySetInnerHTML={{ __html: state.svg }}
        onClick={handleFigureClick}
        onMouseLeave={() => setHoveredMark(null)}
        onMouseMove={handleFigureMouseMove}
      />
    </>
  );
}

function eventMark(event: MouseEvent<HTMLDivElement>) {
  const target = event.target;
  if (!(target instanceof Element)) {
    return null;
  }
  return target.closest<SVGElement>("[data-mark-kind]");
}

function markData(mark: SVGElement): SelectedFigureMark {
  return {
    atomId: mark.dataset.atomId,
    metricKey: mark.dataset.metricKey,
    seriesKey: mark.dataset.seriesKey,
    semanticUnitId: mark.dataset.semanticUnitId,
    x: mark.dataset.x,
  };
}

function FigureMarkInspector({ mark }: { mark: SelectedFigureMark }) {
  return (
    <div className="figure-mark-inspector" aria-label="Selected figure mark">
      <strong>Selected mark</strong>
      {mark.seriesKey ? <span>Series: {mark.seriesKey}</span> : null}
      {mark.x ? <span>X: {mark.x}</span> : null}
      {mark.metricKey ? <span>Metric: {mark.metricKey}</span> : null}
      {mark.atomId ? <span>Atom: {mark.atomId}</span> : null}
    </div>
  );
}

function FigureMarkTooltip({ mark }: { mark: HoveredFigureMark }) {
  return (
    <div
      className="figure-mark-tooltip"
      style={{
        left: mark.clientX,
        top: mark.clientY,
      }}
    >
      {mark.seriesKey ? <strong>{mark.seriesKey}</strong> : null}
      {mark.x ? <span>{mark.x}</span> : null}
      {mark.metricKey ? <span>{mark.metricKey}</span> : null}
      {mark.atomId ? <small>{mark.atomId}</small> : null}
    </div>
  );
}
