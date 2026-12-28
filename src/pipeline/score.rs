//! Nota de cada notícia: soma simples, para dar para explicar de onde veio cada ponto.

const HOUR: i64 = 60 * 60;

/// A partir desta nota, a notícia entra no contador da pílula.
pub const MIN_COUNTED_SCORE: i64 = 40;

/// Quanto o tema perde quando as palavras dele só aparecem no resumo.
pub const SUMMARY_PENALTY: i64 = 10;

const MAX_TOPIC: i64 = 40;
const MAX_TRUST: i64 = 20;
const MAX_NOVELTY: i64 = 15;
/// Até esta idade, a notícia vale todos os pontos de novidade.
const FRESH: i64 = 12 * HOUR;
/// A partir desta idade, não vale nenhum.
const STALE: i64 = 48 * HOUR;

/// O que se sabe de uma notícia na hora de dar a nota.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Signals {
    /// Maior peso entre os temas ligados da notícia, já com a [`SUMMARY_PENALTY`].
    /// Zero se ela não tem tema.
    pub topic_weight: i64,
    /// Maior confiança entre as fontes dela.
    pub trust: i64,
    /// Quantas fontes diferentes falam dela.
    pub sources: i64,
    /// Data do artigo mais novo: uma fonte nova renova a notícia.
    pub newest: i64,
}

/// As partes da nota, separadas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Score {
    pub topic: i64,
    pub trust: i64,
    pub sources: i64,
    pub novelty: i64,
}

impl Score {
    /// `now` é a hora atual, em segundos desde 1970.
    pub fn new(signals: Signals, now: i64) -> Self {
        Self {
            topic: signals.topic_weight.clamp(0, MAX_TOPIC),
            trust: signals.trust.clamp(0, MAX_TRUST),
            // A segunda fonte é a que mais conta: ela confirma a notícia.
            sources: match signals.sources {
                ..=1 => 0,
                2 => 15,
                3 => 20,
                _ => 25,
            },
            novelty: novelty(now - signals.newest),
        }
    }

    /// A nota, de 0 a 100.
    pub fn total(self) -> i64 {
        self.topic + self.trust + self.sources + self.novelty
    }
}

/// Fica no máximo no começo e depois cai aos poucos até zero.
fn novelty(age: i64) -> i64 {
    let left = STALE - age.clamp(FRESH, STALE);
    MAX_NOVELTY * left / (STALE - FRESH)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn total(topic_weight: i64, sources: i64, hours: i64) -> i64 {
        let signals = Signals {
            topic_weight,
            trust: 10,
            sources,
            newest: NOW - hours * HOUR,
        };
        Score::new(signals, NOW).total()
    }

    #[test]
    fn adds_the_parts_of_the_plan() {
        let signals = Signals {
            topic_weight: 30,
            trust: 10,
            sources: 2,
            newest: NOW - 30 * HOUR,
        };

        assert_eq!(
            Score::new(signals, NOW),
            Score {
                topic: 30,
                trust: 10,
                sources: 15,
                novelty: 7,
            }
        );
    }

    #[test]
    fn reaches_the_card_only_when_it_matters() {
        // Tema com o peso inicial, notícia nova e duas fontes: o corte do cartão é 70.
        assert_eq!(total(30, 2, 1), 70);
        // Uma fonte só fica na lista, mesmo no tema mais importante.
        assert_eq!(total(40, 1, 1), 65);
        // Sem tema, não passa de 40.
        assert_eq!(total(0, 1, 1), 25);
        assert_eq!(total(0, 2, 1), 40);
    }

    #[test]
    fn novelty_ends_after_two_days() {
        let at = |hours| novelty(hours * HOUR);

        assert_eq!([0, 12, 24, 36, 47, 48].map(at), [15, 15, 10, 5, 0, 0]);
        // Relógio atrasado e notícia muito antiga.
        assert_eq!([-5, 9_999].map(at), [15, 0]);
    }

    #[test]
    fn never_leaves_the_range() {
        for (value, expected) in [(i64::from(i32::MIN), 0), (i64::from(i32::MAX), 100)] {
            let signals = Signals {
                topic_weight: value,
                trust: value,
                sources: value,
                newest: value.signum() * NOW,
            };
            assert_eq!(Score::new(signals, NOW).total(), expected);
        }
    }
}
