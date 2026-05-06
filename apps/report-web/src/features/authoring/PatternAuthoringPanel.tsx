import { useEffect, useMemo, useState } from "react";
import type {
  FigurePatternRegistrySpec,
  TablePatternRegistrySpec,
} from "../../shared/contracts/report";
import type { LiveReportBlock } from "../fabric-workspace/liveBlockIndex";
import { loadFigureOutEngine } from "../wasm-loader/engines/figureoutEngine";
import { loadTableOutEngine } from "../wasm-loader/engines/tableoutEngine";
import {
  appendFigureBlock,
  appendTableBlock,
  defaultListingColumns,
  defaultListingGroup,
  defaultListingSort,
  replaceLiveBlockSource,
  updateFigureBlockSource,
  updateTableBlockSource,
} from "./dslPatch";

type EngineKind = "tableout" | "figureout";

type RegistryState =
  | {
      status: "loading";
    }
  | {
      status: "ready";
      tablePatterns: TablePatternRegistrySpec[];
      figurePatterns: FigurePatternRegistrySpec[];
    }
  | {
      status: "failed";
      message: string;
    };

type PatternAuthoringPanelProps = {
  source: string;
  liveBlocks: LiveReportBlock[];
  activeBlockId: string | null;
  onSourceChange(source: string): void;
};

type TableFormState = {
  target: string;
  by: string;
  pattern: string;
  dataset: string;
  layout: string;
  method: string;
  reportItems: string;
  survivalStrata: string;
  logrankWeight: string;
  tau: string;
  listingColumns: string;
  listingSort: string;
  listingGroup: string;
  listingMask: string;
};

type FigureFormState = {
  y: string;
  x: string;
  pattern: string;
  dataset: string;
  series: string;
  stat: string;
  layers: string;
};

