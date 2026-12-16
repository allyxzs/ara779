//! Plano de demonstração embutido (idêntico a exemplo/migracao.json).

use crate::json;
use crate::nucleo::{planejar, Relatorio};

pub const PLANO_DEMO: &str = r#"{"tabela": "pedidos", "linhas": 2500000, "operacoes": [{"tipo": "adicionar_coluna", "coluna": "desconto_centavos", "anulavel": true}, {"tipo": "renomear_coluna", "de": "total", "para": "total_centavos"}, {"tipo": "criar_indice", "coluna": "cliente_id", "concorrente": false}, {"tipo": "adicionar_not_null", "coluna": "cliente_id"}, {"tipo": "remover_coluna", "coluna": "obs_antiga"}]}"#;

pub fn relatorio_demo() -> Relatorio {
    let plano = json::analisar(PLANO_DEMO).expect("plano demo é JSON válido");
    planejar(&plano).expect("plano demo é planejável")
}
