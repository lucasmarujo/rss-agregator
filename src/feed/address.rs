//! Proteção contra endereços da rede interna.
//!
//! Quem adiciona uma fonte escolhe o endereço que o programa vai abrir. Sem esta
//! conferência, uma fonte poderia alcançar o roteador ou outro programa do computador.

use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};

use reqwest::Url;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};

use super::FeedError;

/// Diz se um endereço pode ser acessado.
pub(super) type AddressRule = fn(IpAddr) -> bool;

/// Aceita só `http` e `https`, e barra o endereço escrito direto em números.
///
/// Os nomes são conferidos depois, pelo [`GuardedResolver`].
pub(super) fn check_url(url: &Url, allowed: AddressRule) -> Result<(), FeedError> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err(FeedError::BlockedAddress);
    }

    let host = url.host_str().ok_or(FeedError::BlockedAddress)?;
    let host = host.trim_start_matches('[').trim_end_matches(']');
    match host.parse::<IpAddr>() {
        Ok(address) if !allowed(address) => Err(FeedError::BlockedAddress),
        _ => Ok(()),
    }
}

/// Resolve nomes e entrega à conexão só os endereços permitidos.
///
/// A conexão usa exatamente o que sai daqui. Por isso um nome não consegue passar na
/// conferência com um endereço e conectar em outro.
pub(super) struct GuardedResolver {
    pub(super) allowed: AddressRule,
}

impl Resolve for GuardedResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let allowed = self.allowed;
        Box::pin(async move {
            let found = tokio::task::spawn_blocking(move || {
                (name.as_str(), 0)
                    .to_socket_addrs()
                    .map(Iterator::collect::<Vec<SocketAddr>>)
            })
            .await
            .map_err(io::Error::other)??;

            let public: Vec<_> = found
                .into_iter()
                .filter(|address| allowed(address.ip()))
                .collect();
            if public.is_empty() {
                return Err(FeedError::BlockedAddress.into());
            }
            Ok(Box::new(public.into_iter()) as Addrs)
        })
    }
}

/// Verdadeiro só para endereços da internet pública.
pub(super) fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_public_v4(address),
        IpAddr::V6(address) => is_public_v6(address),
    }
}

fn is_public_v4(address: Ipv4Addr) -> bool {
    let [a, b, c, _] = address.octets();
    let reserved = a == 0
        || a >= 240
        || (a == 100 && (64..128).contains(&b)) // rede do provedor
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (18..20).contains(&b)); // testes de rede

    !(reserved
        || address.is_private()
        || address.is_loopback()
        || address.is_link_local()
        || address.is_multicast()
        || address.is_documentation())
}

fn is_public_v6(address: Ipv6Addr) -> bool {
    if let Some(inner) = address.to_ipv4_mapped() {
        return is_public_v4(inner);
    }

    match address.segments() {
        // Redes só IPv6 colocam o endereço IPv4 no final.
        [0x64, 0xff9b, 0, 0, 0, 0, high, low] => {
            let [a, b] = high.to_be_bytes();
            let [c, d] = low.to_be_bytes();
            is_public_v4(Ipv4Addr::new(a, b, c, d))
        }
        // Túneis e faixas reservadas, que podem esconder um endereço interno.
        [0x2001, second, ..] if second < 0x200 || second == 0xdb8 => false,
        [0x2002, ..] => false,
        // A internet pública fica toda em 2000::/3.
        [first, ..] => first & 0xe000 == 0x2000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_public_addresses() {
        for address in ["1.1.1.1", "172.32.0.1", "100.128.0.1", "2606:4700::1111"] {
            assert!(is_public(address.parse().unwrap()), "{address}");
        }
        for address in [
            "0.0.0.0",
            "10.0.0.1",
            "100.64.0.1",
            "127.0.0.1",
            "169.254.169.254",
            "172.16.0.1",
            "192.0.0.1",
            "192.0.2.1",
            "192.168.0.1",
            "198.18.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "::ffff:127.0.0.1",
            "64:ff9b::10.0.0.1",
            "2001::1",
            "2001:db8::1",
            "2002:7f00:1::",
            "fc00::1",
            "fe80::1",
            "ff02::1",
        ] {
            assert!(!is_public(address.parse().unwrap()), "{address}");
        }
        assert!(is_public("64:ff9b::1.1.1.1".parse().unwrap()));
    }

    #[test]
    fn blocks_internal_addresses_written_in_the_url() {
        // Os três últimos são outras formas de escrever 127.0.0.1.
        for url in [
            "file:///C:/Windows/win.ini",
            "ftp://example.com/feed",
            "http://192.168.0.1/",
            "http://[::1]/",
            "http://2130706433/",
            "http://0x7f.1/",
            "http://127.1/",
        ] {
            let url = Url::parse(url).unwrap();
            assert!(
                matches!(check_url(&url, is_public), Err(FeedError::BlockedAddress)),
                "{url}"
            );
        }
        for url in ["https://example.com/feed", "http://1.1.1.1/"] {
            assert!(check_url(&Url::parse(url).unwrap(), is_public).is_ok());
        }
    }
}
