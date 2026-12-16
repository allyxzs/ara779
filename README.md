# ARA 779 · Migrações Seguras

![Demonstração do ARA 779: as pranchas da ponte provisória são colocadas uma a uma sobre o andaime, ligando o schema velho ao novo](assets/demo.gif)

<img src="assets/logo.svg" alt="Logo do ARA 779: ponte provisória com andaime sobre o rio e placa de obra" width="96">

> **Schema sem downtime — a ponte provisória leva a app antiga e a nova ao mesmo tempo.**

O ARA 779 é um planejador de migrações **100% local**, em Rust (só a biblioteca padrão, nenhuma crate externa, parser JSON próprio). Ele recebe um plano de migração em JSON (tabela, nº de linhas, operações) e devolve o plano **expand–contract** executável: passos na ordem, fase de cada um, lock estimado, risco, rollback, alertas sobre o que o plano original tinha de perigoso e uma nota de 0 a 100 para o plano original. Nada sai da sua máquina: sem nuvem, sem conta, sem telemetria.

## As regras da obra

| Operação pedida | O que a ponte faz |
|---|---|
| `adicionar_coluna` anulável | expand direto: só metadados (~5 ms), app antiga ignora |
| `adicionar_coluna` NOT NULL sem default | alerta; vira expand anulável → backfill em lotes de 10 mil → NOT NULL via `CHECK NOT VALID` + `VALIDATE` |
| `renomear_coluna` | alerta (quebra a app antiga na hora); vira coluna nova → dual-write + backfill → troca de leitura → contract |
| `criar_indice` sem `concorrente` em tabela grande (≥100 mil linhas) | alerta com o tempo de lock de escrita; corrigido para `CREATE INDEX CONCURRENTLY` |
| `adicionar_not_null` | conferir zero NULLs → `CHECK NOT VALID` + `VALIDATE` + `SET NOT NULL` (sem scan com lock) |
| `adicionar_fk` | FK `NOT VALID` (inserts novos já checados) → `VALIDATE CONSTRAINT` sem travar escrita |
| `alterar_tipo` alargando (`varchar(20)`→`varchar(40)`) | só metadados, seguro |
| `alterar_tipo` estreitando/trocando | alerta; coluna nova tipada → conversão em lotes (quarentena) → contract |
| `remover_coluna` | contract: parar de usar na app, observar um ciclo, só então `DROP` (sem volta — backup é o rollback) |
| default volátil em tabela grande | alerta: reescreve a tabela com lock; prefira anulável + backfill |

**Nota do plano original:** começa em 100 e desconta pelo perigo do pedido (índice travando escrita −25, renomear/trocar tipo −20, NOT NULL sem default −15, remover coluna/NOT NULL direto −10). ≥85 "ponte firme", ≥60 "ponte provisória segura, com andaime", abaixo disso "não atravesse assim". Os locks são **estimativas determinísticas** a partir do nº de linhas, para comparar planos — meça no seu banco antes da obra de verdade.

## Exemplo real (a demo)

O plano de demonstração ([`exemplo/migracao.json`](exemplo/migracao.json)) mexe em `pedidos` (2,5 milhões de linhas) com 5 operações — incluindo um rename, um índice sem concorrência e um drop. Rodando `./bin/ara779 demo`:

```text
Migração em pedidos (2500000 linhas, 5 operações) -> 10 passos expand-contract
Nota do plano original: 35 /100 — não atravesse assim: o plano original fecharia a ponte (downtime/quebra)
Lock total estimado: 25 ms · backfill: 250 lotes de 10000 · app antiga compatível durante o expand: não (exige as fases)
  1. [expand] Adicionar coluna anulável desconto_centavos (lock: metadados, 5 ms, risco baixo)
  2. [expand] Adicionar coluna nova total_centavos (anulável) (lock: metadados, 5 ms, risco baixo)
  3. [transicao] Dual-write total + total_centavos e backfill em 250 lotes (lock: nenhum, 0 ms, risco medio)
  4. [transicao] Trocar a leitura para total_centavos (lock: nenhum, 0 ms, risco medio)
  5. [contract] Remover a coluna antiga total (lock: metadados, 5 ms, risco alto)
  6. [expand] CREATE INDEX CONCURRENTLY em cliente_id (corrigido) (lock: nenhum, 0 ms, risco baixo)
  7. [backfill] Garantir zero NULLs em cliente_id (lock: nenhum, 0 ms, risco medio)
  8. [contract] NOT NULL em cliente_id via CHECK NOT VALID + VALIDATE + SET NOT NULL (lock: metadados, 5 ms, risco baixo)
  9. [transicao] Parar de usar obs_antiga na aplicação (lock: nenhum, 0 ms, risco medio)
 10. [contract] DROP COLUMN obs_antiga (lock: metadados, 5 ms, risco alto)
```

Ou seja: o pedido original fecharia a ponte (o índice sozinho travaria a escrita por ~50 s), mas o plano expand–contract atravessa com ~25 ms de lock total. Cada passo no relatório completo traz detalhe e rollback.

![Print da interface: ponte provisória com andaime sobre o rio, 10 pranchas coloridas por fase e placa de obra com a nota](assets/print.png)

![Gráfico gerado pelo próprio código: a ponte provisória da demo, uma prancha por passo](assets/grafico.svg)

## Como rodar (CLI)

Requer Rust/cargo (só stdlib; o lançador compila na primeira chamada).

```bash
./bin/ara779 demo                          # obra de demonstração
./bin/ara779 planejar exemplo/migracao.json        # exit 2 se a nota for < 60
./bin/ara779 planejar meu-plano.json --json        # relatório em JSON (CI/scripts)
./bin/ara779 grafico assets/grafico.svg    # regenera a ponte SVG (determinística)
./bin/ara779 serve                         # interface web local
./bin/ara779 --version
```

## Interface web

`./bin/ara779 serve` abre a **ponte provisória com andaime sobre o rio** em <http://127.0.0.1:7790>: margem do schema velho, margem do schema novo, uma prancha colorida por passo (verde expand, âmbar backfill, verde-água transição, vermelho contract), placa de obra com a nota e as placas de aviso. A prancheta do mestre de obras planeja o seu JSON na hora.

API JSON (só localhost):

- `GET /api/health` → `{"ok":true,"agente":"ara779","versao":"1.0.0","porta":7790}`
- `GET /api/demo` → relatório da demo
- `POST /api/planejar` com `{"plano": {...}}` (ou o plano direto) → relatório completo (400 se inválido)

## Testes

```bash
make test    # cargo test (11 testes: núcleo, parser JSON, gráfico, rotas)
make check   # testes + gráfico byte a byte + demo
```

## Privacidade

Tudo roda localmente: sem rede externa, sem CDN, sem telemetria e sem crates. O servidor escuta só em `127.0.0.1:7790` e o seu plano de migração nunca sai da máquina.

## Licença

MIT © 2026 allyxzs. Família ARA 7xx — Engenharia & Qualidade.
