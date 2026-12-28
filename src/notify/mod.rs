//! Regras de aviso por canal de entrega.

/// A partir desta nota, a notícia pode virar cartão na tela.
pub const MIN_CARD_SCORE: i64 = 70;

/// Quantos cartões podem aparecer em uma hora. O resto fica só na lista.
pub const MAX_CARDS_PER_HOUR: i64 = 3;

/// Horário sem cartões, na hora do computador. O que chega nele fica só na lista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuietHours {
    /// Hora em que o silêncio começa, de 0 a 23.
    pub from: i64,
    /// Hora em que os cartões voltam. Igual a `from`, não há silêncio.
    pub to: i64,
}

impl QuietHours {
    /// Das 22h às 8h.
    pub const NIGHT: Self = Self { from: 22, to: 8 };

    /// Quantas horas dura, mesmo passando da meia-noite.
    pub fn length(self) -> i64 {
        (self.to - self.from).rem_euclid(24)
    }
}
