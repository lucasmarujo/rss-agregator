//! Regras dos nomes que a pessoa escreve, iguais no site e no programa do computador.

/// Quantas letras um nome pode ter.
pub const MAX_NAME: usize = 80;

/// Confere o nome de uma fonte ou de um tema. O erro é o texto que a pessoa lê.
pub fn check_name(name: &str) -> Result<String, &'static str> {
    let name = one_line(name);
    if !has_letters(&name) {
        return Err("Escreva um nome, com letras ou números.");
    }
    if name.chars().count() > MAX_NAME {
        return Err("O nome é comprido demais. O máximo é 80 letras.");
    }
    Ok(name)
}

/// Tira as quebras de linha e os espaços que sobram.
pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn has_letters(text: &str) -> bool {
    text.chars().any(char::is_alphanumeric)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_a_name() {
        assert_eq!(check_name("  My \n blog "), Ok("My blog".into()));
        assert_eq!(check_name(&"é".repeat(MAX_NAME)), Ok("é".repeat(MAX_NAME)));
        for name in ["", "  ", "?!", &"a".repeat(MAX_NAME + 1)] {
            assert!(check_name(name).is_err(), "{name}");
        }
    }
}
