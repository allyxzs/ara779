//! Servidor web local (só 127.0.0.1) e a página-objeto: a ponte
//! provisória com andaime sobre o rio — cada passo do plano é uma
//! prancha; o tráfego (app antiga e nova) atravessa sem fechar.
//! HTML/CSS/JS inline, sem CDN, 100% offline.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use crate::exemplo::{relatorio_demo, PLANO_DEMO};
use crate::json::{self, relatorio_json};
use crate::nucleo::planejar;

pub const PORTA_PADRAO: u16 = 7790;
const JSON: &str = "application/json; charset=utf-8";
const HTML: &str = "text/html; charset=utf-8";

pub fn servir(porta: u16) -> std::io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", porta))?;
    println!(
        "ARA 779 · Migrações Seguras — ponte provisória em http://127.0.0.1:{}/ (Ctrl+C para fechar)",
        porta
    );
    for fluxo in listener.incoming() {
        if let Ok(mut s) = fluxo {
            let _ = atender(&mut s);
        }
    }
    Ok(())
}

fn atender(s: &mut TcpStream) -> std::io::Result<()> {
    let mut dados: Vec<u8> = Vec::new();
    let mut buf = [0u8; 8192];
    let mut fim_cabecalho: Option<usize> = None;
    let mut tamanho_corpo = 0usize;
    loop {
        let lidos = s.read(&mut buf)?;
        if lidos == 0 {
            break;
        }
        dados.extend_from_slice(&buf[..lidos]);
        if dados.len() > 1_048_576 {
            break;
        }
        if fim_cabecalho.is_none() {
            if let Some(pos) = dados.windows(4).position(|w| w == b"\r\n\r\n") {
                fim_cabecalho = Some(pos + 4);
                let cab = String::from_utf8_lossy(&dados[..pos]).to_lowercase();
                for linha in cab.lines() {
                    if let Some(v) = linha.strip_prefix("content-length:") {
                        tamanho_corpo = v.trim().parse().unwrap_or(0);
                    }
                }
            }
        }
        if let Some(fim) = fim_cabecalho {
            if dados.len() >= fim + tamanho_corpo {
                break;
            }
        }
    }
    let texto = String::from_utf8_lossy(&dados);
    let primeira = texto.lines().next().unwrap_or("");
    let mut partes = primeira.split_whitespace();
    let metodo = partes.next().unwrap_or("GET");
    let caminho = partes.next().unwrap_or("/");
    let corpo = match texto.find("\r\n\r\n") {
        Some(pos) => &texto[pos + 4..],
        None => "",
    };
    let (status, tipo, resposta) = rotear(metodo, caminho, corpo);
    let razao = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "OK",
    };
    let cabecalho = format!(
        "HTTP/1.1 {status} {razao}\r\nContent-Type: {tipo}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        resposta.len()
    );
    s.write_all(cabecalho.as_bytes())?;
    s.write_all(resposta.as_bytes())?;
    s.flush()
}

/// Roteador puro (testável sem socket).
pub fn rotear(metodo: &str, caminho: &str, corpo: &str) -> (u16, &'static str, String) {
    let caminho = caminho.split('?').next().unwrap_or("/");
    match (metodo, caminho) {
        ("GET", "/") => (200, HTML, pagina()),
        ("GET", "/api/health") => (
            200,
            JSON,
            format!(
                "{{\"ok\":true,\"agente\":\"ara779\",\"versao\":\"1.0.0\",\"porta\":{PORTA_PADRAO}}}"
            ),
        ),
        ("GET", "/api/demo") => (200, JSON, relatorio_json(&relatorio_demo())),
        ("POST", "/api/planejar") => {
            let valor = match json::analisar(corpo) {
                Ok(v) => v,
                Err(e) => {
                    return (400, JSON, format!("{{\"erro\":\"{}\"}}", json::escapar(&e)));
                }
            };
            // aceita {"plano": {...}} ou o plano direto no corpo
            let plano = valor.campo("plano").cloned().unwrap_or(valor);
            match planejar(&plano) {
                Ok(r) => (200, JSON, relatorio_json(&r)),
                Err(e) => (400, JSON, format!("{{\"erro\":\"{}\"}}", json::escapar(&e))),
            }
        }
        (_, "/") | (_, "/api/health") | (_, "/api/demo") | (_, "/api/planejar") => (
            405,
            JSON,
            "{\"erro\":\"método não permitido nesta rota\"}".to_string(),
        ),
        _ => (404, JSON, "{\"erro\":\"rota não encontrada\"}".to_string()),
    }
}