export function PatternAuthoringPanel({
  source,
  liveBlocks,
  activeBlockId: suggestedActiveBlockId,
  onSourceChange,
}: PatternAuthoringPanelProps) {
  const [registryState, setRegistryState] = useState<RegistryState>({ status: "loading" });
  const [engineKind, setEngineKind] = useState<EngineKind>("tableout");
  const [selectedPatternKey, setSelectedPatternKey] = useState<string>("");
  const [activeBlockId, setActiveBlockId] = useState<string>("");
  const [newBlockId, setNewBlockId] = useState("tbl-new");
  const [newDataset, setNewDataset] = useState("ADEFF");
  const [tableForm, setTableForm] = useState<TableFormState | null>(null);
  const [figureForm, setFigureForm] = useState<FigureFormState | null>(null);

  useEffect(() => {
    let cancelled = false;

    async function loadRegistries() {
      try {
        const [tableEngine, figureEngine] = await Promise.all([
          loadTableOutEngine(),
          loadFigureOutEngine(),
        ]);
        const tablePatterns = JSON.parse(
          tableEngine.pattern_registry_json(),
        ) as TablePatternRegistrySpec[];
        const figurePatterns = JSON.parse(
          figureEngine.pattern_registry_json(),
        ) as FigurePatternRegistrySpec[];

        if (!cancelled) {
          setRegistryState({ status: "ready", tablePatterns, figurePatterns });
          setSelectedPatternKey(tablePatterns[0]?.key ?? "");
        }
      } catch (error) {
        if (!cancelled) {
          const message = error instanceof Error ? error.message : String(error);
          setRegistryState({ status: "failed", message });
        }
      }
    }

    void loadRegistries();

    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (liveBlocks.length > 0 && !liveBlocks.some((block) => block.block_id === activeBlockId)) {
      setActiveBlockId(liveBlocks[0].block_id);
    }
  }, [activeBlockId, liveBlocks]);

  useEffect(() => {
    if (
      suggestedActiveBlockId &&
      liveBlocks.some((block) => block.block_id === suggestedActiveBlockId) &&
      suggestedActiveBlockId !== activeBlockId
    ) {
      setActiveBlockId(suggestedActiveBlockId);
    }
  }, [activeBlockId, liveBlocks, suggestedActiveBlockId]);

  const activeBlock = liveBlocks.find((block) => block.block_id === activeBlockId);

  const activePatterns = useMemo(() => {
    if (registryState.status !== "ready") {
      return [];
    }

    return engineKind === "tableout"
      ? registryState.tablePatterns
      : registryState.figurePatterns;
  }, [engineKind, registryState]);

  const selectedPattern = activePatterns.find((pattern) => pattern.key === selectedPatternKey);

  useEffect(() => {
    if (activePatterns.length > 0 && !activePatterns.some((pattern) => pattern.key === selectedPatternKey)) {
      setSelectedPatternKey(activePatterns[0].key);
    }
  }, [activePatterns, selectedPatternKey]);

  useEffect(() => {
    setNewBlockId(engineKind === "tableout" ? "tbl-new" : "fig-new");
  }, [engineKind]);

  useEffect(() => {
    if (activeBlock?.engine === "tableout") {
      setEngineKind("tableout");
      setTableForm(tableFormFromBlock(activeBlock));
      setFigureForm(null);
      return;
    }

    if (activeBlock?.engine === "figureout") {
      setEngineKind("figureout");
      setFigureForm(figureFormFromBlock(activeBlock));
      setTableForm(null);
    }
  }, [activeBlock]);

  const tablePatterns = registryState.status === "ready" ? registryState.tablePatterns : [];
  const figurePatterns = registryState.status === "ready" ? registryState.figurePatterns : [];
  const activeTablePattern = tablePatterns.find((pattern) => pattern.key === tableForm?.pattern);
  const activeFigurePattern = figurePatterns.find((pattern) => pattern.key === figureForm?.pattern);

  function insertBlock() {
    if (registryState.status !== "ready" || !selectedPattern) {
      return;
    }

    const nextSource =
      engineKind === "tableout"
        ? appendTableBlock(source, selectedPattern as TablePatternRegistrySpec, newBlockId, newDataset)
        : appendFigureBlock(source, selectedPattern as FigurePatternRegistrySpec, newBlockId, newDataset);
    onSourceChange(nextSource);
  }

  function applyTablePatch() {
    if (!activeBlock || activeBlock.engine !== "tableout" || !tableForm) {
      return;
    }

    const pattern = tablePatterns.find((item) => item.key === tableForm.pattern);
    const grammarKind = pattern?.grammar_kind ?? parseTableStatementKind(activeBlock.source) ?? "summary";
    const usesPatternSummaryDefaults =
      pattern?.grammar_kind === "summary" && pattern.validation_rules.forbids_method;
    const nextBlockSource = updateTableBlockSource(activeBlock.source, {
      ...tableForm,
      grammarKind,
      method: usesPatternSummaryDefaults ? "" : tableForm.method,
      reportItems: usesPatternSummaryDefaults ? "" : tableForm.reportItems,
    });
    onSourceChange(replaceLiveBlockSource(source, activeBlock, nextBlockSource));
  }

  function applyFigurePatch() {
    if (!activeBlock || activeBlock.engine !== "figureout" || !figureForm) {
      return;
    }

    const nextBlockSource = updateFigureBlockSource(activeBlock.source, figureForm);
    onSourceChange(replaceLiveBlockSource(source, activeBlock, nextBlockSource));
  }

  return (
    <section className="authoring-panel">
      <div className="authoring-toolbar">
        <div className="segmented-control" aria-label="Pattern registry engine">
          <button
            className={engineKind === "tableout" ? "active" : ""}
            onClick={() => setEngineKind("tableout")}
            type="button"
          >
            TableOut
          </button>
          <button
            className={engineKind === "figureout" ? "active" : ""}
            onClick={() => setEngineKind("figureout")}
            type="button"
          >
            FigureOut
          </button>
        </div>
        <select
          aria-label="Pattern"
          disabled={registryState.status !== "ready" || activePatterns.length === 0}
          onChange={(event) => setSelectedPatternKey(event.target.value)}
          value={selectedPatternKey}
        >
          {activePatterns.map((pattern) => (
            <option key={pattern.key} value={pattern.key}>
              {pattern.label}
            </option>
          ))}
        </select>
      </div>

      {registryState.status === "loading" ? <p className="muted">Loading pattern registry...</p> : null}
      {registryState.status === "failed" ? (
        <p className="error-text">Pattern registry failed to load: {registryState.message}</p>
      ) : null}
      {selectedPattern ? (
        engineKind === "tableout" ? (
          <TablePatternSummary pattern={selectedPattern as TablePatternRegistrySpec} />
        ) : (
          <FigurePatternSummary pattern={selectedPattern as FigurePatternRegistrySpec} />
        )
      ) : null}

      <div className="authoring-block-tools">
        <div className="authoring-subsection">
          <strong>Insert Block</strong>
          <div className="form-grid">
            <label>
              Block ID
              <input value={newBlockId} onChange={(event) => setNewBlockId(event.target.value)} />
            </label>
            <label>
              Dataset
              <input value={newDataset} onChange={(event) => setNewDataset(event.target.value)} />
            </label>
          </div>
          <button className="secondary-button" disabled={!selectedPattern} onClick={insertBlock} type="button">
            Insert {engineKind === "tableout" ? "TableOut" : "FigureOut"} Block
          </button>
        </div>

        <div className="authoring-subsection">
          <div className="active-block-heading">
            <strong>Active Block</strong>
            {suggestedActiveBlockId === activeBlockId ? <span>cursor</span> : null}
          </div>
          {liveBlocks.length === 0 ? <p className="muted">No TableOut/FigureOut block found.</p> : null}
          {liveBlocks.length > 0 ? (
            <select
              aria-label="Active block"
              onChange={(event) => setActiveBlockId(event.target.value)}
              value={activeBlockId}
            >
              {liveBlocks.map((block) => (
                <option key={block.block_id} value={block.block_id}>
                  {block.block_id}
                </option>
              ))}
            </select>
          ) : null}

          {activeBlock?.engine === "tableout" && tableForm ? (
            <TableBlockForm
              form={tableForm}
              onApply={applyTablePatch}
              onChange={setTableForm}
              pattern={activeTablePattern}
              patterns={tablePatterns}
            />
          ) : null}

          {activeBlock?.engine === "figureout" && figureForm ? (
            <FigureBlockForm
              form={figureForm}
              onApply={applyFigurePatch}
              onChange={setFigureForm}
              pattern={activeFigurePattern}
              patterns={figurePatterns}
            />
          ) : null}
        </div>
      </div>
    </section>
  );
}

