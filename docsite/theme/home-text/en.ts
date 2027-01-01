// The text of the landing page. home-text/id.ts has the same keys, array lengths, and hrefs; only the
// words differ. Every href is a site path without the language, and Home.tsx adds the language.
export const copy = {
  hero: {
    lines: ['Build SQL in Rust.', 'Run exactly what you built.'],
    tagline: 'A query builder for Rust that compiles one query for each database it supports. No ORM, no hidden queries.',
    getStarted: 'Get started',
    release: 'v0.11.0',
    releaseTitle: 'The latest release, on crates.io.',
    factsLabel: 'Facts',
  },
  // Every fact links to the page that backs it.
  trust: [
    { text: 'No unsafe of its own', href: '/guide/introduction' },
    { text: 'tokio, smol, or your own runtime', href: '/guide/drivers/official/postgres' },
    { text: 'MIT or Apache-2.0', href: 'https://github.com/riipandi/kiseri#license' },
    { text: 'Known limitations', href: '/guide/limitations' },
  ],
  stars: {
    button: 'Star on GitHub',
    label: '{{count}} stars',
  },
  copy: {
    copy: 'Copy',
    copied: 'Copied',
    copiedStatus: 'Copied to clipboard',
    buttonLabel: 'Copy: {{text}}',
  },
  demo: {
    dialectLabel: 'Dialect',
    rustLabel: 'Rust query builder example',
    sqlLabel: 'Compiled {{dialect}} SQL',
    parameters: 'Parameters',
  },
  // The captions are part of the picture, so the page adds no caption track.
  video: {
    title: 'See it in three minutes',
    lead: 'From a chain of methods to the SQL it becomes, then transactions, migrations, and what Kiseri does not do yet. Captions are on screen, so it works without sound.',
    label: 'Kiseri explainer video, 3 minutes',
  },
  run: {
    title: 'Run the same chain',
    lead: 'Point the same builder at a driver and it runs.',
    // The number of a step marks the line of the example it explains.
    steps: [
      { title: 'Insert and get the id back', text: '`returning` and `execute_take_first_or_throw` hand back the new row.' },
      { title: 'Use it in the next insert', text: 'The owl row points at the wizard it was just given.' },
      { title: 'Commit on `Ok`, roll back on `Err`', text: 'The closure result ends the transaction.' },
    ],
    links: [
      { text: 'Transactions', href: '/guide/transactions' },
      { text: 'Running queries', href: '/guide/running-queries' },
    ],
    note: 'SQLite, in a transaction',
    exampleLabel: 'Rust transaction example',
    output: 'Output',
  },
  features: {
    title: 'Built around four ideas',
    items: [
      {
        title: 'Runtime-agnostic',
        text: 'The core and the SQLite driver need no async runtime. The Postgres driver runs on tokio, smol, or any runtime that implements its Runtime trait.',
        links: [{ text: 'Postgres driver', href: '/guide/drivers/official/postgres' }],
      },
      {
        title: 'Database-agnostic',
        text: 'One query tree, compiled per dialect: the same chain gives $1 for Postgres and ? for SQLite. SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, SQL Server, and ClickHouse all run.',
        links: [{ text: 'One query, two dialects', href: '/guide/query-builder#one-query-two-dialects' }],
      },
      {
        title: 'Safe SQL',
        text: 'Values are always bound as parameters and identifiers are always quoted. Raw SQL is available, and its name says so.',
        links: [
          { text: 'Query builder', href: '/guide/query-builder' },
          { text: 'Raw SQL', href: '/guide/query-builder/raw-sql' },
        ],
      },
      {
        title: 'Migrations and a CLI',
        text: 'Create and alter tables from Rust, then run migrations from SQL files or Rust code, in batches with checksums. The kiseri command runs them from a terminal, with seeds and one-off queries.',
        links: [
          { text: 'Migrations', href: '/guide/migrations' },
          { text: 'The kiseri command', href: '/guide/cli' },
        ],
      },
    ],
  },
  try: {
    title: 'What v0.11.0 has',
    lead: 'Everything marked Works is in v0.11.0, on crates.io.',
    status: [
      { tag: 'Works', live: true, text: 'Query builder (joins, CTEs, window functions, upserts, JSON, merge), with SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, SQL Server, and ClickHouse compilers', href: '/guide/query-builder' },
      { tag: 'Works', live: true, text: 'Plugins: schema, camelCase, JSON parsing, and duplicate joins, or your own', href: '/guide/plugins' },
      { tag: 'Works', live: true, text: 'Drivers: transactions, streams, cancellation, FromRow', href: '/guide/running-queries' },
      { tag: 'Works', live: true, text: 'Schema builders and migrations', href: '/guide/migrations' },
      { tag: 'Works', live: true, text: 'Typed queries: table handles, insert and update structs, and schema:generate', href: '/guide/typed-queries' },
      { tag: 'Works', live: true, text: 'The kiseri command', href: '/guide/cli' },
      { tag: 'Works', live: true, text: 'Turso, libSQL, MySQL, MariaDB, DuckDB, SQL Server, and ClickHouse drivers', href: '/guide/drivers/official' },
      { tag: 'Limits', live: false, text: 'What Kiseri does not do yet, and the trade-offs it makes on purpose', href: '/guide/limitations' },
    ],
    stepsTitle: 'Run an example in a minute',
    // Shell commands: the same in every language.
    steps: ['git clone https://github.com/riipandi/kiseri', 'cd kiseri', 'cargo run -p example-sqlite-basic'],
    noteBefore: 'The checkout builds with Rust 1.100, which rustup installs from rust-toolchain.toml; it needs Git 2.29 or later. ',
    noteLink: { text: 'Sixteen runnable examples', href: '/guide/examples' },
    noteAfter: ', from a first query to migrations.',
  },
  compare: {
    title: 'Not sure it fits? See where the others win',
    lead: 'Each page compares Kiseri on the same points and says when the other tool is the better pick.',
    items: [
      { name: 'Hand-written SQL', text: 'SQL strings on rusqlite or tokio-postgres, with no builder.', href: '/guide/comparison/raw-sql' },
      { name: 'SQLx', text: 'You write the SQL and the compiler checks it.', href: '/guide/comparison/sqlx' },
      { name: 'SeaQuery', text: 'A released query builder that makes an AST, and the base of SeaORM.', href: '/guide/comparison/sea-query' },
      { name: 'Diesel', text: 'The compiler checks queries against your schema.', href: '/guide/comparison/diesel' },
    ],
  },
  cta: {
    title: 'Run your first query in a minute',
    text: 'Clone the repository, run an example, and see the SQL for yourself.',
    hintBefore: 'Run it from a checkout, or read the ',
    hintLink: { text: 'release notes', href: '/releases' },
    hintAfter: '.',
  },
  // The plain-text version of the page, for llms.txt.
  markdown: {
    release: 'Kiseri v0.11.0 is on crates.io.',
    installLink: { text: 'How to install it', href: '/guide/installation#add-the-library' },
    builtAround: 'Built around',
    worksToday: 'What works today',
    howCompares: 'How it compares',
  },
};