pub fn pagina() -> String {
    let demo_bonito = {
        // só para exibição no textarea: quebra as operações em linhas
        PLANO_DEMO.replace(", {\"tipo\"", ",\n    {\"tipo\"")
            .replace("{\"tabela\"", "{\n  \"tabela\"")
            .replace("\"operacoes\": [", "\"operacoes\": [\n    ")
            .replace("]}", "\n  ]\n}")
    };
    PAGINA.replace(
        "__PLANO_DEMO__",
        &demo_bonito
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;"),
    )
}

const PAGINA: &str = r##"<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>ARA 779 · Migrações Seguras — a ponte provisória</title>
<style>
  * { box-sizing: border-box; }
  body { margin:0; font-family: Georgia, 'Times New Roman', serif; color:#22333b;
         background: linear-gradient(#dcebf5 0 420px, #e8e0cc 420px 100%); }
  /* ---------- a cena: rio, margens, andaime, pranchas ---------- */
  .cena { position:relative; height:420px; overflow:hidden;
          background: linear-gradient(#bcd9ea, #dcebf5 55%, #7fb3c8 55.5%, #5f97b0); }
  .rio { position:absolute; left:0; right:0; bottom:0; height:186px;
         background: repeating-linear-gradient(178deg, rgba(255,255,255,.18) 0 3px, transparent 3px 26px),
                     linear-gradient(#7fb3c8, #4f8299); }
  .margem { position:absolute; bottom:0; width:150px; height:230px;
            background: repeating-linear-gradient(0deg,#9a8c6c 0 22px,#8a7f63 22px 24px); }
  .margem.esq { left:0; clip-path: polygon(0 18%, 100% 0, 100% 100%, 0 100%); }
  .margem.dir { right:0; clip-path: polygon(0 0, 100% 18%, 100% 100%, 0 100%); }
  .margem span { position:absolute; top:34px; width:100%; text-align:center;
                 font-size:14px; letter-spacing:.1em; color:#fdf8ec;
                 text-shadow:0 1px 3px rgba(0,0,0,.5); }
  .andaime { position:absolute; bottom:26px; width:120px; height:210px;
             background:
               linear-gradient(63deg, transparent 48%, #6d757c 48% 52%, transparent 52%),
               linear-gradient(-63deg, transparent 48%, #6d757c 48% 52%, transparent 52%),
               repeating-linear-gradient(0deg, transparent 0 66px, #6d757c 66px 72px);
             border-left:7px solid #6d757c; border-right:7px solid #6d757c; }
  .andaime.a1 { left:26%; } .andaime.a2 { left:46%; } .andaime.a3 { left:66%; }
  .pranchas { position:absolute; left:120px; right:120px; bottom:232px;
              display:flex; gap:4px; }
  .prancha { flex:1; height:20px; border:2px solid #5c4a2f; border-radius:2px;
             position:relative; box-shadow:0 3px 5px rgba(30,40,50,.35); }
  .prancha i { position:absolute; top:-24px; left:50%; transform:translateX(-50%);
               font-style:normal; font-family:ui-monospace,monospace; font-size:13px;
               background:#fdf8ec; border:1.5px solid #5c4a2f; border-radius:50%;
               width:20px; height:20px; text-align:center; line-height:18px; }
  .f-expand { background: repeating-linear-gradient(90deg,#4c956c 0 16px,#43855f 16px 18px); }
  .f-backfill { background: repeating-linear-gradient(90deg,#e0a458 0 16px,#cf9247 16px 18px); }
  .f-transicao { background: repeating-linear-gradient(90deg,#5b8e7d 0 16px,#4f7d6d 16px 18px); }
  .f-contract { background: repeating-linear-gradient(90deg,#b3261e 0 16px,#9c1f19 16px 18px); }
  .letreiro { position:absolute; left:50%; top:22px; transform:translateX(-50%) rotate(-.5deg);
              max-width:660px; width:92vw; padding:14px 24px 10px; text-align:center;
              background:#fdf8ec; border:3px solid #5c4a2f; border-radius:6px;
              box-shadow:0 6px 14px rgba(60,50,30,.3); }
  .letreiro h1 { margin:0; font-size:29px; }
  .letreiro h1 small { display:block; font-size:13px; letter-spacing:.24em; color:#b3261e;
                       text-transform:uppercase; }
  .letreiro p { margin:7px 0 2px; font-style:italic; font-size:15.5px; }
  .placa-obra { position:absolute; left:50%; bottom:150px; transform:translateX(-50%) rotate(1deg);
                background:#f2c41c; border:3px solid #22333b; border-radius:4px;
                padding:6px 18px; font-size:16px; box-shadow:0 4px 8px rgba(30,40,50,.35); }
  .placa-obra b { font-size:22px; }
  main { max-width:980px; margin:0 auto; padding:30px 24px 56px; }
  h2 { font-size:23px; margin:30px 0 10px; }
  .passos { display:flex; flex-direction:column; gap:10px; }
  .passo { display:flex; gap:14px; background:#fdf8ec; border:2px solid #8a7f63;
           border-left:10px solid #4c956c; border-radius:6px; padding:10px 16px;
           box-shadow:0 2px 5px rgba(60,50,30,.15); }
  .passo.b-backfill { border-left-color:#e0a458; }
  .passo.b-transicao { border-left-color:#5b8e7d; }
  .passo.b-contract { border-left-color:#b3261e; }
  .passo .num { font-family:ui-monospace,monospace; font-size:20px; font-weight:bold; }
  .passo h3 { margin:1px 0 3px; font-size:16.5px; }
  .passo h3 .fase { text-transform:uppercase; letter-spacing:.1em; font-size:11.5px;
                    background:#22333b; color:#fdf8ec; padding:2px 8px; border-radius:9px;
                    vertical-align:2px; }
  .passo p { margin:0; font-size:15px; line-height:1.45; }
  .passo .meta { font-size:13.5px; color:#5d6a63; font-style:italic; }
  .alertas { background:#fdf3e3; border:2px dashed #cf9247; border-radius:6px;
             padding:12px 20px; }
  .alertas li { margin:5px 0; font-size:15.5px; }
  .prancheta { background:#8a6b45; border-radius:10px; padding:26px 18px 18px; position:relative;
               box-shadow:0 8px 18px rgba(50,38,20,.35); }
  .prancheta::before { content:""; position:absolute; top:-12px; left:50%; transform:translateX(-50%);
                       width:130px; height:30px; background:linear-gradient(#c8ccd0,#8f979e);
                       border-radius:8px; border:2px solid #6d757c; }
  .prancheta textarea { width:100%; height:230px; font-family:ui-monospace,Menlo,monospace;
                        font-size:13px; padding:14px; border:none; border-radius:4px;
                        background:repeating-linear-gradient(#fdf8ec 0 21px,#e7eef4 21px 22px);
                        color:#22333b; }
  .acoes { display:flex; gap:14px; align-items:center; margin-top:14px; flex-wrap:wrap; }
  button { font-family:inherit; font-size:17px; cursor:pointer; border-radius:6px;
           padding:10px 24px; border:2px solid #22333b; background:#b3261e; color:#fdf8ec; }
  button:hover { background:#9c1f19; }
  footer { text-align:center; padding:0 20px 34px; font-style:italic; }
  @media (max-width:760px){ .pranchas{left:60px;right:60px} .margem{width:80px} }
</style>
</head>
<body>
<section class="cena" aria-label="Ponte provisória com andaime sobre um rio, ligando o schema velho ao novo">
  <div class="rio"></div>
  <div class="margem esq"><span>SCHEMA<br>VELHO</span></div>
  <div class="margem dir"><span>SCHEMA<br>NOVO</span></div>
  <div class="andaime a1"></div><div class="andaime a2"></div><div class="andaime a3"></div>
  <div class="pranchas" id="pranchas"></div>
  <div class="letreiro">
    <h1><small>ARA 779 · obra sem interdição</small>Migrações Seguras</h1>
    <p>Schema sem downtime: a ponte provisória (expand–contract) leva o tráfego
       da app antiga e da nova ao mesmo tempo — prancha por prancha.</p>
  </div>
  <p class="placa-obra" id="placa">montando o andaime da demonstração…</p>
</section>
<main>
  <h2>Pranchas do plano (na ordem de travessia)</h2>
  <div class="passos" id="passos"></div>
  <h2>Placas de aviso — o que o plano original tinha de perigoso</h2>
  <div class="alertas"><ul id="alertas"></ul></div>

  <h2>Prancheta do mestre de obras — planeje a sua migração</h2>
  <div class="prancheta">
    <label for="plano" style="position:absolute;left:-9999px">Plano de migração em JSON</label>
    <textarea id="plano" spellcheck="false">__PLANO_DEMO__</textarea>
  </div>
  <div class="acoes">
    <button id="planejar" type="button">Montar o andaime</button>
    <span id="aviso" role="status"></span>
  </div>
</main>
<footer>ARA 779 roda só na sua máquina (127.0.0.1:7790). Locks e tempos são
  estimativas para comparar planos — meça no seu banco antes da obra de verdade.</footer>
<script>
const $ = id => document.getElementById(id);
const esc = s => String(s).replace(/[&<>"]/g, c =>
  ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
function renderizar(r) {
  $('placa').innerHTML = 'nota do plano original <b>' + r.nota + '/100</b> · ' + esc(r.veredito) +
    ' · lock total ~' + r.lock_total_ms + ' ms';
  $('pranchas').innerHTML = r.passos.map(p =>
    '<div class="prancha f-' + p.fase + '" title="' + esc(p.titulo) +
    '"><i>' + p.ordem + '</i></div>').join('');
  $('passos').innerHTML = r.passos.map(p =>
    '<article class="passo b-' + p.fase + '"><span class="num">' + p.ordem +
    '</span><div><h3><span class="fase">' + p.fase + '</span> ' + esc(p.titulo) +
    '</h3><p>' + esc(p.detalhe) + '</p><p class="meta">lock: ' + esc(p.lock) +
    ' (~' + p.lock_ms + ' ms) · risco ' + esc(p.risco) + ' · rollback: ' +
    esc(p.rollback) + '</p></div></article>').join('');
  $('alertas').innerHTML = r.alertas.length
    ? r.alertas.map(a => '<li>' + esc(a) + '</li>').join('')
    : '<li>Nenhum aviso: o plano original já era seguro.</li>';
}
fetch('/api/demo').then(r => r.json()).then(renderizar)
  .catch(() => { $('placa').textContent = 'Não consegui falar com a API local.'; });
$('planejar').addEventListener('click', () => {
  let plano;
  try { plano = JSON.parse($('plano').value); }
  catch (e) { $('aviso').textContent = 'JSON inválido: ' + e.message; return; }
  $('aviso').textContent = 'montando…';
  fetch('/api/planejar', { method:'POST', headers:{'Content-Type':'application/json'},
    body: JSON.stringify({ plano: plano }) })
    .then(r => r.json()).then(r => {
      if (r.erro) { $('aviso').textContent = r.erro; return; }
      $('aviso').textContent = 'andaime montado: ' + r.passos.length +
        ' pranchas, nota do plano original ' + r.nota + '/100.';
      renderizar(r);
      window.scrollTo({ top: 0, behavior: 'smooth' });
    }).catch(() => { $('aviso').textContent = 'Falha ao chamar a API local.'; });
});
</script>
</body>
</html>
"##;
