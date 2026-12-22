# RSS Agregator: planejamento

Status: proposta para avaliação. Ainda não existe código.
Pesquisa feita em 22/12/2026.

## 1. Resumo

Um programa leve que mora no computador e avisa quando sai notícia importante de inteligência artificial. O usuário escolhe os temas e não precisa abrir nenhum site.

| Decisão | Proposta |
|---|---|
| Linguagem | Rust |
| Interface | Slint (nativa, sem navegador embutido) |
| Banco | SQLite, em um arquivo local |
| Servidor | Nenhum na primeira versão |
| Sistema | Windows 11 primeiro |
| Rattle | Não usar agora, reavaliar depois (seção 4) |

## 2. O que o produto faz

### Precisa ter (MVP)

- Buscar notícias sozinho, em segundo plano.
- Deixar o usuário escolher temas, como modelos, agentes, pesquisa e ferramentas.
- Juntar notícias repetidas de fontes diferentes.
- Dar uma nota de importância para cada notícia.
- Mostrar um cartão na tela quando a nota for alta.
- Ficar na bandeja, perto do relógio.
- Abrir a notícia original no navegador com um clique.

### Fica fora do MVP

- Conta, login e sincronização entre computadores.
- Aplicativo de celular.
- Leitor de artigo completo dentro do programa.
- Resumo feito por IA.

### Metas de leveza

São metas para medir no protótipo, não resultados já obtidos.

| Medida | Meta |
|---|---|
| Memória parado, com a barra visível | até 60 MB |
| CPU parado | perto de 0% |
| Abrir o programa | menos de 1 segundo |
| Tamanho do instalador | até 20 MB |
| Quadros por segundo com nada mudando | 0 (só redesenha quando algo muda) |

## 3. Brainstorm da interface

### Ideia A: barra fina sempre visível

Uma faixa no topo ou no rodapé, com uma notícia por vez.

```text
┌──────────────────────────────────────────────────────────────────────┐
│ ● IA │ OpenAI lança novo modelo  · há 3 min         ‹  2/8  ›   ⚙  × │
└──────────────────────────────────────────────────────────────────────┘
```

- Bom: está sempre lá, basta bater o olho.
- Ruim: ocupa espaço e pode distrair.

### Ideia B: cartão que aparece sozinho

Nada na tela até chegar algo importante. O cartão surge no canto e some depois.

```text
                                   ┌─────────────────────────────────┐
                                   │ IMPORTANTE · Modelos          × │
                                   │                                 │
                                   │ OpenAI lança novo modelo        │
                                   │ 4 fontes · há 1 min             │
                                   │                                 │
                                   │ [ Abrir ]  [ Salvar ]  [ Menos ]│
                                   └─────────────────────────────────┘
```

- Bom: não atrapalha.
- Ruim: se a nota de importância errar, o usuário perde a notícia ou se irrita.

### Ideia C: pílula flutuante que cresce

Uma bolinha pequena que o usuário arrasta. Ao clicar, vira uma lista.

```text
 Fechada          Aberta
 ┌───────┐        ┌───────────────────────────────┐
 │ IA  3 │  ───►  │ Hoje         [Todos os temas] │
 └───────┘        ├───────────────────────────────┤
                  │ ● Novo modelo da OpenAI  3min │
                  │ ● Artigo sobre agentes  20min │
                  │ ○ Hugging Face: guia       1h │
                  ├───────────────────────────────┤
                  │ Temas   Fontes   Configurações│
                  └───────────────────────────────┘
```

- Bom: visível, pequena e com histórico.
- Ruim: tem mais estados para desenhar e testar.

### Recomendação: B + C

A pílula fica sempre visível. O cartão aparece só para o que é importante. A barra da ideia A pode virar uma opção no futuro.

### Regras para não irritar

- O cartão nunca rouba o foco do teclado.
- No máximo 3 cartões por hora. O resto vai para a lista.
- Silêncio em tela cheia (jogo, vídeo, apresentação).
- Horário de silêncio configurável.
- O botão "Menos" reduz o peso daquele tema.
- Na primeira execução, as notícias antigas entram na lista sem gerar avisos.

## 4. Qual linguagem usar

