//! ARA 779 · Migrações Seguras — schema sem downtime, 100% local.
//!
//! Recebe um plano de migração em JSON e o transforma num plano
//! expand–contract executável: fases, locks estimados, compatibilidade
//! com a aplicação antiga/nova, alertas e rollback de cada passo.
//! Nenhuma crate externa, nenhuma rede (servidor só em 127.0.0.1:7790).

pub mod exemplo;
pub mod grafico;
pub mod json;
pub mod nucleo;
pub mod web;