function TableBlockForm({
  form,
  patterns,
  pattern,
  onChange,
  onApply,
}: {
  form: TableFormState;
  patterns: TablePatternRegistrySpec[];
  pattern?: TablePatternRegistrySpec;
  onChange(form: TableFormState): void;
  onApply(): void;
}) {
  const isListing = pattern?.grammar_kind === "listing";
  const isSurvivalPattern =
    pattern?.key === "time_to_event_contrast" ||
    pattern?.key === "time_to_event_summary" ||
    (pattern?.key === "model_coefficient_table" &&
      (form.method === "cox_ph.fit" || form.method === "rmst.regression.fit"));
  const usesPatternSummaryDefaults =
    pattern?.grammar_kind === "summary" && pattern.validation_rules.forbids_method;
  return (
    <div className="block-form">
      <label>
        Pattern
        <select
          value={form.pattern}
          onChange={(event) => {
            const nextPattern = patterns.find((item) => item.key === event.target.value);
            const listingDefaults =
              nextPattern?.grammar_kind === "listing"
                ? {
                    listingColumns: defaultListingColumns(nextPattern),
                    listingSort: defaultListingSort(nextPattern),
                    listingGroup: defaultListingGroup(nextPattern),
                  }
                : {};
            onChange({
              ...form,
              pattern: event.target.value,
              layout: nextPattern?.default_projection_pattern ?? form.layout,
              method:
                nextPattern?.grammar_kind === "summary" && nextPattern.validation_rules.forbids_method
                  ? ""
                  : form.method,
              reportItems:
                nextPattern?.grammar_kind === "summary" && nextPattern.validation_rules.forbids_method
                  ? ""
                  : nextPattern?.default_report_items.join(", ") || form.reportItems,
              ...listingDefaults,
            });
          }}
        >
          {patterns.map((item) => (
            <option key={item.key} value={item.key}>
              {item.label}
            </option>
          ))}
        </select>
      </label>
      <div className="form-grid">
        <label>
          Target
          <input value={form.target} onChange={(event) => onChange({ ...form, target: event.target.value })} />
        </label>
        <label>
          {isListing ? "Group" : "By"}
          <input
            value={isListing ? form.listingGroup : form.by}
            onChange={(event) =>
              onChange(isListing ? { ...form, listingGroup: event.target.value } : { ...form, by: event.target.value })
            }
          />
        </label>
        <label>
          Dataset
          <input value={form.dataset} onChange={(event) => onChange({ ...form, dataset: event.target.value })} />
        </label>
        {isListing ? (
          <label>
            Layout
            <input value={form.layout} onChange={(event) => onChange({ ...form, layout: event.target.value })} />
          </label>
        ) : usesPatternSummaryDefaults ? null : (
          <label>
            Method
            <input value={form.method} onChange={(event) => onChange({ ...form, method: event.target.value })} />
          </label>
        )}
      </div>
      {isListing ? (
        <>
          <label>
            Columns
            <input
              value={form.listingColumns}
              onChange={(event) => onChange({ ...form, listingColumns: event.target.value })}
            />
          </label>
          <div className="form-grid">
            <label>
              Sort
              <input
                aria-describedby="listing-sort-hint"
                value={form.listingSort}
                onChange={(event) => onChange({ ...form, listingSort: event.target.value })}
              />
              <span className="field-hint" id="listing-sort-hint">
                Use + between fields; prefix with - for descending, e.g. USUBJID+-AESTDTC.
              </span>
            </label>
            <label>
              Mask
              <input
                value={form.listingMask}
                onChange={(event) => onChange({ ...form, listingMask: event.target.value })}
              />
            </label>
          </div>
        </>
      ) : usesPatternSummaryDefaults ? null : (
        <label>
          Report Items
          <input
            value={form.reportItems}
            onChange={(event) => onChange({ ...form, reportItems: event.target.value })}
          />
        </label>
      )}
      {isSurvivalPattern ? (
        <div className="form-grid">
          <label>
            Strata
            <input
              value={form.survivalStrata}
              onChange={(event) => onChange({ ...form, survivalStrata: event.target.value })}
            />
          </label>
          <label>
            Weight
            <input
              value={form.logrankWeight}
              onChange={(event) => onChange({ ...form, logrankWeight: event.target.value })}
            />
          </label>
          <label>
            Tau
            <input value={form.tau} onChange={(event) => onChange({ ...form, tau: event.target.value })} />
          </label>
        </div>
      ) : null}
      {pattern ? <RegistryChips label="Required slots" values={pattern.required_slots} /> : null}
      <button className="secondary-button" onClick={onApply} type="button">
        Apply Table Patch
      </button>
    </div>
  );
}

