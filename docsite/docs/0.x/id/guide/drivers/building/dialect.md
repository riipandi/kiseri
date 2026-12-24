---
title: Dialect
description: Hook Dialect, QueryCompiler dan DefaultQueryCompiler, DialectAdapter, dan DatabaseIntrospector yang kamu implementasikan untuk mengajarkan SQL sebuah database kepada Kiseri.
---

# Dialect

Dialect adalah satu-satunya nilai yang diberikan pengguna ke `Kiseri::new`. Ia membangun empat bagian yang dipakai bersama sebuah instance: compiler, adapter, introspector, dan driver. Kebanyakan kecil saja.

## `Dialect`

`Dialect` bersifat object-safe dan punya lima method. Empat yang pertama wajib:

| Method | Mengembalikan |
| --- | --- |
| `create_query_compiler()` | `Arc<dyn QueryCompiler>` yang menulis SQL |
| `create_adapter()` | `Arc<dyn DialectAdapter>` yang menyatakan apa yang didukung database |
| `create_introspector()` | `Arc<dyn DatabaseIntrospector>` yang membaca tabel dan kolom |
| `create_driver()` | `Arc<dyn Driver>`, tempat setiap query instance dijalankan |
| `default_cancel_strategy()` | `CancelStrategy` untuk query yang di-drop kecuali builder menyebut lain. Defaultnya `CancelQuery` |

Ikuti dialect resmi untuk constructor-nya: `new(driver)` menerima driver, `compile_only()` adalah `new(NoDriver)` agar SQL bisa dikompilasi tanpa database, dan `cancel_strategy(strategy)` adalah setter berantai untuk strategi default.

## Query compiler

`QueryCompiler` punya satu method, `compile_query(&self, node, query_id)`, yang mengubah query tree menjadi `CompiledQuery`. Hampir tidak pernah kamu mengimplementasikannya. Implementasikan `DefaultQueryCompiler` pada unit struct, lalu override hook di tempat databasemu berbeda; blanket implementation membuat tipe itu menjadi `QueryCompiler`. Compiler tidak menyimpan state per query, jadi satu compiler melayani setiap thread.

Setiap hook punya default, dan default-nya menulis SQL gaya Postgres:

