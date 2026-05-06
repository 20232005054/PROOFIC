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

interface PatternDetailProps {
  pattern: Pattern;
  onClose: () => void;
}

export function PatternDetail({ pattern, onClose }: PatternDetailProps) {
  return (
    <div className="pattern-detail-overlay" onClick={onClose}>
      <div className="pattern-detail-panel" onClick={(e) => e.stopPropagation()}>
        <div className="pattern-detail-header">
          <div>
            <h2>{pattern.label}</h2>
            <p className="pattern-key">{pattern.key}</p>
          </div>
          <button className="close-button" onClick={onClose}>
            ✕
          </button>
        </div>

        <div className="pattern-detail-content">
          <section className="detail-section">
            <h3>Basic Information</h3>
            <div className="detail-grid">
              <div className="detail-item">
                <label>Grammar Kind:</label>
                <span className={`pattern-badge ${pattern.grammar_kind}`}>
                  {pattern.grammar_kind}
                </span>
              </div>
              <div className="detail-item">
                <label>Clinical Domain:</label>
                <span>{pattern.clinical_domain}</span>
              </div>
              <div className="detail-item">
                <label>Maturity:</label>
                <span className={`pattern-maturity ${pattern.maturity}`}>
                  {pattern.maturity}
                </span>
              </div>
              <div className="detail-item">
                <label>Projection Pattern:</label>
                <span>{pattern.default_projection_pattern}</span>
              </div>
            </div>
          </section>

          <section className="detail-section">
            <h3>Description</h3>
            <p>{pattern.description}</p>
          </section>

          <section className="detail-section">
            <h3>Required Slots</h3>
            <div className="slot-tags">
              {pattern.required_slots.map((slot) => (
                <span key={slot} className="slot-tag required">
                  {slot}
                </span>
              ))}
            </div>
          </section>

          {pattern.optional_slots && pattern.optional_slots.length > 0 && (
            <section className="detail-section">
              <h3>Optional Slots</h3>
              <div className="slot-tags">
                {pattern.optional_slots.map((slot) => (
                  <span key={slot} className="slot-tag optional">
                    {slot}
                  </span>
                ))}
              </div>
            </section>
          )}

          {pattern.default_report_items && pattern.default_report_items.length > 0 && (
            <section className="detail-section">
              <h3>Default Report Items</h3>
              <div className="report-items">
                {pattern.default_report_items.map((item) => (
                  <span key={item} className="report-item">
                    {item}
                  </span>
                ))}
              </div>
            </section>
          )}

          {pattern.default_stats && (
            <section className="detail-section">
              <h3>Default Statistics</h3>
              <div className="stats-config">
                {Object.entries(pattern.default_stats).map(([type, stats]) => (
                  <div key={type} className="stats-group">
                    <strong>{type}:</strong>
                    <span>{(stats as string[]).join(", ")}</span>
                  </div>
                ))}
              </div>
            </section>
          )}
        </div>

        <div className="pattern-detail-footer">
          <button className="secondary-button" onClick={onClose}>
            Close
          </button>
        </div>
      </div>
    </div>
  );
}
