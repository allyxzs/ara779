//! Testes de integração do ARA 779: núcleo expand-contract, parser JSON,
//! gráfico determinístico e roteador web (health/demo/POST/página).

use ara779::exemplo::{relatorio_demo, PLANO_DEMO};
use ara779::grafico::grafico_svg;
use ara779::json::{self, Valor};
use ara779::nucleo::{planejar, relatorio_texto};
use ara779::web::rotear;

fn plano(texto: &str) -> ara779::nucleo::Relatorio {
    planejar(&json::analisar(texto).unwrap()).unwrap()
}

#[test]
fn demo_tem_10_passos_e_nota_do_plano_original() {
    let r = relatorio_demo();
    assert_eq!(r.tabela, "pedidos");
    assert_eq!(r.operacoes, 5);
    assert_eq!(r.passos.len(), 10);
    assert_eq!(r.nota, 35);
    assert_eq!(r.lock_total_ms, 25);
    assert_eq!(r.backfill_lotes, 250);
    assert!(!r.app_antiga_compativel);
    assert!(r.app_nova_compativel);
    assert_eq!(r.alertas.len(), 4);
    let fases: Vec<&str> = r.passos.iter().map(|p| p.fase.as_str()).collect();
    assert_eq!(
        fases,
        ["expand", "expand", "transicao", "transicao", "contract",
         "expand", "backfill", "contract", "transicao", "contract"]
    );
}

#[test]
fn exemplo_em_arquivo_igual_ao_demo() {
    let caminho = concat!(env!("CARGO_MANIFEST_DIR"), "/exemplo/migracao.json");
    let arquivo = std::fs::read_to_string(caminho).unwrap();
    assert_eq!(arquivo.trim(), PLANO_DEMO);
}

#[test]
fn coluna_anulavel_e_segura_e_nota_100() {
    let r = plano(
        r#"{"tabela":"t","linhas":5000000,"operacoes":[
            {"tipo":"adicionar_coluna","coluna":"x","anulavel":true}]}"#,
    );
    assert_eq!(r.nota, 100);
    assert_eq!(r.passos.len(), 1);
    assert_eq!(r.passos[0].lock_ms, 5);
    assert!(r.app_antiga_compativel);
    assert!(r.alertas.is_empty());
}

#[test]
fn not_null_sem_default_vira_expand_backfill_contract() {
    let r = plano(
        r#"{"tabela":"t","linhas":25000,"operacoes":[
            {"tipo":"adicionar_coluna","coluna":"x","anulavel":false}]}"#,
    );
    let fases: Vec<&str> = r.passos.iter().map(|p| p.fase.as_str()).collect();
    assert_eq!(fases, ["expand", "backfill", "contract"]);
    assert_eq!(r.backfill_lotes, 3); // ceil(25000/10000)
    assert!(r.alertas[0].contains("NOT NULL sem default"));
}

#[test]
fn indice_sem_concurrently_em_tabela_grande_e_corrigido() {
    let r = plano(
        r#"{"tabela":"t","linhas":1000000,"operacoes":[
            {"tipo":"criar_indice","coluna":"c","concorrente":false}]}"#,
    );
    assert!(r.passos[0].titulo.contains("CONCURRENTLY"));
    assert_eq!(r.passos[0].lock_ms, 0);
    assert_eq!(r.nota, 75);
    // tabela pequena: lock curto aceitável, sem alerta
    let p = plano(
        r#"{"tabela":"t","linhas":1000,"operacoes":[
            {"tipo":"criar_indice","coluna":"c","concorrente":false}]}"#,
    );
    assert_eq!(p.nota, 100);
    assert_eq!(p.passos[0].lock, "escrita");
}

#[test]
fn alargar_varchar_e_seguro_estreitar_nao() {
    let ok = plano(
        r#"{"tabela":"t","linhas":1000000,"operacoes":[
            {"tipo":"alterar_tipo","coluna":"s","de":"varchar(20)","para":"varchar(40)"}]}"#,
    );
    assert_eq!(ok.nota, 100);
    assert_eq!(ok.passos.len(), 1);
    let ruim = plano(
        r#"{"tabela":"t","linhas":1000000,"operacoes":[
            {"tipo":"alterar_tipo","coluna":"s","de":"varchar(40)","para":"varchar(20)"}]}"#,
    );
    assert_eq!(ruim.passos.len(), 3);
    assert!(ruim.alertas[0].contains("reescreve"));
}