### Rust

- Não tem coletor de lixo e gera um executável nativo.
- Tem bibliotecas prontas para feed, rede, banco e interface.
- Já está instalado nesta máquina (versão 1.97.1).
- Ponto fraco: compilar demora mais e a curva de aprendizado é maior.

### Rattle, a linguagem da Anthropic

[Rattle](https://github.com/anthropics/rattle) saiu em dezembro de 2026. É parecida com Rust e permite provar matematicamente que o programa está certo, até os bytes do executável.

Problemas para este projeto, segundo o README oficial:

| O que precisamos | Situação do Rattle |
|---|---|
| Rodar no Windows | Só suporta Linux x86-64, sem glibc |
| Bibliotecas prontas | Não tem registro de pacotes |
| Projeto com manutenção | "Not maintained and not accepting contributions" |
| Uso em produção | "Please do not use either for production use cases" |
| Ler dados da internet com segurança | Não passou por auditoria de segurança |

Além disso, o README não apresenta nenhuma biblioteca de interface gráfica. Teríamos que construir ou conectar tudo na mão.

**Conclusão:** não serve para este aplicativo hoje. A vantagem dele é provar que o código está certo, e a nossa dificuldade maior é janela, rede e integração com o Windows.

**Onde poderia entrar:** um experimento separado, em WSL, provando a função que calcula a nota. Ela é pequena e não acessa rede nem tela. Esse experimento não entraria no aplicativo.

**Quando reavaliar:** se surgir suporte a Windows, pacotes e manutenção ativa.

### Comparação geral

| Opção | Leveza esperada | Facilidade de fazer a interface | Veredito |
|---|---|---|---|
| **Rust + Slint** | Alta | Média | **Recomendada** |
| Rust + Tauri | Média, usa o WebView2 no Windows | Alta, usa HTML e CSS | Plano B |
| Rust + egui | Alta | Média, visual mais técnico | Boa para protótipo |
| C# + WPF | Média | Alta | Válida se for só Windows |
| Electron | Baixa, leva um Chromium junto | Alta | Descartada pelo peso |
| Rattle | Não se aplica | Sem suporte | Descartada por enquanto |

A coluna de leveza é uma expectativa baseada em como cada opção funciona. Não achamos um teste confiável comparando todas no Windows. Por isso a fase 0 mede Slint e Tauri lado a lado.

**Licença do Slint:** existe uma opção gratuita para aplicativos de desktop, inclusive fechados. Ela exige mostrar que o programa usa Slint. Conferir os termos antes de distribuir.

## 5. System design

### Visão geral

```mermaid
flowchart LR
    subgraph NET["Internet"]
        F1["Feeds RSS e Atom"]
        F2["API do Hacker News"]
    end

    subgraph APP["Aplicativo no computador (um processo)"]
        SCH["Agendador"]
        COL["Coletor"]
        NOR["Normalizador"]
        DED["Deduplicador"]
        CLA["Classificador de temas"]
        SCO["Calculador de nota"]
        DB[("SQLite")]
        NOT["Decisor de avisos"]
        UI["Interface: pílula, cartão e bandeja"]
    end

    WEB["Navegador do usuário"]

    SCH --> COL
    F1 --> COL
    F2 --> COL
    COL --> NOR --> DED --> CLA --> SCO --> DB
    DB --> NOT --> UI
    DB --> UI
    UI -->|"temas e preferências"| DB
    UI -->|"abrir notícia"| WEB
```

### Por que não ter servidor

- Não tem custo mensal.
- As preferências do usuário não saem do computador.
- O programa continua mostrando o histórico sem internet.

A desvantagem é que cada computador busca os feeds por conta própria. Para uso pessoal, tudo bem. Com muitos usuários, um servidor central que busca uma vez e distribui para todos passa a fazer sentido.

### Caminho de uma notícia

```mermaid
sequenceDiagram
    participant A as Agendador
    participant C as Coletor
    participant S as Site da fonte
    participant P as Processamento
    participant D as SQLite
    participant U as Interface

    A->>C: Fontes vencidas
    C->>S: GET com ETag ou Last-Modified
    alt Nada mudou
        S-->>C: 304
        C->>D: Marca próxima busca
    else Tem conteúdo
        S-->>C: 200 com o feed
        C->>P: Itens lidos
        P->>P: Limpa, junta repetidas, classifica e dá nota
        P->>D: Grava tudo em uma transação
        D-->>U: Avisa que há novidades
        alt Nota alta e aviso permitido
            U->>U: Mostra o cartão
        else Nota baixa ou silêncio
            U->>U: Atualiza só o contador
        end
    else Erro ou demora
        S-->>C: Falha
        C->>D: Adia a próxima tentativa
    end
```

### Processos e threads

```mermaid
flowchart TB
    subgraph T1["Thread da interface"]
        E["Loop de eventos do Slint"]
    end
    subgraph T2["Thread de trabalho"]
        R["Tokio com uma thread"]
        W["Única conexão que escreve no banco"]
    end
    E -->|"comandos por canal com limite"| R
    R --> W
    R -->|"invoke_from_event_loop"| E
```

A interface nunca espera pela rede nem pelo banco. Assim ela não trava.

### Estados do cartão

```mermaid
stateDiagram-v2
    [*] --> Avaliando
    Avaliando --> SoLista: nota baixa
    Avaliando --> NaFila: nota alta, mas em silêncio
    Avaliando --> Visivel: nota alta
    NaFila --> Visivel: silêncio acabou
    NaFila --> SoLista: notícia ficou velha
    Visivel --> Aberta: clique em Abrir
    Visivel --> Salva: clique em Salvar
    Visivel --> SoLista: tempo acabou
    SoLista --> Aberta: clique na lista
    Aberta --> [*]
    Salva --> [*]
```

## 6. Fontes de notícias

Testadas em 22/12/2026 com uma requisição simples.

| Fonte | Endereço | Resultado |
|---|---|---|
| OpenAI | `https://openai.com/news/rss.xml` | Funciona. Cerca de 900 KB por busca e sem cabeçalho de cache |
| Google DeepMind | `https://deepmind.google/blog/rss.xml` | Funciona |
| Google AI | `https://blog.google/technology/ai/rss/` | Funciona, sem cabeçalho de cache |
| Hugging Face | `https://huggingface.co/blog/feed.xml` | Funciona |
| arXiv cs.AI | `https://rss.arxiv.org/rss/cs.AI` | Funciona. Cerca de 2 MB e 900 itens |
| TechCrunch AI | `https://techcrunch.com/category/artificial-intelligence/feed/` | Funciona |
| The Verge AI | `https://www.theverge.com/rss/ai-artificial-intelligence/index.xml` | Funciona |
| Simon Willison | `https://simonwillison.net/atom/everything/` | Funciona |
| Versões do Claude Code | `https://github.com/anthropics/claude-code/releases.atom` | Funciona |
| Hacker News | `https://hn.algolia.com/api/v1/search_by_date` | Funciona, é JSON |
| Hacker News via hnrss | `https://hnrss.org/newest` | Não respondeu em 20 segundos, duas vezes |
| Anthropic | `https://www.anthropic.com/rss.xml` | Não existe (404) |

O que isso ensina:

- **Anthropic não tem feed no endereço testado.** Opções: ler a página de notícias ou usar um feed feito pela comunidade. As duas podem quebrar, então ficam para depois do MVP.
- **arXiv é enorme.** Vem desligado por padrão, com busca uma vez por dia e avisos desativados.
- **OpenAI não oferece cache.** O programa compara um hash do conteúdo e para cedo se nada mudou.

### Regras de busca

- Intervalo padrão de 15 minutos, com variação aleatória para não buscar tudo junto.
- No máximo 4 buscas ao mesmo tempo.
- Limite de 15 segundos e 5 MB por fonte.
- Em caso de erro, esperar cada vez mais, até 6 horas.
- Respeitar `Retry-After` quando o site pedir para esperar.

## 7. Como decidir o que é importante

Começar com regras simples, sem IA. É rápido, grátis e dá para explicar cada nota.

```text
nota = tema (0 a 40)
     + confiança na fonte (0 a 20)
     + número de fontes falando disso (0 a 25)
     + novidade (0 a 15)
     - penalidade por "Menos" (0 a 30)

nota >= 70  → cartão na tela
nota 40-69  → lista, com contador na pílula
nota < 40   → só lista
```

Os números são um chute inicial. Precisam ser ajustados com notícias reais.

### Temas iniciais

| Tema | Exemplos de palavras |
|---|---|
| Modelos | model, GPT, Claude, Gemini, Llama, release |
| Agentes | agent, MCP, tool use |
| Ferramentas de código | Claude Code, Copilot, Cursor, IDE |
| Pesquisa | paper, benchmark, arXiv |
| Negócios | funding, acquisition, partnership |
| Segurança e leis | safety, regulation, AI Act |

O usuário pode criar temas com as próprias palavras.

### Como juntar repetidas

1. Limpar o link, tirando partes de rastreamento como `utm_source`.
2. Link igual: é a mesma notícia.
3. Título muito parecido nas últimas 48 horas: vai para o mesmo grupo.

A comparação de títulos usa um índice de palavras para achar poucos candidatos. Não compara cada notícia com todas as outras.

### IA como opção no futuro

Um modelo poderia resumir e classificar melhor. Só entra se o usuário ligar, porque custa dinheiro ou memória e pode enviar dados para fora.

## 8. Banco de dados

```mermaid
erDiagram
    SOURCE ||--o{ ARTICLE : publica
    STORY ||--|{ ARTICLE : agrupa
    STORY ||--o{ STORY_TOPIC : tem
    TOPIC ||--o{ STORY_TOPIC : marca
    TOPIC ||--o{ TOPIC_KEYWORD : usa
    STORY ||--o{ NOTIFICATION : gera

    SOURCE {
        int id PK
        string name
        string url UK
        int trust
        bool enabled
        string etag
        string last_modified
        string content_hash
        int next_fetch_at
        int failure_count
    }
    ARTICLE {
        int id PK
        int source_id FK
        int story_id FK
        string external_id
        string canonical_url UK
        string title
        string summary
        int published_at
    }
    STORY {
        int id PK
        string title
        int score
        string state
        int first_seen_at
    }
    TOPIC {
        int id PK
        string name UK
        int weight
        bool enabled
    }
    TOPIC_KEYWORD {
        int topic_id FK
        string keyword
    }
    STORY_TOPIC {
        int story_id FK
        int topic_id FK
    }
    NOTIFICATION {
        int id PK
        int story_id FK
        int shown_at
        string action
    }
```

### Índices

| Índice | Para quê |
|---|---|
| `source(enabled, next_fetch_at)` | Achar fontes vencidas |
| `article(canonical_url)` único | Barrar repetidas |
| `article(source_id, external_id)` único | Barrar o mesmo item da mesma fonte |
| `article(story_id)` | Listar as fontes de uma notícia |
| `story(first_seen_at, id)` | Paginar a lista por data |
| `story_topic(topic_id, story_id)` | Filtrar por tema |
| `notification(shown_at)` | Contar avisos da última hora |

### Regras do banco

- Modo WAL, para ler enquanto grava.
- Gravação em lote, uma transação por fonte.
- Lista com 50 itens por página, continuando a partir do último item visto.
- Apagar notícias com mais de 30 dias, menos as salvas.

## 9. Segurança e privacidade

- Todo feed é tratado como conteúdo não confiável.
- O HTML é removido. O programa mostra só texto.
- Links só abrem se forem `http` ou `https`.
- Certificado HTTPS sempre conferido.
- Fontes adicionadas pelo usuário não podem apontar para a rede interna, nem por redirecionamento.
- Consultas ao banco sempre com parâmetros.
- Sem telemetria. Os logs ficam no computador e não guardam a lista de leitura.

## 10. Organização do código

Um único projeto Rust, dividido em módulos. Não precisa de vários pacotes agora.

```text
rss-agregator/
├── Cargo.toml
├── build.rs
├── src/
│   ├── main.rs
│   ├── config.rs
│   ├── scheduler.rs
│   ├── feed/          coleta e leitura
│   ├── pipeline/      limpeza, repetidas, temas e nota
│   ├── storage/       SQLite e migrações
│   ├── notify/        regras de aviso
│   └── platform/      partes específicas do Windows
├── ui/                telas do Slint
└── tests/
    └── fixtures/      feeds de exemplo salvos
```

### Bibliotecas candidatas

| Necessidade | Biblioteca | Versão vista |
|---|---|---|
| Interface e bandeja | `slint` | 1.19.1 |
| Buscar na internet | `reqwest` | 0.13.5 |
| Ler RSS e Atom | `feed-rs` | 3.1.0 |
| Banco | `rusqlite` | 0.44.0 |
| Tarefas em segundo plano | `tokio` | definir na fase 0 |
| Logs | `tracing` | definir na fase 0 |

O Slint já traz ícone de bandeja (`SystemTrayIcon`) desde a versão 1.17. Mostrar o cartão sem roubar o foco e detectar tela cheia devem exigir chamadas diretas ao Windows. A fase 0 confirma isso.

## 11. Testes

| Tipo | O que cobre |
|---|---|
| Unitário | Limpeza de link, nota, temas e regras de aviso |
| Integração | Servidor HTTP falso com 200, 304, 429, erro, demora e arquivo gigante |
| Integração | SQLite real em arquivo temporário, com migrações |
| Regressão | Feeds reais salvos, incluindo feeds quebrados |
| Desempenho | 100 mil notícias no banco: lista paginada e uso dos índices |
| Desempenho | Memória e CPU parado durante 1 hora |
| Manual | Foco, tela cheia, dois monitores e escala de 150% |

## 12. Etapas

```mermaid
flowchart LR
    F0["Fase 0<br/>Protótipo e medição"] --> G{"Slint bate<br/>as metas?"}
    G -->|"sim"| F1["Fase 1<br/>Coleta e banco"]
    G -->|"não"| TA["Trocar interface<br/>para Tauri"]
    TA --> F1
    F1 --> F2["Fase 2<br/>Temas e nota"]
    F2 --> F3["Fase 3<br/>Pílula, cartão e bandeja"]
    F3 --> F4["Fase 4<br/>Instalador e ajustes"]
```

| Fase | Entrega | Pronto quando |
|---|---|---|
| 0 | Janela flutuante igual em Slint e Tauri | Memória, CPU e foco medidos nas duas |
| 1 | Coletor e banco, sem interface | Busca as fontes e não grava repetidas |
| 2 | Temas, grupos e nota | Notas conferidas à mão em notícias reais |
| 3 | Interface completa | Notícia importante vira cartão sem roubar o foco |
| 4 | Instalador e início com o Windows | Roda por uma semana dentro das metas |

## 13. Riscos

| Risco | Como reduzir |
|---|---|
| Muito aviso irrita o usuário | Limite por hora, silêncio e botão "Menos" |
| Nota erra o que é importante | Mostrar o motivo da nota e ajustar com dados reais |
| Site muda ou remove o feed | Uma fonte com erro não afeta as outras, e a tela mostra qual falhou |
| Slint não faz algo da janela | Fase 0 testa antes, e o Tauri é o plano B |
| Antivírus desconfia do programa | Assinar o instalador antes de distribuir |

## 14. Decisões para você avaliar

1. **Interface:** pílula + cartão (recomendada) ou barra fina sempre visível?
2. **Sistema:** só Windows no começo (recomendado) ou já pensar em Mac e Linux?
3. **Público:** uso pessoal (recomendado para começar) ou distribuir para outras pessoas? Isso muda a necessidade de assinatura e servidor.
4. **Idioma:** mostrar as notícias no idioma original (recomendado) ou traduzir? Traduzir exige um serviço extra.

## 15. Referências

- [Rattle: repositório oficial](https://github.com/anthropics/rattle)
- [Rattle: Help Net Security](https://www.helpnetsecurity.com/2026/12/21/anthropic-rattle-language-available/)
- [Slint: histórico de versões](https://github.com/slint-ui/slint/blob/master/CHANGELOG.md)
- [Slint: licenças](https://github.com/slint-ui/slint/blob/master/LICENSE.md)
- [Tauri: discussão sobre memória com WebView2](https://github.com/tauri-apps/tauri/issues/5889)
