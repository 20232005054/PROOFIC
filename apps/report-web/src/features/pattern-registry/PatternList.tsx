import { useState, useEffect } from "react";

interface Pattern {
  key: string;
  label: string;
  grammar_kind: string;
  clinical_domain: string;
  description: string;
  maturity: string;
  required_slots: string[];
  default_projection_pattern: string;
}

interface PatternListProps {
  onSelectPattern?: (pattern: Pattern) => void;
}

export function PatternList({ onSelectPattern }: PatternListProps) {
  const [patterns, setPatterns] = useState<Pattern[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [filterKind, setFilterKind] = useState<string>("all");
  const [filterDomain, setFilterDomain] = useState<string>("all");
  const [searchQuery, setSearchQuery] = useState("");

  useEffect(() => {
    loadPatterns();
  }, [filterKind, filterDomain, searchQuery]);

  async function loadPatterns() {
    setLoading(true);
    setError(null);

    try {
      const params = new URLSearchParams();
      if (filterKind !== "all") params.append("grammar_kind", filterKind);
      if (filterDomain !== "all") params.append("clinical_domain", filterDomain);
      if (searchQuery) params.append("search", searchQuery);

      const response = await fetch(
        `http://localhost:8000/api/patterns?${params.toString()}`
      );

      if (!response.ok) {
        throw new Error("Failed to load patterns");
      }

      const data = await response.json();
      setPatterns(data.patterns);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setError(message);
    } finally {
      setLoading(false);
    }
  }

  const filteredPatterns = patterns;

  return (
    <div className="pattern-list-container">
      <div className="pattern-list-header">
        <h2>Pattern Registry</h2>
        <p className="muted">
          {patterns.length} patterns available
        </p>
      </div>

      <div className="pattern-filters">
        <div className="filter-group">
          <label>Grammar Kind:</label>
          <select
            value={filterKind}
            onChange={(e) => setFilterKind(e.target.value)}
          >
            <option value="all">All</option>
            <option value="summary">Summary</option>
            <option value="contrast">Contrast</option>
            <option value="model">Model</option>
            <option value="listing">Listing</option>
          </select>
        </div>

        <div className="filter-group">
          <label>Clinical Domain:</label>
          <select
            value={filterDomain}
            onChange={(e) => setFilterDomain(e.target.value)}
          >
            <option value="all">All</option>
            <option value="demography">Demography</option>
            <option value="efficacy">Efficacy</option>
            <option value="safety">Safety</option>
            <option value="exposure">Exposure</option>
          </select>
        </div>

        <div className="filter-group search-group">
          <label>Search:</label>
          <input
            type="text"
            placeholder="Search patterns..."
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
          />
        </div>
      </div>

      {loading && (
        <div className="pattern-list-loading">
          <p>Loading patterns...</p>
        </div>
      )}

      {error && (
        <div className="pattern-list-error">
          <p>Error: {error}</p>
          <button onClick={loadPatterns}>Retry</button>
        </div>
      )}

      {!loading && !error && (
        <div className="pattern-grid">
          {filteredPatterns.map((pattern) => (
            <PatternCard
              key={pattern.key}
              pattern={pattern}
              onSelect={onSelectPattern}
            />
          ))}
        </div>
      )}
    </div>
  );
}

function PatternCard({
  pattern,
  onSelect,
}: {
  pattern: Pattern;
  onSelect?: (pattern: Pattern) => void;
}) {
  return (
    <div
      className="pattern-card"
      onClick={() => onSelect?.(pattern)}
      role="button"
      tabIndex={0}
    >
      <div className="pattern-card-header">
        <h3>{pattern.label}</h3>
        <span className={`pattern-badge ${pattern.grammar_kind}`}>
          {pattern.grammar_kind}
        </span>
      </div>

      <p className="pattern-description">{pattern.description}</p>

      <div className="pattern-meta">
        <span className="pattern-domain">{pattern.clinical_domain}</span>
        <span className={`pattern-maturity ${pattern.maturity}`}>
          {pattern.maturity}
        </span>
      </div>

      <div className="pattern-slots">
        <strong>Required:</strong>
        <div className="slot-tags">
          {pattern.required_slots.map((slot) => (
            <span key={slot} className="slot-tag">
              {slot}
            </span>
          ))}
        </div>
      </div>

      <div className="pattern-projection">
        <small>Projection: {pattern.default_projection_pattern}</small>
      </div>
    </div>
  );
}
