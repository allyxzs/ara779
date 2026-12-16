//! Parser JSON mínimo (só stdlib) + serialização do relatório.
//! Suficiente para planos de migração: objetos, listas, textos, números,
//! booleanos e null, com erros em português e posição aproximada.

use crate::nucleo::Relatorio;

#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    Nulo,
    Bool(bool),
    Numero(f64),
    Texto(String),
    Lista(Vec<Valor>),
    Objeto(Vec<(String, Valor)>),
}

impl Valor {
    pub fn campo(&self, nome: &str) -> Option<&Valor> {
        match self {
            Valor::Objeto(pares) => pares.iter().find(|(k, _)| k == nome).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn texto(&self) -> Option<&str> {
        match self {
            Valor::Texto(s) => Some(s),
            _ => None,
        }
    }
    pub fn numero(&self) -> Option<f64> {
        match self {
            Valor::Numero(n) => Some(*n),
            _ => None,
        }
    }
    pub fn bool(&self) -> Option<bool> {
        match self {
            Valor::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub fn lista(&self) -> Option<&[Valor]> {
        match self {
            Valor::Lista(l) => Some(l),
            _ => None,
        }
    }
}

pub fn analisar(texto: &str) -> Result<Valor, String> {
    let bytes: Vec<char> = texto.chars().collect();
    let mut p = Parser { chars: &bytes, pos: 0 };
    p.espacos();
    let v = p.valor()?;
    p.espacos();
    if p.pos != bytes.len() {
        return Err(format!("JSON: conteúdo extra na posição {}", p.pos));
    }
    Ok(v)
}

struct Parser<'a> {
    chars: &'a [char],
    pos: usize,
}

impl Parser<'_> {
    fn espiar(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }
    fn espacos(&mut self) {
        while matches!(self.espiar(), Some(c) if c.is_whitespace()) {
            self.pos += 1;
        }
    }
    fn esperar(&mut self, c: char) -> Result<(), String> {
        self.espacos();
        if self.espiar() == Some(c) {
            self.pos += 1;
            Ok(())
        } else {
            Err(format!("JSON: esperava '{c}' na posição {}", self.pos))
        }
    }
    fn valor(&mut self) -> Result<Valor, String> {
        self.espacos();
        match self.espiar() {
            Some('{') => {
                self.pos += 1;
                let mut pares = Vec::new();
                self.espacos();
                if self.espiar() == Some('}') {
                    self.pos += 1;
                    return Ok(Valor::Objeto(pares));
                }
                loop {
                    self.espacos();
                    let chave = match self.valor()? {
                        Valor::Texto(s) => s,
                        _ => return Err(format!("JSON: chave precisa ser texto (posição {})", self.pos)),
                    };
                    self.esperar(':')?;
                    let v = self.valor()?;
                    pares.push((chave, v));
                    self.espacos();
                    match self.espiar() {
                        Some(',') => self.pos += 1,
                        Some('}') => {
                            self.pos += 1;
                            return Ok(Valor::Objeto(pares));
                        }
                        _ => return Err(format!("JSON: esperava ',' ou '}}' na posição {}", self.pos)),
                    }
                }
            }
            Some('[') => {
                self.pos += 1;
                let mut itens = Vec::new();
                self.espacos();
                if self.espiar() == Some(']') {
                    self.pos += 1;
                    return Ok(Valor::Lista(itens));
                }
                loop {
                    itens.push(self.valor()?);
                    self.espacos();
                    match self.espiar() {
                        Some(',') => self.pos += 1,
                        Some(']') => {
                            self.pos += 1;
                            return Ok(Valor::Lista(itens));
                        }
                        _ => return Err(format!("JSON: esperava ',' ou ']' na posição {}", self.pos)),
                    }
                }
            }
            Some('"') => Ok(Valor::Texto(self.texto()?)),
            Some('t') => self.literal("true", Valor::Bool(true)),
            Some('f') => self.literal("false", Valor::Bool(false)),
            Some('n') => self.literal("null", Valor::Nulo),
            Some(c) if c == '-' || c.is_ascii_digit() => self.numero(),
            _ => Err(format!("JSON: valor inesperado na posição {}", self.pos)),
        }
    }
    fn literal(&mut self, palavra: &str, v: Valor) -> Result<Valor, String> {
        for c in palavra.chars() {
            if self.espiar() != Some(c) {
                return Err(format!("JSON: literal inválido na posição {}", self.pos));
            }
            self.pos += 1;
        }
        Ok(v)
    }
    fn numero(&mut self) -> Result<Valor, String> {
        let inicio = self.pos;
        while matches!(self.espiar(), Some(c) if c.is_ascii_digit() || "-+.eE".contains(c)) {
            self.pos += 1;
        }
        let trecho: String = self.chars[inicio..self.pos].iter().collect();
        trecho
            .parse::<f64>()
            .map(Valor::Numero)
            .map_err(|_| format!("JSON: número inválido '{trecho}'"))
    }
    fn texto(&mut self) -> Result<String, String> {
        self.esperar('"')?;
        let mut s = String::new();
        loop {
            match self.espiar() {
                None => return Err("JSON: texto sem fechar".to_string()),
                Some('"') => {
                    self.pos += 1;
                    return Ok(s);
                }
                Some('\\') => {
                    self.pos += 1;
                    match self.espiar() {
                        Some('n') => s.push('\n'),
                        Some('t') => s.push('\t'),
                        Some('r') => s.push('\r'),
                        Some('"') => s.push('"'),
                        Some('\\') => s.push('\\'),
                        Some('/') => s.push('/'),
                        Some('u') => {
                            let hex: String = self.chars[self.pos + 1..]
                                .iter()
                                .take(4)
                                .collect();
                            let codigo = u32::from_str_radix(&hex, 16)
                                .map_err(|_| "JSON: \\u inválido".to_string())?;
                            s.push(char::from_u32(codigo).unwrap_or('\u{fffd}'));
                            self.pos += 4;
                        }
                        _ => return Err(format!("JSON: escape inválido na posição {}", self.pos)),
                    }
                    self.pos += 1;
                }
                Some(c) => {
                    s.push(c);
                    self.pos += 1;
                }
            }
        }
    }
}

pub fn escapar(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn lista_textos(itens: &[String]) -> String {
    let partes: Vec<String> = itens.iter().map(|s| format!("\"{}\"", escapar(s))).collect();
    format!("[{}]", partes.join(","))
}

pub fn relatorio_json(r: &Relatorio) -> String {
    let passos: Vec<String> = r
        .passos
        .iter()
        .enumerate()
        .map(|(i, p)| {
            format!(
                "{{\"ordem\":{},\"fase\":\"{}\",\"titulo\":\"{}\",\"detalhe\":\"{}\",\"lock\":\"{}\",\"lock_ms\":{},\"risco\":\"{}\",\"rollback\":\"{}\"}}",
                i + 1,
                escapar(&p.fase),
                escapar(&p.titulo),
                escapar(&p.detalhe),
                escapar(&p.lock),
                p.lock_ms,
                escapar(&p.risco),
                escapar(&p.rollback)
            )
        })
        .collect();
    format!(
        "{{\"agente\":\"ara779\",\"tabela\":\"{}\",\"linhas\":{},\"operacoes\":{},\"passos\":[{}],\"alertas\":{},\"nota\":{},\"veredito\":\"{}\",\"lock_total_ms\":{},\"app_antiga_compativel\":{},\"app_nova_compativel\":{},\"backfill_lotes\":{}}}",
        escapar(&r.tabela),
        r.linhas,
        r.operacoes,
        passos.join(","),
        lista_textos(&r.alertas),
        r.nota,
        escapar(&r.veredito),
        r.lock_total_ms,
        r.app_antiga_compativel,
        r.app_nova_compativel,
        r.backfill_lotes
    )
}
