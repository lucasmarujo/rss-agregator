<div align="center">

<img src="web/static/img/icon-192.png" width="112" alt="Um chapéu de marinheiro sobre uma onda, em pixel art">

# RSS Agregator

**As notícias de IA que importam, numa onda só.**

Um agregador feito em Rust: busca as suas fontes, junta as repetidas,<br>
dá uma nota para cada notícia e deixa o mais importante no topo.

[![CI](https://github.com/lucasmarujo/rss-agregator/actions/workflows/ci.yml/badge.svg)](https://github.com/lucasmarujo/rss-agregator/actions/workflows/ci.yml)
![Rust](https://img.shields.io/badge/Rust-2024-0A7F98?logo=rust&logoColor=white)
![TypeScript](https://img.shields.io/badge/TypeScript-7-0F2A66?logo=typescript&logoColor=white)
![SQLite](https://img.shields.io/badge/SQLite-WAL-19D3D8?logo=sqlite&logoColor=white)
![Feito no Brasil](https://img.shields.io/badge/feito_no-Brasil-FF7DB4)

[Como funciona](#como-funciona) · [Rodar](#rodar-no-seu-computador) · [Publicar](#publicar-no-railway) · [Próximos passos](#próximos-passos)

<img src="docs/img/hoje.png" alt="Página Hoje: a manchete ao lado de uma praia em pixel art, com um polvo lendo jornal">

</div>

## Por que existe

Acompanhar IA virou um segundo emprego. São blogs, canais e fóruns repetindo a mesma notícia. Este projeto lê tudo e mostra uma lista curta, com regras simples que dá para explicar. Nenhum modelo de IA decide o que você vê.

## O que já faz

| | |
|---|---|
| **Coleta sozinho** | Procura novidades a cada 15 minutos, com cache, limite de tamanho e espera maior quando um site falha |
| **Junta repetidas** | A mesma notícia em quatro sites vira uma só |
| **Dá nota** | De 0 a 100: tema, confiança na fonte, quantas fontes falam disso e novidade |
| **Filtra o assunto** | Fontes que falam de tudo só entram quando o assunto é IA |
| **Site** | Dois estilos, Orla e Jornal, com modo claro e escuro. Dá para instalar como aplicativo |
| **Login com o Google** | O único jeito de entrar. Guarda só nome, e-mail e o número da conta |
| **Desktop** | Uma pílula flutuante no Windows 11, com um cartão para o que é importante |

<table>
<tr>
<td width="50%"><img src="docs/img/temas.png" alt="Página Temas, com o peso de cada tema mostrado como uma onda"></td>
<td width="50%"><img src="docs/img/fontes.png" alt="Página Suas fontes, com a lista de fontes seguidas"></td>
</tr>
<tr>
<td align="center"><b>Temas</b>: a onda que chega mais longe pesa mais</td>
<td align="center"><b>Fontes</b>: de onde as notícias chegam</td>
</tr>
</table>

## Como funciona

```mermaid
flowchart LR
    F["Fontes<br/>RSS, YouTube<br/>e Hacker News"] --> C["Coleta"]
    C --> L["Limpeza e<br/>filtro de assunto"]
    L --> R["Junta<br/>repetidas"]
    R --> N["Temas<br/>e nota"]
    N --> B[("SQLite")]
    B --> S["Site<br/>com login"]
    B --> D["Desktop<br/>Windows 11"]
```

O núcleo é um só. O site e o desktop são duas janelas para o mesmo resultado.

| Pasta | O que tem |
|---|---|
| `src/` | O núcleo (coleta, notas e banco) e o programa de desktop |
| `ui/` | Telas do desktop, em Slint |
| `web/src/` | Site, em Axum e Askama |
| `web/ts/` | Interações e a praia animada, em TypeScript sem framework |
| `tests/`, `web/tests/` | Testes com banco de verdade e servidores falsos |

## Rodar no seu computador

### Site

Precisa de [Rust](https://rustup.rs) e [Node 24](https://nodejs.org).

```sh
cd web
npm ci && npm run build
cargo run
```

Abra <http://127.0.0.1:3000>. Neste endereço o site abre sem login.

### Site com Docker

```sh
cp .env.example .env
docker compose up --build
```

Preencha o `.env` com os dados do Google. Sem eles, o site fica fechado.

### Desktop

```sh
cargo run --release
cargo run --release -- adicionar https://exemplo.com/blog
```

O segundo comando adiciona um feed, um site ou um canal do YouTube.

## Configuração

| Variável | Para quê | Padrão |
|---|---|---|
| `GOOGLE_CLIENT_ID` | Login com o Google | sem login |
| `GOOGLE_CLIENT_SECRET` | Login com o Google | sem login |
| `WEB_PUBLIC_URL` | Endereço do site, como `https://site.com` | obrigatória com o login |
| `WEB_HOST` | Endereço de rede | `127.0.0.1` |
| `WEB_PORT` | Porta | `3000` |
| `WEB_STATIC_DIR` | Pasta de CSS, imagens e scripts | `web/static` |
| `RSS_DATA_DIR` | Pasta do banco | a pasta de dados do usuário |

> [!IMPORTANT]
> Fora do endereço local, o site nunca abre sem login. Se faltarem os dados do Google, ninguém entra.

## Publicar no Railway

1. Crie um serviço a partir deste repositório. O Railway usa o `Dockerfile` da raiz.
2. Adicione um volume em `/data`. É nele que o banco fica.
3. Crie um domínio na porta `8080` e defina `PORT=8080` e `WEB_PUBLIC_URL=https://${{RAILWAY_PUBLIC_DOMAIN}}`.
4. No [Google Cloud](https://console.cloud.google.com/auth/clients), crie um cliente OAuth do tipo **Aplicativo da Web** com o endereço de retorno `https://SEU-DOMINIO/auth/google/callback`.
5. Defina `GOOGLE_CLIENT_ID` e `GOOGLE_CLIENT_SECRET` no Railway.

Use uma réplica só: o banco é um arquivo no volume.

## Testes

```sh
cargo test                         # núcleo e desktop
cd web && cargo test && npm test   # site
```

## Segurança

- O código da sessão fica num cookie fechado para scripts. No banco vai só o resumo dele.
- O HTML das fontes é removido: o site mostra só texto e fotos. As fotos vêm direto do site da fonte.
- Cada conta só vê e muda as próprias fontes e temas.
- A coleta recusa endereços da rede interna, inclusive depois de redirecionamentos.
- Sem telemetria, e os logs não guardam o que você lê.

## Próximos passos

- [ ] Salvar notícia e "menos disso" no site
- [ ] Instalador do desktop
- [ ] Servidor MCP, para o seu assistente de IA ler o feed
- [ ] Bot de Telegram

As decisões e os motivos estão no [planejamento](PLANEJAMENTO.md).

---

<div align="center">

Feito por [Lucas Marujo](https://github.com/lucasmarujo) e [Kauã Marinho](https://github.com/kauamarinho)

</div>