| Hook | Menulis | Default |
| --- | --- | --- |
| `get_left_identifier_wrapper`, `get_right_identifier_wrapper` | Karakter di sekeliling identifier | `"` dan `"` |
| `get_current_parameter_placeholder(n)` | Placeholder untuk parameter `n`, dihitung dari 1 | `$1`, `$2`, ... |
| `get_typed_parameter_placeholder(n, value)` | Placeholder untuk parameter `n` ketika harus menyebut tipe nilainya, seperti `{p1:Int64}` di ClickHouse. Pakai hanya tipe `value`, jangan pernah isinya: hasilnya ditulis ke SQL apa adanya | Memanggil `get_current_parameter_placeholder(n)` |
| `sanitize_identifier(identifier)` | Identifier dengan setiap karakter pembungkus digandakan | Menggandakan karakter pembungkus |
| `sanitize_string_literal(value)` | Teks untuk literal bertanda kutip tunggal | Menggandakan setiap `'` |
| `sanitize_json_path_member(value)` | Nama member untuk path `'$."name"'` milik `ArrowPath` dan `ArrowTextPath` | Menggandakan `'`, dan menaruh backslash sebelum `"` dan `\` |
| `append_string_literal(sql, value)` | Literal berkutip, lewat `sanitize_string_literal` | `'...'` |
| `get_auto_increment()` | Keyword kolom auto-increment | `auto_increment` |
| `append_immediate_value(sql, value)` | Nilai yang ditulis ke teks SQL, bukan di-bind, seperti pada default kolom | Null, boolean, integer, float terbatas, dan teks. Selain itu adalah `Error::InvalidImmediateValue` |
| `visit_default_insert_value(sql)` | Keyword `default` pada row insert | `default` |
| `visit_default_values(sql)` | Apa yang ditulis insert tanpa kolom dan tanpa row setelah nama tabel | `default values`. MySQL tidak punya clause itu dan menulis `() values ()` |
| `index_using_before_on()` | Apakah `create index` menulis `using <method>` sebelum `on <table>` | `false`, urutan Postgres. MySQL menaruh method lebih dulu |
| `get_cast_data_type(data_type)` | Nama tipe yang ditulis `cast(.. as <type>)` untuk sebuah data type dari daftar | Nama apa adanya. Database yang `cast`-nya memakai nama berbeda dari tipe kolomnya memetakannya di sini: MySQL meng-cast ke `char`, bukan `text` |
| `parenthesize_json_reference()` | Apakah referensi JSON (`"doc"->'k'`, `"doc"->>'$."k"'`) ditulis di dalam tanda kurung | `false`. Database yang `->`-nya mengikat lebih longgar dari perbandingan membutuhkannya: DuckDB membaca `"doc"->'k' = $1` sebagai `"doc"->('k' = $1)`, jadi ia menulis `("doc"->'k') = $1` |
| `paginate_with_offset_fetch()` | Apakah `limit` dan `offset` ditulis `offset <n> rows fetch next <n> rows only`, dengan `order by` yang ditambahkan ketika query tidak punya | `false`: `limit` dan `offset`. SQL Server menulis bentuk yang lain |
| `returning_as_output()` | Apakah `returning` ditulis sebagai `output`, di tengah statement, dengan `inserted.` atau `deleted.` sebelum setiap kolom | `false`: `returning` di akhir |
| `recursive_keyword()` | Apakah `with` rekursif menulis `recursive` | `true`. T-SQL menolak kata kuncinya |
| `get_delete_using_keyword()` | Kata kunci yang memulai tabel tambahan pada `delete` | `using`. T-SQL menulis `from` |
| `get_merge_terminator()` | Teks yang mengakhiri `merge` | Kosong. T-SQL butuh `;` |
| `get_column_data_type(data_type)` | Type yang ditulis definisi kolom atau `alter column` untuk sebuah data type dalam daftar | Nama sebagaimana diberikan. SQL Server memetakan `boolean`, `uuid`, `text`, `json`, `timestamp`, dan `timestamptz`; `cast` tetap memakai `get_cast_data_type` |
| `get_add_column_keyword()`, `add_columns_share_keyword()`, `get_alter_column_type_keyword()` | Kata kunci `add column` (sekali untuk kolom yang ditambahkan berderet, atau di setiap kolom), dan kata kunci `type` setelah `alter column "c"` | `add column`, diulang, dan `type`. T-SQL menulis `add` sekali dan tanpa `type`. Setiap string diakhiri spasi, karena namanya mengikuti |
| `set_operations_write_distinct()` | Apakah `union`, `intersect`, dan `except` tanpa `all` menulis `distinct` | `false`. ClickHouse menolak `union` saja dan mempertahankan duplikat setelah `intersect` saja |
| `wrap_ordered_set_operations()` | Apakah set operation dengan `order by`, `limit`, atau `offset` ditulis sebagai `select * from (..) order by ..` | `false`. ClickHouse memberikan `limit` di akhir hanya ke query terakhir |
| `update_as_alter_table()` | Apakah update ditulis sebagai `alter table <table> update <column> = <value>` | `false`: `update <table> set ..` |
| `write_where_true()` | Apakah update atau delete tanpa kondisi diakhiri `where true` | `false`: tidak menulis apa pun |
| `rename_table_statement()` | Apakah `rename_to` menulis `rename table <table> to <name>` | `false`: `alter table <table> rename to <name>` |
| `check_clause(clause)` | Apakah database bisa menjalankan sebuah `Clause` (`unique`, foreign key, tabel sementara, lateral join, `between symmetric`, `using` pada delete, `within group`, argumen wildcard tabel, `intersect all`, `except all`, operand set operation dalam kurung, `returning` pada insert, update, atau delete, `on conflict`, full join, `filter (where ..)`, `materialized`) | Menerima setiap clause |

Dua hook melindungi dari SQL injection, dan override harus menjaga kontraknya. `sanitize_identifier` harus mengembalikan teks yang berupa satu identifier di antara pembungkus apa pun isi input-nya. `sanitize_string_literal` harus mengembalikan teks yang tidak bisa mengakhiri literal lebih awal pada pengaturan server mana pun. Postgres menulis literal teks sebagai `E'...'` dengan `\` dan `'` digandakan, sehingga terbaca sama apa pun nilai `standard_conforming_strings`. Compiler SQLite meng-override placeholder (`?`), keyword auto-increment (`autoincrement`), dan nilai insert default (SQLite tidak punya `default` di situ, jadi ia menulis `null`):

