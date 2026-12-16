//! Núcleo do ARA 779: transforma operações de schema num plano
//! expand–contract sem downtime.
//!
//! Regras (PostgreSQL como referência, princípios valem em geral):
//! - adicionar coluna anulável (ou com default constante): só metadados,
//!   lock de milissegundos — fase *expand*.
//! - coluna NOT NULL sem default, renomear, trocar tipo estreitando e
//!   remover coluna quebram a aplicação antiga se feitos de uma vez:
//!   viram expand → backfill em lotes → dual-write/leitura nova →
//!   *contract* só depois que nenhum código usa o formato velho.
//! - índice sem CONCURRENTLY trava escrita; NOT NULL/FK diretos fazem
//!   scan com lock — o plano usa constraint NOT VALID + VALIDATE.
//! Locks e tempos são estimativas determinísticas a partir do nº de
//! linhas (não medem o seu banco): servem para comparar planos.

use crate::json::Valor;

pub const LOTE_BACKFILL: u64 = 10_000;
pub const LINHAS_TABELA_GRANDE: u64 = 100_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Passo {
    pub fase: String, // expand | backfill | transicao | contract
    pub titulo: String,
    pub detalhe: String,
    pub lock: String, // nenhum | metadados | escrita | leitura-e-escrita
    pub lock_ms: u64,
    pub risco: String, // baixo | medio | alto
    pub rollback: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Relatorio {
    pub tabela: String,
    pub linhas: u64,
    pub operacoes: usize,
    pub passos: Vec<Passo>,
    pub alertas: Vec<String>,
    pub nota: i64,
    pub veredito: String,
    pub lock_total_ms: u64,
    pub app_antiga_compativel: bool,
    pub app_nova_compativel: bool,
    pub backfill_lotes: u64,
}

fn passo(fase: &str, titulo: String, detalhe: String, lock: &str, lock_ms: u64,
         risco: &str, rollback: String) -> Passo {
    Passo {
        fase: fase.to_string(),
        titulo,
        detalhe,
        lock: lock.to_string(),
        lock_ms,
        risco: risco.to_string(),
        rollback,
    }
}

fn texto_obrigatorio(op: &Valor, campo: &str, tipo: &str) -> Result<String, String> {
    op.campo(campo)
        .and_then(|v| v.texto())
        .map(|s| s.to_string())
        .ok_or_else(|| format!("operação {tipo}: falta o campo texto '{campo}'"))
}

fn lotes(linhas: u64) -> u64 {
    linhas.div_ceil(LOTE_BACKFILL)
}

/// varchar(20) -> varchar(40) é alargar (seguro); o resto é troca de tipo.
fn alargamento(de: &str, para: &str) -> bool {
    let parse = |s: &str| -> Option<(String, u64)> {
        let s = s.trim().to_lowercase();
        let abre = s.find('(')?;
        let fecha = s.find(')')?;
        Some((s[..abre].to_string(), s[abre + 1..fecha].parse().ok()?))
    };
    match (parse(de), parse(para)) {
        (Some((t1, n1)), Some((t2, n2))) => t1 == t2 && n2 >= n1,
        _ => de.eq_ignore_ascii_case(para),
    }
}

pub fn planejar(plano: &Valor) -> Result<Relatorio, String> {
    let tabela = plano
        .campo("tabela")
        .and_then(|v| v.texto())
        .ok_or("plano precisa do campo texto 'tabela'")?
        .to_string();
    let linhas = plano
        .campo("linhas")
        .and_then(|v| v.numero())
        .ok_or("plano precisa do campo numérico 'linhas'")?;
    if !(0.0..=1e12).contains(&linhas) {
        return Err("'linhas' fora do intervalo plausível (0 a 1e12)".to_string());
    }
    let linhas = linhas as u64;
    let operacoes = plano
        .campo("operacoes")
        .and_then(|v| v.lista())
        .ok_or("plano precisa de 'operacoes' (lista)")?;
    if operacoes.is_empty() {
        return Err("'operacoes' está vazia: nada para planejar".to_string());
    }
    let grande = linhas >= LINHAS_TABELA_GRANDE;
    // scan/indexação estimados: ~50 mil linhas/s num índice, lock incluso
    let ms_scan = (linhas / 50).max(5); // linhas/50000 s em ms
    let mut passos: Vec<Passo> = Vec::new();
    let mut alertas: Vec<String> = Vec::new();
    let mut nota: i64 = 100;
    let mut app_antiga = true;
    let mut backfill_lotes = 0u64;

    for op in operacoes {
        let tipo = op
            .campo("tipo")
            .and_then(|v| v.texto())
            .ok_or("cada operação precisa do campo texto 'tipo'")?;
        match tipo {
            "adicionar_coluna" => {
                let coluna = texto_obrigatorio(op, "coluna", tipo)?;
                let anulavel = op.campo("anulavel").and_then(|v| v.bool()).unwrap_or(true);
                let default_volatil = op
                    .campo("default_volatil")
                    .and_then(|v| v.bool())
                    .unwrap_or(false);
                if default_volatil && grande {
                    alertas.push(format!(
                        "{coluna}: default volátil (ex.: random()/now() por linha) reescreve a tabela inteira com lock — adicione anulável e faça backfill"));
                    nota -= 20;
                }
                if anulavel {
                    passos.push(passo("expand",
                        format!("Adicionar coluna anulável {coluna}"),
                        format!("ALTER TABLE {tabela} ADD COLUMN {coluna} (anulável); app antiga ignora, app nova já pode escrever"),
                        "metadados", 5, "baixo",
                        format!("ALTER TABLE {tabela} DROP COLUMN {coluna}")));
                } else {
                    alertas.push(format!(
                        "{coluna}: NOT NULL sem default quebra inserts da app antiga e exige scan — o plano quebra em expand + backfill + NOT NULL validado"));
                    nota -= 15;
                    app_antiga = false;
                    backfill_lotes += lotes(linhas);
                    passos.push(passo("expand",
                        format!("Adicionar {coluna} anulável (ainda sem NOT NULL)"),
                        format!("ALTER TABLE {tabela} ADD COLUMN {coluna}; deploy da app escrevendo a coluna"),
                        "metadados", 5, "baixo",
                        format!("ALTER TABLE {tabela} DROP COLUMN {coluna}")));
                    passos.push(passo("backfill",
                        format!("Backfill de {coluna} em {} lotes de {}", lotes(linhas), LOTE_BACKFILL),
                        "UPDATE por faixa de id com pausa entre lotes; idempotente e retomável".to_string(),
                        "nenhum", 0, "medio",
                        "parar o backfill; linhas já preenchidas ficam".to_string()));
                    passos.push(passo("contract",
                        format!("Fechar NOT NULL em {coluna} via CHECK NOT VALID + VALIDATE"),
                        "ADD CONSTRAINT CHECK (coluna IS NOT NULL) NOT VALID; VALIDATE CONSTRAINT; SET NOT NULL; DROP CONSTRAINT".to_string(),
                        "metadados", 5, "baixo",
                        format!("ALTER TABLE {tabela} ALTER COLUMN {coluna} DROP NOT NULL")));
                }
            }
            "renomear_coluna" => {
                let de = texto_obrigatorio(op, "de", tipo)?;
                let para = texto_obrigatorio(op, "para", tipo)?;
                alertas.push(format!(
                    "renomear {de} -> {para} de uma vez quebra a app antiga na hora — o plano usa coluna nova + dual-write"));
                nota -= 20;
                app_antiga = false;
                backfill_lotes += lotes(linhas);
                passos.push(passo("expand",
                    format!("Adicionar coluna nova {para} (anulável)"),
                    format!("ALTER TABLE {tabela} ADD COLUMN {para}; {de} continua existindo"),
                    "metadados", 5, "baixo",
                    format!("ALTER TABLE {tabela} DROP COLUMN {para}")));
                passos.push(passo("transicao",
                    format!("Dual-write {de} + {para} e backfill em {} lotes", lotes(linhas)),
                    "app escreve nas duas colunas (trigger ou código); backfill copia o histórico".to_string(),
                    "nenhum", 0, "medio",
                    "voltar a escrever só na coluna antiga".to_string()));
                passos.push(passo("transicao",
                    format!("Trocar a leitura para {para}"),
                    "deploy lendo a coluna nova; monitorar divergência entre as duas".to_string(),
                    "nenhum", 0, "medio",
                    format!("voltar a ler {de} (ainda íntegra)")));
                passos.push(passo("contract",
                    format!("Remover a coluna antiga {de}"),
                    "só depois de nenhum deploy referenciar o nome velho".to_string(),
                    "metadados", 5, "alto",
                    format!("sem volta simples: restaurar {de} exige novo expand + backfill a partir de {para}")));
            }
            "criar_indice" => {
                let coluna = texto_obrigatorio(op, "coluna", tipo)?;
                let concorrente = op.campo("concorrente").and_then(|v| v.bool()).unwrap_or(false);
                if concorrente {
                    passos.push(passo("expand",
                        format!("CREATE INDEX CONCURRENTLY em {coluna}"),
                        "constrói sem travar escrita; pode demorar, mas a ponte fica aberta".to_string(),
                        "nenhum", 0, "baixo",
                        "DROP INDEX CONCURRENTLY".to_string()));
                } else if grande {
                    alertas.push(format!(
                        "índice em {coluna} sem CONCURRENTLY trava a escrita por ~{} s numa tabela de {} linhas — trocado por CONCURRENTLY no plano",
                        ms_scan / 1000, linhas));
                    nota -= 25;
                    passos.push(passo("expand",
                        format!("CREATE INDEX CONCURRENTLY em {coluna} (corrigido)"),
                        format!("o pedido original travaria a escrita por ~{} ms; concorrente não trava", ms_scan),
                        "nenhum", 0, "baixo",
                        "DROP INDEX CONCURRENTLY".to_string()));
                } else {
                    passos.push(passo("expand",
                        format!("Criar índice em {coluna}"),
                        format!("tabela pequena: lock de escrita estimado em {ms_scan} ms é aceitável"),
                        "escrita", ms_scan, "baixo",
                        "DROP INDEX".to_string()));
                }
            }
            "adicionar_not_null" => {
                let coluna = texto_obrigatorio(op, "coluna", tipo)?;
                if grande {
                    alertas.push(format!(
                        "SET NOT NULL direto em {coluna} faz scan com lock; o plano valida antes sem travar"));
                    nota -= 10;
                }
                passos.push(passo("backfill",
                    format!("Garantir zero NULLs em {coluna}"),
                    "SELECT count(*) WHERE coluna IS NULL; corrigir/backfill do que houver".to_string(),
                    "nenhum", 0, "medio",
                    "nada a desfazer".to_string()));
                passos.push(passo("contract",
                    format!("NOT NULL em {coluna} via CHECK NOT VALID + VALIDATE + SET NOT NULL"),
                    "a validação lê sem lock forte; o SET final é só metadados".to_string(),
                    "metadados", 5, "baixo",
                    format!("ALTER TABLE {tabela} ALTER COLUMN {coluna} DROP NOT NULL")));
            }
            "adicionar_fk" => {
                let coluna = texto_obrigatorio(op, "coluna", tipo)?;
                let ref_tabela = texto_obrigatorio(op, "ref", tipo)?;
                passos.push(passo("expand",
                    format!("FK {coluna} -> {ref_tabela} como NOT VALID"),
                    "ADD CONSTRAINT ... FOREIGN KEY ... NOT VALID: inserts novos já são checados, histórico ainda não".to_string(),
                    "metadados", 5, "baixo",
                    "DROP CONSTRAINT".to_string()));
                passos.push(passo("contract",
                    format!("VALIDATE CONSTRAINT da FK {coluna}"),
                    "valida o histórico sem lock de escrita".to_string(),
                    "nenhum", 0, "medio",
                    "DROP CONSTRAINT (volta ao estado sem FK)".to_string()));
            }
            "alterar_tipo" => {
                let coluna = texto_obrigatorio(op, "coluna", tipo)?;
                let de = texto_obrigatorio(op, "de", tipo)?;
                let para = texto_obrigatorio(op, "para", tipo)?;
                if alargamento(&de, &para) {
                    passos.push(passo("expand",
                        format!("Alargar {coluna}: {de} -> {para}"),
                        "alargamento é só metadados nos bancos comuns; app antiga segue compatível".to_string(),
                        "metadados", 5, "baixo",
                        format!("ALTER TABLE {tabela} ALTER COLUMN {coluna} TYPE {de} (se couber)")));
                } else {
                    alertas.push(format!(
                        "trocar {coluna} de {de} para {para} reescreve a tabela e pode quebrar a app antiga — o plano usa coluna nova + backfill"));
                    nota -= 20;
                    app_antiga = false;
                    backfill_lotes += lotes(linhas);
                    passos.push(passo("expand",
                        format!("Adicionar {coluna}_novo ({para}) anulável"),
                        "dual-write com conversão; valores que não convertem vão para quarentena".to_string(),
                        "metadados", 5, "medio",
                        format!("ALTER TABLE {tabela} DROP COLUMN {coluna}_novo")));
                    passos.push(passo("backfill",
                        format!("Converter histórico em {} lotes", lotes(linhas)),
                        "conferir contagem de quarentena antes de trocar a leitura".to_string(),
                        "nenhum", 0, "medio",
                        "parar; coluna antiga continua sendo a fonte".to_string()));
                    passos.push(passo("contract",
                        format!("Trocar leitura para {coluna}_novo e remover {coluna} antigo"),
                        "renomear no contract, com a app já lendo o tipo novo".to_string(),
                        "metadados", 5, "alto",
                        "sem volta simples depois do drop".to_string()));
                }
            }
            "remover_coluna" => {
                let coluna = texto_obrigatorio(op, "coluna", tipo)?;
                alertas.push(format!(
                    "remover {coluna} é contract: só depois de a app parar de ler/escrever a coluna, senão quebra em produção"));
                nota -= 10;
                app_antiga = false;
                passos.push(passo("transicao",
                    format!("Parar de usar {coluna} na aplicação"),
                    "deploy sem referências à coluna; observar um ciclo completo de tráfego".to_string(),
                    "nenhum", 0, "medio",
                    "redeploy da versão anterior (coluna ainda existe)".to_string()));
                passos.push(passo("contract",
                    format!("DROP COLUMN {coluna}"),
                    "metadados; o espaço só volta num VACUUM/rewrite posterior".to_string(),
                    "metadados", 5, "alto",
                    "sem volta: dados da coluna se perdem (backup é o rollback)".to_string()));
            }
            outro => {
                return Err(format!(
                    "tipo de operação desconhecido: {outro} (use adicionar_coluna, renomear_coluna, criar_indice, adicionar_not_null, adicionar_fk, alterar_tipo, remover_coluna)"
                ));
            }
        }
    }

    let lock_total_ms: u64 = passos.iter().map(|p| p.lock_ms).sum();
    let nota = nota.clamp(0, 100);
    let veredito = if nota >= 85 {
        "ponte firme: pode atravessar sem fechar o tráfego"
    } else if nota >= 60 {
        "ponte provisória segura, com andaime: siga as fases na ordem"
    } else {
        "não atravesse assim: o plano original fecharia a ponte (downtime/quebra)"
    }
    .to_string();

    Ok(Relatorio {
        tabela,
        linhas,
        operacoes: operacoes.len(),
        passos,
        alertas,
        nota,
        veredito,
        lock_total_ms,
        app_antiga_compativel: app_antiga,
        app_nova_compativel: true,
        backfill_lotes,
    })
}

pub fn relatorio_texto(r: &Relatorio) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        "Migração em {} ({} linhas, {} operações) -> {} passos expand-contract\n",
        r.tabela, r.linhas, r.operacoes, r.passos.len()
    ));
    s.push_str(&format!(
        "Nota do plano original: {} /100 — {}\nLock total estimado: {} ms · backfill: {} lotes de {} · app antiga compatível durante o expand: {}\n",
        r.nota,
        r.veredito,
        r.lock_total_ms,
        r.backfill_lotes,
        LOTE_BACKFILL,
        if r.app_antiga_compativel { "sim" } else { "não (exige as fases)" }
    ));
    for (i, p) in r.passos.iter().enumerate() {
        s.push_str(&format!(
            "  {}. [{}] {} (lock: {}, {} ms, risco {})\n      {}\n      rollback: {}\n",
            i + 1, p.fase, p.titulo, p.lock, p.lock_ms, p.risco, p.detalhe, p.rollback
        ));
    }
    if !r.alertas.is_empty() {
        s.push_str("Alertas do plano original:\n");
        for a in &r.alertas {
            s.push_str(&format!("  ! {a}\n"));
        }
    }
    s
}