function FigureBlockForm({
  form,
  patterns,
  pattern,
  onChange,
  onApply,
}: {
  form: FigureFormState;
  patterns: FigurePatternRegistrySpec[];
  pattern?: FigurePatternRegistrySpec;
  onChange(form: FigureFormState): void;
  onApply(): void;
}) {
  return (
    <div className="block-form">
      <label>
        Pattern
        <select
          value={form.pattern}
          onChange={(event) => {
            const nextPattern = patterns.find((item) => item.key === event.target.value);
            onChange({
              ...form,
              pattern: event.target.value,
              stat: nextPattern?.default_stat ?? form.stat,
              layers: nextPattern?.default_layers.join(", ") || form.layers,
            });
          }}
        >
          {patterns.map((item) => (
            <option key={item.key} value={item.key}>
              {item.label}
            </option>
          ))}
        </select>
      </label>
      <div className="form-grid">
        <label>
          Y
          <input value={form.y} onChange={(event) => onChange({ ...form, y: event.target.value })} />
        </label>
        <label>
          X
          <input value={form.x} onChange={(event) => onChange({ ...form, x: event.target.value })} />
        </label>
        <label>
          Dataset
          <input value={form.dataset} onChange={(event) => onChange({ ...form, dataset: event.target.value })} />
        </label>
        <label>
          Series
          <input value={form.series} onChange={(event) => onChange({ ...form, series: event.target.value })} />
        </label>
      </div>
      <label>
        Stat
        <input value={form.stat} onChange={(event) => onChange({ ...form, stat: event.target.value })} />
      </label>
      <label>
        Layers
        <input value={form.layers} onChange={(event) => onChange({ ...form, layers: event.target.value })} />
      </label>
      {pattern ? <RegistryChips label="Default layers" values={pattern.default_layers} /> : null}
      <button className="secondary-button" onClick={onApply} type="button">
        Apply Figure Patch
      </button>
    </div>
  );
}

