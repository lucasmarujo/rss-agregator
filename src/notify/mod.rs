//! Regras de aviso por canal de entrega.

/// A partir desta nota, a notícia pode virar cartão na tela.
pub const MIN_CARD_SCORE: i64 = 70;

/// Quantos cartões podem aparecer em uma hora. O resto fica só na lista.
pub const MAX_CARDS_PER_HOUR: i64 = 3;