#[test]
fn fk_usa_not_valid_e_validate() {
    let r = plano(
        r#"{"tabela":"pedidos","linhas":900000,"operacoes":[
            {"tipo":"adicionar_fk","coluna":"cliente_id","ref":"clientes"}]}"#,
    );
    assert_eq!(r.passos.len(), 2);
    assert!(r.passos[0].titulo.contains("NOT VALID"));
    assert!(r.passos[1].titulo.contains("VALIDATE"));
    assert_eq!(r.lock_total_ms, 5);
}

#[test]
fn erros_claros_de_plano_e_json() {
    assert!(planejar(&json::analisar(r#"{"linhas":1,"operacoes":[]}"#).unwrap()).is_err());
    assert!(planejar(
        &json::analisar(r#"{"tabela":"t","linhas":1,"operacoes":[]}"#).unwrap()
    )
    .unwrap_err()
    .contains("vazia"));
    assert!(planejar(
        &json::analisar(r#"{"tabela":"t","linhas":1,"operacoes":[{"tipo":"explodir"}]}"#).unwrap()
    )
    .unwrap_err()
    .contains("desconhecido"));
    assert!(json::analisar("{quebrado").is_err());
    assert!(json::analisar("[1,2] resto").is_err());
}

#[test]
fn parser_json_tipos_e_escapes() {
    let v = json::analisar(
        r#"{"a":[1,-2.5,true,null,"çã\"o"],"b":{"c":"x\ny"}}"#,
    )
    .unwrap();
    let a = v.campo("a").unwrap().lista().unwrap();
    assert_eq!(a[0], Valor::Numero(1.0));
    assert_eq!(a[2], Valor::Bool(true));
    assert_eq!(a[4].texto(), Some("çã\"o"));
    assert_eq!(v.campo("b").unwrap().campo("c").unwrap().texto(), Some("x\ny"));
}

#[test]
fn grafico_e_texto_deterministicos() {
    assert_eq!(grafico_svg(), grafico_svg());
    assert!(grafico_svg().contains("ponte provisória"));
    let texto = relatorio_texto(&relatorio_demo());
    assert!(texto.contains("Nota do plano original: 35 /100"));
    assert!(texto.contains("10 passos"));
}

#[test]
fn rotas_health_demo_post_e_pagina() {
    let (status, _, corpo) = rotear("GET", "/api/health", "");
    assert_eq!(status, 200);
    assert!(corpo.contains("\"ok\":true"));
    assert!(corpo.contains("\"agente\":\"ara779\""));
    assert!(corpo.contains("\"porta\":7790"));

    let (status, _, corpo) = rotear("GET", "/api/demo", "");
    assert_eq!(status, 200);
    let demo = json::analisar(&corpo).unwrap();
    assert_eq!(demo.campo("nota").unwrap().numero(), Some(35.0));
    assert_eq!(demo.campo("passos").unwrap().lista().unwrap().len(), 10);

    let (status, _, corpo) = rotear("POST", "/api/planejar", PLANO_DEMO);
    assert_eq!(status, 200);
    assert!(corpo.contains("\"tabela\":\"pedidos\""));

    let embrulhado = format!("{{\"plano\":{PLANO_DEMO}}}");
    let (status, _, _) = rotear("POST", "/api/planejar", &embrulhado);
    assert_eq!(status, 200);

    let (status, _, corpo) = rotear("POST", "/api/planejar", "{quebrado");
    assert_eq!(status, 400);
    assert!(corpo.contains("erro"));

    let (status, _, pagina) = rotear("GET", "/", "");
    assert_eq!(status, 200);
    assert!(pagina.contains("ponte provisória"));
    assert!(pagina.contains("andaime"));

    assert_eq!(rotear("GET", "/nada", "").0, 404);
    assert_eq!(rotear("DELETE", "/api/demo", "").0, 405);
}
