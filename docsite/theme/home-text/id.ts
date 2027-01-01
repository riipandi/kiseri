// Teks halaman beranda. home-text/en.ts punya key, panjang array, dan href yang sama; hanya katanya yang
// berbeda. Setiap href adalah path situs tanpa bahasa, dan Home.tsx menambahkan bahasanya.
export const copy = {
  hero: {
    lines: ['Susun SQL di Rust.', 'Yang jalan, persis yang kamu susun.'],
    tagline: 'Query builder untuk Rust yang mengompilasi satu query untuk tiap database yang didukung. Tanpa ORM, tanpa query tersembunyi.',
    getStarted: 'Mulai',
    release: 'v0.11.0',
    releaseTitle: 'Rilis terbaru, ada di crates.io.',
    factsLabel: 'Fakta singkat',
  },
  // Setiap fakta menaut ke halaman yang mendukungnya.
  trust: [
    { text: 'Tanpa unsafe sendiri', href: '/guide/introduction' },
    { text: 'tokio, smol, atau runtime milikmu', href: '/guide/drivers/official/postgres' },
    { text: 'MIT atau Apache-2.0', href: 'https://github.com/riipandi/kiseri#license' },
    { text: 'Batasan yang diketahui', href: '/guide/limitations' },
  ],
  stars: {
    button: 'Beri bintang di GitHub',
    label: '{{count}} bintang',
  },
  copy: {
    copy: 'Salin',
    copied: 'Tersalin',
    copiedStatus: 'Disalin ke clipboard',
    buttonLabel: 'Salin: {{text}}',
  },
  demo: {
    dialectLabel: 'Dialect',
    rustLabel: 'Contoh query builder dalam Rust',
    sqlLabel: 'SQL {{dialect}} hasil kompilasi',
    parameters: 'Parameter',
  },
  // Teksnya menyatu dengan gambar, jadi halaman ini tidak menambah track caption.
  video: {
    title: 'Kenali Kiseri dalam tiga menit',
    lead: 'Dari rantai method sampai SQL yang dihasilkannya, lalu transaksi, migration, dan hal yang belum bisa dilakukan Kiseri. Narasinya berbahasa Inggris dengan teks di layar, jadi tetap bisa diikuti tanpa suara.',
    label: 'Video penjelasan Kiseri, 3 menit',
  },
  run: {
    title: 'Jalankan rantai yang sama',
    lead: 'Arahkan builder yang sama ke sebuah driver, dan query-nya jalan.',
    // Nomor langkah menandai baris contoh yang dijelaskannya.
    steps: [
      { title: 'Insert dan ambil id-nya', text: '`returning` dan `execute_take_first_or_throw` mengembalikan baris yang baru dibuat.' },
      { title: 'Pakai id itu di insert berikutnya', text: 'Baris owl menunjuk ke wizard yang baru saja dibuat.' },
      { title: 'Commit saat `Ok`, rollback saat `Err`', text: 'Hasil closure menentukan akhir transaksi.' },
    ],
    links: [
      { text: 'Transaksi', href: '/guide/transactions' },
      { text: 'Menjalankan query', href: '/guide/running-queries' },
    ],
    note: 'SQLite, dalam sebuah transaksi',
    exampleLabel: 'Contoh transaksi dalam Rust',
    output: 'Output',
  },
  features: {
    title: 'Dibangun di atas empat gagasan',
    items: [
      {
        title: 'Netral soal runtime',
        text: 'Core dan driver SQLite tidak butuh runtime async. Driver Postgres berjalan di tokio, smol, atau runtime lain yang mengimplementasikan trait Runtime-nya.',
        links: [{ text: 'Driver Postgres', href: '/guide/drivers/official/postgres' }],
      },
      {
        title: 'Netral soal database',
        text: 'Satu query tree, dikompilasi per dialect: rantai yang sama menghasilkan $1 di Postgres dan ? di SQLite. SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, SQL Server, dan ClickHouse semuanya sudah jalan.',
        links: [{ text: 'Satu query, dua dialect', href: '/guide/query-builder#one-query-two-dialects' }],
      },
      {
        title: 'SQL yang aman',
        text: 'Nilai selalu di-bind sebagai parameter dan identifier selalu di-quote. Raw SQL tersedia, dan namanya sudah menyatakan itu.',
        links: [
          { text: 'Query builder', href: '/guide/query-builder' },
          { text: 'Raw SQL', href: '/guide/query-builder/raw-sql' },
        ],
      },
      {
        title: 'Migration dan CLI',
        text: 'Buat dan ubah tabel dari Rust, lalu jalankan migration dari file SQL atau kode Rust, per batch dengan checksum. Perintah kiseri menjalankannya dari terminal, lengkap dengan seed dan query sekali jalan.',
        links: [
          { text: 'Migration', href: '/guide/migrations' },
          { text: 'Perintah kiseri', href: '/guide/cli' },
        ],
      },
    ],
  },
  try: {
    title: 'Isi v0.11.0',
    lead: 'Semua yang berlabel Jalan ada di v0.11.0, di crates.io.',
    status: [
      { tag: 'Jalan', live: true, text: 'Query builder (join, CTE, window function, upsert, JSON, merge), dengan compiler SQLite, Postgres, MySQL, MariaDB, Turso, libSQL, DuckDB, SQL Server, dan ClickHouse', href: '/guide/query-builder' },
      { tag: 'Jalan', live: true, text: 'Plugin: schema, camelCase, parsing JSON, dan join ganda, atau buat sendiri', href: '/guide/plugins' },
      { tag: 'Jalan', live: true, text: 'Driver: transaksi, stream, pembatalan, FromRow', href: '/guide/running-queries' },
      { tag: 'Jalan', live: true, text: 'Schema builder dan migration', href: '/guide/migrations' },
      { tag: 'Jalan', live: true, text: 'Typed query: table handle, struct insert dan update, serta schema:generate', href: '/guide/typed-queries' },
      { tag: 'Jalan', live: true, text: 'Perintah kiseri', href: '/guide/cli' },
      { tag: 'Jalan', live: true, text: 'Driver Turso, libSQL, MySQL, MariaDB, DuckDB, SQL Server, dan ClickHouse', href: '/guide/drivers/official' },
      { tag: 'Batasan', live: false, text: 'Apa yang belum bisa dilakukan Kiseri, dan kompromi yang sengaja diambil', href: '/guide/limitations' },
    ],
    stepsTitle: 'Jalankan contoh dalam semenit',
    // Perintah shell: sama di setiap bahasa.
    steps: ['git clone https://github.com/riipandi/kiseri', 'cd kiseri', 'cargo run -p example-sqlite-basic'],
    noteBefore: 'Checkout ini dibangun dengan Rust 1.100, yang dipasang rustup dari rust-toolchain.toml; butuh Git 2.29 atau lebih baru. ',
    noteLink: { text: 'Enam belas contoh yang bisa dijalankan', href: '/guide/examples' },
    noteAfter: ', dari query pertama sampai migration.',
  },
  compare: {
    title: 'Ragu cocok atau tidak? Lihat di mana yang lain lebih unggul',
    lead: 'Setiap halaman membandingkan Kiseri pada poin yang sama dan menyebut kapan alat lain lebih tepat.',
    items: [
      { name: 'SQL tulis tangan', text: 'String SQL di atas rusqlite atau tokio-postgres, tanpa builder.', href: '/guide/comparison/raw-sql' },
      { name: 'SQLx', text: 'Kamu menulis SQL-nya dan compiler yang memeriksanya.', href: '/guide/comparison/sqlx' },
      { name: 'SeaQuery', text: 'Query builder yang sudah dirilis, membuat AST, dan menjadi dasar SeaORM.', href: '/guide/comparison/sea-query' },
      { name: 'Diesel', text: 'Compiler memeriksa query terhadap schema-mu.', href: '/guide/comparison/diesel' },
    ],
  },
  cta: {
    title: 'Jalankan query pertamamu dalam semenit',
    text: 'Clone repositori, jalankan sebuah contoh, dan lihat sendiri SQL-nya.',
    hintBefore: 'Jalankan dari checkout, atau baca ',
    hintLink: { text: 'catatan rilis', href: '/releases' },
    hintAfter: '.',
  },
  // Versi teks biasa halaman ini, untuk llms.txt.
  markdown: {
    release: 'Kiseri v0.11.0 ada di crates.io.',
    installLink: { text: 'Cara memasangnya', href: '/guide/installation#add-the-library' },
    builtAround: 'Dibangun di atas',
    worksToday: 'Yang sudah jalan',
    howCompares: 'Perbandingan',
  },
};
