//! Limpeza de links, para o mesmo endereço ser sempre igual.

/// Parâmetros que só servem para contar de onde veio o clique.
const TRACKING: &[&str] = &[
    "dclid", "fbclid", "gclid", "igshid", "mc_cid", "mc_eid", "msclkid", "yclid",
];

/// Tira do link as partes de rastreamento. O resto fica exatamente como veio.
///
/// O trecho depois de `#` continua, porque páginas de novidades costumam usar o mesmo
/// endereço para várias publicações e mudar só essa parte.
pub(super) fn canonical(url: &str) -> String {
    let (address, fragment) = match url.split_once('#') {
        Some((address, fragment)) => (address, Some(fragment)),
        None => (url, None),
    };
    let (page, query) = address.split_once('?').unwrap_or((address, ""));

    let mut clean = page.to_owned();
    let kept = query
        .split('&')
        .filter(|pair| !pair.is_empty() && !is_tracking(pair));
    for (index, pair) in kept.enumerate() {
        clean.push(if index == 0 { '?' } else { '&' });
        clean.push_str(pair);
    }
    if let Some(fragment) = fragment.filter(|text| !text.is_empty() && !is_tracking(text)) {
        clean.push('#');
        clean.push_str(fragment);
    }
    clean
}

fn is_tracking(pair: &str) -> bool {
    let name = pair.split('=').next().unwrap_or(pair).to_ascii_lowercase();
    name.starts_with("utm_") || TRACKING.contains(&name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_only_the_tracking_parts() {
        for (url, expected) in [
            ("https://a.com/x", "https://a.com/x"),
            (
                "https://a.com/x?utm_source=rss&UTM_Medium=b",
                "https://a.com/x",
            ),
            ("https://a.com/?p=12&utm_source=rss", "https://a.com/?p=12"),
            (
                "https://a.com/x?fbclid=1&v=a%20b&&t=2",
                "https://a.com/x?v=a%20b&t=2",
            ),
            ("https://a.com/x?#", "https://a.com/x"),
            ("https://a.com/x?gclid=1#v2", "https://a.com/x#v2"),
            ("https://a.com/x#utm_source=rss", "https://a.com/x"),
        ] {
            assert_eq!(canonical(url), expected, "{url}");
        }
    }
}
