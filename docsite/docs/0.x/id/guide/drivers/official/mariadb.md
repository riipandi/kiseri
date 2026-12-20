---
title: MariaDB (direncanakan)
description: "Dukungan MariaDB yang direncanakan di Kiseri: akan seperti apa, dan sudah sampai mana."
---

# MariaDB (direncanakan)

:::warning Direncanakan untuk v0.4.0
Belum ada API di crate-nya, jadi tidak ada yang bisa dipakai di sini.
:::

Dukungan MariaDB di crate `kiseri-mysql`, di samping MySQL: satu driver, dengan dialect sendiri untuk bagian yang berbeda dari MySQL, seperti `returning` pada insert dan delete. Sampai saat itu [driver MySQL](/guide/drivers/official/mysql) menolak server MariaDB saat terhubung, begitu juga URL `mariadb://`, dengan pesan yang menyebut v0.4.0.

[Roadmap](/guide/roadmap#database-support) mencantumkan target rilis tiap database. Target masih bisa bergeser.
