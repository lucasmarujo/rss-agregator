//! Idade de uma notícia, em texto curto.

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// Recebe a idade em segundos: "há 3 h".
pub fn age(seconds: i64) -> String {
    match seconds {
        ..MINUTE => "agora".into(),
        MINUTE..HOUR => format!("há {} min", seconds / MINUTE),
        HOUR..DAY => format!("há {} h", seconds / HOUR),
        _ => match seconds / DAY {
            1 => "há 1 dia".into(),
            days => format!("há {days} dias"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_the_age_in_a_short_way() {
        let ages = [-5, 59, 60, 3 * MINUTE, HOUR, DAY - 1, DAY, 3 * DAY].map(age);

        assert_eq!(
            ages,
            [
                "agora",
                "agora",
                "há 1 min",
                "há 3 min",
                "há 1 h",
                "há 23 h",
                "há 1 dia",
                "há 3 dias"
            ]
        );
    }
}
