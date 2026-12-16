//! Gráfico SVG determinístico: a ponte provisória sobre o rio, uma
//! prancha por passo do plano demo, colorida pela fase.

use crate::exemplo::relatorio_demo;
use crate::json::escapar;

fn cor_fase(fase: &str) -> &'static str {
    match fase {
        "expand" => "#4c956c",
        "backfill" => "#e0a458",
        "transicao" => "#5b8e7d",
        _ => "#b3261e",
    }
}

pub fn grafico_svg() -> String {
    let r = relatorio_demo();
    let largura = 720;
    let altura = 300;
    let mut s = String::new();
    s.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{largura}\" height=\"{altura}\" viewBox=\"0 0 {largura} {altura}\">\n"
    ));
    s.push_str("<rect width=\"720\" height=\"190\" fill=\"#dcebf5\"/>\n");
    s.push_str("<rect y=\"190\" width=\"720\" height=\"110\" fill=\"#7fb3c8\"/>\n");
    for i in 0..6 {
        let y = 208 + i * 15;
        s.push_str(&format!(
            "<path d=\"M0 {y} q60 -8 120 0 t120 0 t120 0 t120 0 t120 0 t120 0\" stroke=\"#a8cfe0\" stroke-width=\"3\" fill=\"none\"/>\n"
        ));
    }
    s.push_str(&format!(
        "<text x=\"24\" y=\"36\" font-family=\"Georgia,serif\" font-size=\"20\" fill=\"#22333b\">ARA 779 — ponte provisória da migração (demo: {} · {} linhas)</text>\n",
        escapar(&r.tabela), r.linhas
    ));
    s.push_str(&format!(
        "<text x=\"24\" y=\"58\" font-family=\"Georgia,serif\" font-size=\"13\" fill=\"#4a5a63\">nota do plano original {}/100 · {} passos · lock total estimado {} ms · uma prancha por passo</text>\n",
        r.nota, r.passos.len(), r.lock_total_ms
    ));
    // margens do rio
    s.push_str("<path d=\"M0 190 L90 150 L90 300 L0 300 Z\" fill=\"#8a7f63\"/>\n");
    s.push_str("<path d=\"M720 190 L630 150 L630 300 L720 300 Z\" fill=\"#8a7f63\"/>\n");
    s.push_str("<text x=\"14\" y=\"140\" font-family=\"Georgia,serif\" font-size=\"13\" fill=\"#22333b\">schema velho</text>\n");
    s.push_str("<text x=\"632\" y=\"140\" font-family=\"Georgia,serif\" font-size=\"13\" fill=\"#22333b\">schema novo</text>\n");
    // andaimes
    for x in [200, 360, 520] {
        s.push_str(&format!(
            "<path d=\"M{x} 262 L{} 150 M{} 262 L{x} 150 M{x} 206 H{}\" stroke=\"#6d757c\" stroke-width=\"5\"/>\n",
            x + 44, x + 44, x + 44
        ));
    }
    // pranchas = passos
    let n = r.passos.len().max(1);
    let passo_x = 540.0 / n as f64;
    for (i, p) in r.passos.iter().enumerate() {
        let x = 90.0 + i as f64 * passo_x;
        s.push_str(&format!(
            "<rect x=\"{x:.1}\" y=\"142\" width=\"{:.1}\" height=\"14\" fill=\"{}\" stroke=\"#5c4a2f\" stroke-width=\"1.5\"/>\n",
            passo_x - 3.0,
            cor_fase(&p.fase)
        ));
        s.push_str(&format!(
            "<text x=\"{:.1}\" y=\"136\" font-family=\"monospace\" font-size=\"11\" fill=\"#22333b\" text-anchor=\"middle\">{}</text>\n",
            x + passo_x / 2.0,
            i + 1
        ));
    }
    let legenda = [("expand", "#4c956c"), ("backfill", "#e0a458"),
                   ("transicao", "#5b8e7d"), ("contract", "#b3261e")];
    for (i, (nome, cor)) in legenda.iter().enumerate() {
        let x = 110 + i * 140;
        s.push_str(&format!(
            "<rect x=\"{x}\" y=\"272\" width=\"18\" height=\"12\" fill=\"{cor}\"/><text x=\"{}\" y=\"283\" font-family=\"Georgia,serif\" font-size=\"13\" fill=\"#22333b\">{nome}</text>\n",
            x + 24
        ));
    }
    s.push_str("</svg>\n");
    s
}