function tableFormFromBlock(block: LiveReportBlock): TableFormState {
  const statement = parseTableStatement(block.source);
  return {
    target: statement?.target ?? "",
    by: statement?.by ?? "",
    pattern: commandValue(block.source, "pattern"),
    dataset: commandValue(block.source, "use"),
    layout: commandValue(block.source, "layout"),
    method: statement?.method ?? "",
    reportItems: statement?.reportItems ?? "",
    survivalStrata: commandValue(block.source, "strata"),
    logrankWeight: commandValue(block.source, "weight"),
    tau: commandValue(block.source, "tau"),
    listingColumns: commandValue(block.source, "columns") || (statement?.target ?? ""),
    listingSort: commandValue(block.source, "sort"),
    listingGroup: commandValue(block.source, "group"),
    listingMask: commandValue(block.source, "mask"),
  };
}

function figureFormFromBlock(block: LiveReportBlock): FigureFormState {
  const mapping = parseFigureHead(block.source);
  return {
    y: mapping.y,
    x: mapping.x,
    pattern: commandValue(block.source, "pattern"),
    dataset: commandValue(block.source, "use"),
    series: commandValue(block.source, "series"),
    stat: commandValue(block.source, "stat"),
    layers: block.source
      .split("\n")
      .map((line) => line.trim())
      .filter((line) => line.startsWith("layer "))
      .map((line) => line.replace(/^layer\s+/, ""))
      .join(", "),
  };
}

function parseTableStatementKind(source: string): TablePatternRegistrySpec["grammar_kind"] | null {
  const first = source.trim().split("\n")[0]?.trim().split(/\s+/)[0];
  return first === "summary" || first === "contrast" || first === "listing" || first === "model"
    ? first
    : null;
}

function parseTableStatement(source: string) {
  const firstLine = source.trim().split("\n")[0]?.trim() ?? "";
  const kind = parseTableStatementKind(source);
  if (!kind) {
    return null;
  }

  const rest = firstLine.replace(new RegExp(`^${kind}\\s*`), "");
  const [target, by = ""] = rest.split(/\s+by\s+/);
  return {
    target: target.trim(),
    by: by.trim(),
    method: commandValue(source, "method"),
    reportItems: commandValue(source, "report"),
  };
}

function parseFigureHead(source: string) {
  const firstLine = source.trim().split("\n")[0]?.trim() ?? "";
  const rest = firstLine.replace(/^figure\s*/, "");
  const [y = "", x = ""] = rest.split(/\s+by\s+/);
  return {
    y: y.trim(),
    x: x.trim(),
  };
}

function commandValue(source: string, command: string) {
  const line = source
    .split("\n")
    .map((item) => item.trim())
    .find((item) => item === command || item.startsWith(`${command} `));
  return line?.replace(new RegExp(`^${command}\\s*`), "").trim() ?? "";
}

function TablePatternSummary({ pattern }: { pattern: TablePatternRegistrySpec }) {
  return (
    <div className="pattern-summary">
      <div>
        <strong>{pattern.key}</strong>
        <span>{pattern.grammar_kind}</span>
      </div>
      <p>{pattern.description}</p>
      <RegistryChips label="Required slots" values={pattern.required_slots} />
      <RegistryChips label="Default report" values={pattern.default_report_items} emptyLabel="Pattern default" />
      <RegistryChips label="Required DSL" values={pattern.validation_rules.required_commands} emptyLabel="None" />
      <RegistryChips label="Projection" values={[pattern.default_projection_pattern]} />
    </div>
  );
}

function FigurePatternSummary({ pattern }: { pattern: FigurePatternRegistrySpec }) {
  return (
    <div className="pattern-summary">
      <div>
        <strong>{pattern.key}</strong>
        <span>{pattern.default_layout}</span>
      </div>
      <p>{pattern.description}</p>
      <RegistryChips label="Required slots" values={pattern.required_slots} />
      <RegistryChips
        label="Default stat"
        values={pattern.default_stat ? [pattern.default_stat] : []}
        emptyLabel="Identity"
      />
      <RegistryChips label="Default layers" values={pattern.default_layers} emptyLabel="Pattern default" />
      <RegistryChips label="Allowed layers" values={pattern.allowed_layers} />
    </div>
  );
}

function RegistryChips({
  label,
  values,
  emptyLabel = "None",
}: {
  label: string;
  values: string[];
  emptyLabel?: string;
}) {
  return (
    <div className="registry-row">
      <span>{label}</span>
      <div className="registry-chip-list">
        {values.length > 0 ? (
          values.map((value) => <strong key={value}>{value}</strong>)
        ) : (
          <em>{emptyLabel}</em>
        )}
      </div>
    </div>
  );
}
