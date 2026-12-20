---
title: Operasional
description: "Tangani hal yang salah atau berjalan lama di program Kiseri yang sedang berjalan: tipe Error, membatalkan query yang di-drop, dan mencatat setiap query."
---

# Operasional

Apa yang terjadi di sekitar sebuah query setelah berjalan: bagaimana kegagalan sampai kepadamu, apa yang dilakukan future yang di-drop terhadap query di baliknya, dan cara melihat setiap query yang berjalan.

| Halaman | Baca ini kalau |
| --- | --- |
| [Error](/guide/operations/errors) | Kamu mencocokkan sebuah `Error`, atau membedakan kegagalan constraint dari error database lainnya |
| [Pembatalan](/guide/operations/cancellation) | Timeout atau `select!` men-drop query yang sedang berjalan, dan kamu memilih apa yang terjadi padanya |
| [Logging query](/guide/operations/logging) | Kamu mencatat SQL, durasi, jumlah row, dan hasil setiap query sebagai event `tracing` |
