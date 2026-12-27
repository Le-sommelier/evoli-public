//! Domaine d'Evoli : comptes, relevés, valorisation et agrégats.
//!
//! Aucune dépendance à l'interface ni au stockage. Les montants sont en centimes (`i64`),
//! jamais en flottants.

pub mod bareme;
pub mod date;
pub mod money;
pub mod portefeuille;

pub use date::Date;
pub use money::Cents;
pub use portefeuille::*;
