import { useState } from "react";
import { PatternList } from "./PatternList";
import { PatternDetail } from "./PatternDetail";

interface Pattern {
  key: string;
  label: string;
  grammar_kind: string;
  clinical_domain: string;
  description: string;
  maturity: string;
  required_slots: string[];
  optional_slots?: string[];
  default_projection_pattern: string;
  default_stats?: any;
  default_report_items?: string[];
}

export function PatternsPage() {
  const [selectedPattern, setSelectedPattern] = useState<Pattern | null>(null);

  return (
    <main className="shell patterns-shell">
      <header className="topbar topbar-with-actions">
        <strong>Proofic Pattern Registry</strong>
        <nav className="topbar-actions" aria-label="Primary">
          <a className="secondary-button topbar-link" href="/">
            Workbench
          </a>
          <a className="secondary-button topbar-link" href="/generate">
            Agent生成
          </a>
          <a className="secondary-button topbar-link" href="/tasks">
            任务历史
          </a>
          <a className="secondary-button topbar-link" href="/datasets">
            Datasets
          </a>
        </nav>
      </header>

      <section className="patterns-page">
        <PatternList onSelectPattern={setSelectedPattern} />
      </section>

      {selectedPattern && (
        <PatternDetail
          pattern={selectedPattern}
          onClose={() => setSelectedPattern(null)}
        />
      )}
    </main>
  );
}
