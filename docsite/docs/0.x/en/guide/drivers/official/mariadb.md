---
title: MariaDB (planned)
description: "The planned MariaDB support in Kiseri: what it will be, and where it stands."
---

# MariaDB (planned)

:::warning Planned for v0.4.0
No crate API exists yet, so nothing here can be used.
:::

MariaDB support in the `kiseri-mysql` crate, next to MySQL: one driver, and a dialect of its own where MariaDB departs from MySQL, such as `returning` on insert and delete. Until then the [MySQL driver](/guide/drivers/official/mysql) refuses a MariaDB server when it connects, and a `mariadb://` URL, with a message that names v0.4.0.

The [roadmap](/guide/roadmap#database-support) lists the release each database targets. A target can still move.
