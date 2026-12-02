# أرشيف بناءات نسخة Xbox من VI Translator

حزم تثبيت محفوظة حفظًا دائمًا، لا تعتمد على مدة صلاحية حزم GitHub Actions (14 يومًا). كل حزمة كما نزّلها CI بالضبط، وبصماتها أدناه وفي `SHA256SUMS`.

## 1.6.5 المعدّل — الإيداع `3e4e4c72e8f8ea0b0b11b40b5c743ae5f9fb0107`

- الفرع: `claude/fork-v1.6.5`، والفرع المرجعي: `claude/fork-v1.6.5-3e4e4c7`.
- تشغيل CI: Fork build (Windows x64) رقم 46491599429، وFork guard رقم 46491599265، وكلاهما ناجح.
- `1.6.5-3e4e4c7/vi-translator-xbox-windows-x64.zip` (27,992,746 بايت): الحزمة كما رفعها CI.
  - بداخلها `vi-translator-xbox-windows-x64-3e4e4c7.exe` (77,199,872 بايت)، بصمته SHA-256:
    `2bbe72ee11eaa0f2f3851eae9fa660467388b5523c0be2928ab024b410df9529` (كما في سجل البناء).
- `1.6.5-3e4e4c7/vi-translator-xbox-measurement-tools.zip` (4,776,135 بايت): أدوات القياس للبناء نفسه.

التحقق على Windows:

```powershell
Get-FileHash .\vi-translator-xbox-windows-x64.zip -Algorithm SHA256
Get-FileHash .\vi-translator-xbox-windows-x64-3e4e4c7.exe -Algorithm SHA256
```
