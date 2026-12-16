# Changelog

## 1.0.0 — 2026-12-16

- Lançamento inicial do ARA 779 · Migrações Seguras (família 7xx,
  Engenharia & Qualidade).
- Planejador expand–contract local em Rust (só stdlib, parser JSON
  próprio): adicionar coluna (anulável/NOT NULL), renomear com
  dual-write, índice concorrente, NOT NULL e FK via NOT VALID +
  VALIDATE, troca de tipo (alargar vs. estreitar) e remoção de coluna
  como contract — com fases, locks estimados, risco, rollback por
  passo, alertas e nota do plano original.
- CLI: `demo`, `planejar <plano.json> [--json]` (exit 2 se nota < 60),
  `grafico`, `serve`, `--version`, `--help`.
- Interface web-objeto: ponte provisória com andaime sobre o rio em
  http://127.0.0.1:7790/ (HTML/CSS/JS inline, sem CDN), uma prancha
  por passo e prancheta para planejar outro JSON.
- API JSON local: `GET /api/health`, `GET /api/demo`,
  `POST /api/planejar`.
- `assets/grafico.svg` gerado pelo próprio código, determinístico.