```rust
use kiseri::query_compiler::DefaultQueryCompiler;

#[derive(Clone, Copy)]
struct OwlQueryCompiler;

impl DefaultQueryCompiler for OwlQueryCompiler {
    fn get_current_parameter_placeholder(&self, _parameter_number: usize) -> String {
        "?".to_owned()
    }
}
```

Database yang tidak punya suatu clause menyatakannya di `check_clause`, sehingga `compile()` mengembalikan error, bukan SQL yang akan ditolak database. Cocokkan clause yang ditolaknya, kembalikan `clause.unsupported_by("Owl DB")` untuk clause itu, dan terima sisanya. `Clause` bisa mendapat varian baru, jadi pertahankan arm `_`. Compiler SQLite menolak `LateralJoin`, `BetweenSymmetric`, `DeleteUsing`, `WithinGroup`, `TableWildcardArgument`, `IntersectAll`, `ExceptAll`, `ParenthesizedSetOperand`, `OnConstraint`, `DistinctOn`, `RowLock`, `MergeInto`, dan tujuh clause khusus MySQL: `InsertIgnore`, `OnDuplicateKeyUpdate`, `UpdateOrderByLimit`, `DeleteOrderByLimit`, `ModifyColumn`, `AddIndex`, dan `Unsigned`. Compiler Postgres menolak `InsertOrAction`, `ReplaceInto`, `JsonPath`, dan ketujuh clause khusus MySQL yang sama. `Clause` juga punya tujuh belas varian untuk database yang tidak bisa menjalankannya. Tujuh di antaranya: `InsertReturning`, `UpdateReturning`, `DeleteReturning`, `OnConflict`, `FullJoin`, `FilterWhere`, dan `MaterializedCte`. Delapan lainnya ditolak MySQL: `UpdateFrom`, `Deferrable`, `CreateIndexIfNotExists`, `DropIndexIfExists`, `PartialIndex`, `WithBeforeInsert`, `KeyRowLock` (`for no key update` dan `for key share`), dan `OffsetWithoutLimit`. Dua lagi, `ForShare` dan `JsonOperatorChain` (operator `->` dan `->>`), adalah yang ditolak MariaDB selain `LateralJoin`, `JsonPath`, dan `UpdateReturning`. Tujuh clause lagi datang bersama DuckDB, yang satu-satunya dialect yang menolaknya: `InsertOrAbortFailRollback` (`insert or abort`, `or fail`, dan `or rollback`, diperiksa di samping `InsertOrAction`, yang berarti `insert or <action>` apa pun), `AutoIncrement`, `Identity`, `StoredGeneratedColumn`, `ForeignKeyAction` (`cascade`, `set null`, dan `set default` pada foreign key), serta `Savepoint` dan `IsolationLevel`, yang diperiksa transaksi lewat flag adapter di bawah dan bukan lewat `check_clause`. SQLite dan Postgres menerima ketujuh belas yang lebih awal:

```rust
use kiseri::Result;
use kiseri::query_compiler::{Clause, DefaultQueryCompiler};

#[derive(Clone, Copy)]
struct OwlQueryCompiler;

impl DefaultQueryCompiler for OwlQueryCompiler {
    fn check_clause(&self, clause: Clause) -> Result<()> {
        match clause {
            Clause::LateralJoin => Err(clause.unsupported_by("Owl DB")),
            _ => Ok(()),
        }
    }
}
```

