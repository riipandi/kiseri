---
title: Completion dan exit code
description: Cetak skrip shell completion untuk bash, zsh, fish, elvish, atau PowerShell, dan arti exit code kiseri.
---

# Completion dan exit code

:::warning Belum dirilis
Perintah di halaman ini sudah jalan di repositori, di SQLite dan Postgres. Belum ada yang dirilis, dan nama serta flag bisa berubah sebelum v0.1.0. [Perintah `kiseri`](/guide/cli) menjelaskan cara membangun binary dari checkout.
:::

## completions {#completions}

`kiseri completions <shell>` mencetak skrip completion ke stdout. Shell-nya adalah `bash`, `elvish`, `fish`, `powershell`, atau `zsh`. Untuk zsh:

```sh
kiseri completions zsh > ~/.zfunc/_kiseri
```

## Exit code dan error

| Kode | Artinya |
| --- | --- |
| 0 | Perintah berhasil |
| 1 | Perintah gagal: config yang salah, error database, error migration, konfirmasi yang ditolak |
| 2 | Kesalahan penggunaan, seperti perintah yang tidak dikenal atau dua flag yang bertentangan. clap yang mencetaknya |

Progres dan hasil masuk ke stdout. Kegagalan masuk ke stderr sebagai `error: <message>`, diikuti satu baris `caused by:` untuk setiap penyebab yang belum ada di pesan itu. Migration yang gagal mencetak baris migration yang selesai sebelumnya. Perintah yang diserahkan ke [runner](/guide/cli/migrations#rust-migrations) keluar dengan kode milik runner.
