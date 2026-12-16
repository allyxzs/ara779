//! CLI do ARA 779 · Migrações Seguras:
//! demo, planejar, grafico, serve, --version, --help.

use std::process::ExitCode;

use ara779::exemplo::relatorio_demo;
use ara779::grafico::grafico_svg;
use ara779::json::{self, relatorio_json};
use ara779::nucleo::{planejar, relatorio_texto};
use ara779::web::{servir, PORTA_PADRAO};

const VERSAO: &str = env!("CARGO_PKG_VERSION");

const AJUDA: &str = "\
ARA 779 · Migrações Seguras — a ponte provisória sobre o rio
Schema sem downtime: plano expand-contract com fases, locks estimados,
compatibilidade com a app antiga/nova, alertas e rollback por passo.

Uso:
  ara779 demo                          planeja a migração de demonstração
  ara779 planejar <plano.json>         planeja a partir de um JSON local
  ara779 planejar <plano.json> --json  relatório em JSON
  ara779 grafico [caminho]             gera o SVG da ponte (padrão: assets/grafico.svg)
  ara779 serve [porta]                 ponte interativa em http://127.0.0.1:7790/
  ara779 --version                     versão
  ara779 --help                        esta ajuda

O plano JSON: {\"tabela\": \"pedidos\", \"linhas\": 2500000, \"operacoes\": [
  {\"tipo\": \"adicionar_coluna\", \"coluna\": \"desconto\", \"anulavel\": true},
  {\"tipo\": \"renomear_coluna\", \"de\": \"total\", \"para\": \"total_centavos\"},
  {\"tipo\": \"criar_indice\", \"coluna\": \"cliente_id\", \"concorrente\": false},
  {\"tipo\": \"adicionar_not_null\", \"coluna\": \"cliente_id\"},
  {\"tipo\": \"adicionar_fk\", \"coluna\": \"cliente_id\", \"ref\": \"clientes\"},
  {\"tipo\": \"alterar_tipo\", \"coluna\": \"status\", \"de\": \"varchar(20)\", \"para\": \"varchar(40)\"},
  {\"tipo\": \"remover_coluna\", \"coluna\": \"obs_antiga\"}]}

`planejar` sai com código 2 se a nota ficar abaixo de 60 (útil em CI local).
Nada sai da sua máquina: o servidor escuta só em 127.0.0.1 e não há rede,
contas nem telemetria. Sem crates externas — só a stdlib do Rust.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let comando = args.first().map(|s| s.as_str()).unwrap_or("--help");
    match comando {
        "demo" => {
            println!("ARA 779 · Migrações Seguras — obra de demonstração");
            print!("{}", relatorio_texto(&relatorio_demo()));
            ExitCode::SUCCESS
        }
        "planejar" => planejar_cli(&args[1..]),
        "grafico" => {
            let caminho = args
                .get(1)
                .cloned()
                .unwrap_or_else(|| "assets/grafico.svg".to_string());
            match std::fs::write(&caminho, grafico_svg()) {
                Ok(()) => {
                    println!("gráfico da ponte escrito em {caminho}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("não consegui escrever {caminho}: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "serve" => {
            let porta = args
                .get(1)
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(PORTA_PADRAO);
            match servir(porta) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("não consegui subir o servidor na porta {porta}: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "--version" | "-V" | "version" => {
            println!("ara779 {VERSAO}");
            ExitCode::SUCCESS
        }
        "--help" | "-h" | "help" => {
            println!("{AJUDA}");
            ExitCode::SUCCESS
        }
        outro => {
            eprintln!("comando desconhecido: {outro}\n\n{AJUDA}");
            ExitCode::FAILURE
        }
    }
}

fn planejar_cli(args: &[String]) -> ExitCode {
    let Some(caminho) = args.iter().find(|a| !a.starts_with("--")) else {
        eprintln!("uso: ara779 planejar <plano.json> [--json]");
        return ExitCode::FAILURE;
    };
    let json_out = args.iter().any(|a| a == "--json");
    let texto = match std::fs::read_to_string(caminho) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("não consegui ler {caminho}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let plano = match json::analisar(&texto) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    match planejar(&plano) {
        Ok(r) => {
            if json_out {
                println!("{}", relatorio_json(&r));
            } else {
                println!("ARA 779 · Migrações Seguras");
                print!("{}", relatorio_texto(&r));
            }
            if r.nota < 60 {
                ExitCode::from(2)
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(e) => {
            eprintln!("plano inválido: {e}");
            ExitCode::FAILURE
        }
    }
}
