// The flow of one query, from the builder call to your code. Drawn with inline SVG so the colors follow the
// theme variables; the same steps are written out in the page, so the drawing adds nothing a reader needs
// that the text does not say.
type Step = { n?: number; title: string; note: string; optional?: boolean; edge?: boolean };

const steps: Step[] = [
  { n: 1, title: 'Build', note: 'Builder calls make a node tree' },
  { title: 'Transform query', note: 'plugins', optional: true },
  { n: 2, title: 'Compile', note: 'The dialect writes SQL and parameters' },
  { n: 3, title: 'Execute', note: 'Lease a connection, send SQL, bind values' },
  { n: 4, title: 'Database', note: 'SQLite or Postgres runs the statement', edge: true },
  { n: 5, title: 'Results', note: 'QueryResult becomes rows or a stream' },
  { title: 'Transform result', note: 'plugins', optional: true },
  { n: 6, title: 'Your code', note: 'Rows, a struct, or a count' },
];

const width = 360;
const boxHeight = 56;
const chipHeight = 30;
const gap = 26;
const left = 16;
const boxWidth = width - 2 * left;

const description = steps
  .map((s) => (s.optional ? `Optional, when a plugin is installed: ${s.title.toLowerCase()}.` : `${s.n}. ${s.title}: ${s.note}.`))
  .join(' ');

export function ExecutionDiagram() {
  let y = 4;
  const rows = steps.map((step) => {
    const height = step.optional ? chipHeight : boxHeight;
    const top = y;
    y += height + gap;
    return { step, top, height };
  });
  const total = y - gap + 4;

  return (
    <figure className="k-flow">
      <svg viewBox={`0 0 ${width} ${total}`} role="img" aria-labelledby="k-flow-title k-flow-desc" focusable="false">
        <title id="k-flow-title">How a query runs</title>
        <desc id="k-flow-desc">{description}</desc>
        <defs>
          <marker id="k-flow-arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="7" markerHeight="7" orient="auto">
            <path d="M1 1 L9 5 L1 9 z" className="k-flow__head" />
          </marker>
        </defs>
        {rows.map(({ step, top, height }, i) => (
          <g key={step.title}>
            {i > 0 ? (
              <line
                className="k-flow__arrow"
                x1={width / 2}
                x2={width / 2}
                y1={top - gap + 2}
                y2={top - 2}
                markerEnd="url(#k-flow-arrow)"
              />
            ) : null}
            {step.optional ? (
              <g className="k-flow__optional">
                <rect x={left + 40} y={top} width={boxWidth - 80} height={height} rx="15" />
                <text x={width / 2} y={top + 19} textAnchor="middle">
                  {step.title} (plugins)
                </text>
              </g>
            ) : (
              <g className={step.edge ? 'k-flow__box k-flow__box--edge' : 'k-flow__box'}>
                <rect x={left} y={top} width={boxWidth} height={height} rx="8" />
                <circle className="k-flow__badge" cx={left + 24} cy={top + height / 2} r="12" />
                <text className="k-flow__num" x={left + 24} y={top + height / 2 + 4.5} textAnchor="middle">
                  {step.n}
                </text>
                <text className="k-flow__title" x={left + 48} y={top + 24}>
                  {step.title}
                </text>
                <text className="k-flow__note" x={left + 48} y={top + 43}>
                  {step.note}
                </text>
              </g>
            )}
          </g>
        ))}
      </svg>
    </figure>
  );
}