Uji compiler dengan cara yang sama seperti compiler resmi diuji: bangun query di `compile_only()` dan bandingkan `sql` dan `parameters` dengan teks yang kamu harapkan, untuk setiap jenis statement.

## Adapter

`DialectAdapter` menyatakan apa yang bisa dilakukan database, untuk kode yang harus menyiasati sebuah kekurangan. Semua method-nya punya default, jadi adapter hanya meng-override apa yang benar:

| Method | Default | Override ketika |
| --- | --- | --- |
| `supports_returning()` | `false` | Database menerima `returning` pada insert, update, dan delete |
| `supports_transactional_ddl()` | `false` | DDL berjalan di dalam transaksi dan di-rollback bersamanya |
| `supports_transactions()` | `true` | Database tidak punya transaksi. [Seed](/guide/cli/seeds) lalu berjalan tanpa transaksi, dan row yang sudah ditulis seed yang gagal tetap ada. Menolak transaksi yang dimulai pemanggil tetap tugas driver-mu |
| `supports_savepoints()` | `true` | Database tidak punya savepoint. `savepoint`, `rollback_to_savepoint`, dan `release_savepoint` lalu gagal dengan `Error::UnsupportedClause` sebelum ada SQL, yang penting ketika bahkan parse error membatalkan transaksi yang terbuka, seperti di DuckDB |
| `supports_isolation_levels()` | `true` | Database tidak punya isolation level. Transaksi yang mengaturnya lalu gagal dengan `Error::UnsupportedClause` sebelum dimulai. Access mode tidak terpengaruh |
| `supports_create_if_not_exists()` | `true` | `create table if not exists` tidak berjalan, seperti di SQL Server. Migrator lalu mencari tabelnya lebih dulu dan membuatnya tanpa klausa itu, dan builder yang meminta `if_not_exists` ditolak dengan `Clause::CreateTableIfNotExists` |
| `savepoint_statements(command)` | `savepoint`, `rollback to`, `release` | Sintaks savepoint berbeda. Setiap `SavepointCommand` (`Create`, `RollbackTo`, `Release`) mengembalikan statement yang dikirim, masing-masing sebelum nama yang di-quote (setiap string diakhiri spasi) dan masing-masing sendiri-sendiri, dan command dengan daftar kosong tidak mengirim apa pun. T-SQL membuat dengan `save transaction`, me-rollback dengan `rollback transaction` lalu menyimpan lagi, dan tidak punya release |
| `current_schema_query()` | `select current_schema() as schema` | Database menyebut schema aktifnya dengan cara lain. Migrator menjalankan pernyataan ini, yang mengembalikan satu row dengan satu kolom bernama `schema`, untuk menemukan tabelnya sendiri |
| `acquire_migration_lock(db)` | Tanpa lock | Dua migrator bisa berjalan di satu database sekaligus, seperti pada pool. Ambil lock pada koneksi yang dipegang migrator, dan kembalikan `MigrationLock` yang menyimpan state-mu sendiri (misalnya id pemilik), atau `MigrationLock::none()` |
| `renew_migration_lock(db, lock)` | Tidak melakukan apa-apa | Lock-mu bisa lewat waktu. Migrator memanggilnya sebagai pernyataan pertama setiap migrasi, di dalam transaksi migrasi itu. Perpanjang lease, dan gagal dengan `MigrationError::LockLost` kalau run lain kini memiliki lock |
| `release_migration_lock(db, lock)` | Tanpa lock | Kamu mengambil lock. Lepaskan hanya lock yang disebut `lock` |
| `migration_lock_needs_session()` | `true` | Lock-mu terlihat oleh semua sesi sampai kamu melepasnya, misalnya sebuah tabel. Migrator lalu berjalan di driver yang `keeps_session()`-nya `false` |

Adapter SQLite meng-override dua yang pertama dan membiarkan lock, karena migrator sudah memegang satu-satunya koneksi SQLite. Adapter Postgres juga mengambil advisory lock tingkat sesi untuk migrator.

```rust
use kiseri::dialect::DialectAdapter;

struct OwlAdapter;

impl DialectAdapter for OwlAdapter {
    fn supports_returning(&self) -> bool {
        true
    }
}
```

## Introspector

`DatabaseIntrospector` membaca katalog database sendiri. Ia punya dua method, dan masing-masing menerima `QueryCreator` untuk menjalankan query katalog, sehingga introspeksi juga bekerja di dalam transaksi:

| Method | Mengembalikan |
| --- | --- |
| `get_schemas(db)` | `Vec<SchemaMetadata>`. Database tanpa schema, seperti SQLite, mengembalikan daftar kosong |
| `get_tables(db, options)` | `Vec<TableMetadata>`: setiap tabel dan view beserta `ColumnMetadata`-nya (nama, tipe data sebagaimana database menamainya, apakah auto-increment, nullable, atau punya default) |

`DatabaseMetadataOptions` menyatakan apakah tabel migrator disertakan: lewati kecuali `with_internal_tables` diatur, dan hormati `migration_table` ketika ia menyebut tabel selain `kiseri_migration`. Fungsi `kiseri::introspection::query` menjalankan query katalog lewat creator. Ia menerima SQL sebagai `AssertSqlSafe<&'static str>`, sehingga teksnya dikompilasi ke crate-mu dan tidak memuat input, dan parameternya di-bind dengan placeholder dialect-mu.

```rust
use kiseri::driver::BoxFuture;
use kiseri::introspection::{DatabaseIntrospector, DatabaseMetadataOptions, SchemaMetadata, TableMetadata};
use kiseri::{QueryCreator, Result};

struct OwlIntrospector;

impl DatabaseIntrospector for OwlIntrospector {
    fn get_schemas<'a>(&'a self, _db: &'a QueryCreator) -> BoxFuture<'a, Result<Vec<SchemaMetadata>>> {
        Box::pin(async move { Ok(Vec::new()) })
    }

    fn get_tables<'a>(
        &'a self,
        _db: &'a QueryCreator,
        _options: DatabaseMetadataOptions,
    ) -> BoxFuture<'a, Result<Vec<TableMetadata>>> {
        Box::pin(async move { Ok(Vec::new()) })
    }
}
```

## Menyatukan semuanya

```rust
use std::sync::Arc;

use kiseri::dialect::{Dialect, DialectAdapter};
use kiseri::driver::{CancelStrategy, Driver, NoDriver};
use kiseri::introspection::DatabaseIntrospector;
use kiseri::query_compiler::QueryCompiler;

#[derive(Clone)]
pub struct OwlDialect {
    driver: Arc<dyn Driver>,
    cancel_strategy: CancelStrategy,
}

impl OwlDialect {
    pub fn new(driver: impl Driver + 'static) -> Self {
        Self { driver: Arc::new(driver), cancel_strategy: CancelStrategy::default() }
    }

    pub fn compile_only() -> Self {
        Self::new(NoDriver)
    }
}

impl Dialect for OwlDialect {
    fn create_query_compiler(&self) -> Arc<dyn QueryCompiler> {
        Arc::new(OwlQueryCompiler)
    }

    fn create_adapter(&self) -> Arc<dyn DialectAdapter> {
        Arc::new(OwlAdapter)
    }

    fn create_introspector(&self) -> Arc<dyn DatabaseIntrospector> {
        Arc::new(OwlIntrospector)
    }

    fn create_driver(&self) -> Arc<dyn Driver> {
        Arc::clone(&self.driver)
    }

    fn default_cancel_strategy(&self) -> CancelStrategy {
        self.cancel_strategy
    }
}
```

Dengan itu, `Kiseri::new(OwlDialect::new(driver))` menjalankan query, dan `Kiseri::new(OwlDialect::compile_only())` mengompilasinya. Langkah berikutnya adalah [menguji driver](/guide/drivers/building/testing).
