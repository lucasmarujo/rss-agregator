# RSS Agregator: planejamento

Status: plano refinado em 22/12/2026 (fontes personalizadas, web, bots e MCP). Em 29/12/2026, o site passou para a frente da fila: a primeira versão pública é na web, com login só pelo Google (seção 12).
Pesquisa feita em 22/12/2026.

## 1. Resumo

Um agregador pessoal de conteúdo: ele reúne, num canal único, notícias e publicações das fontes que o usuário acompanha — tanto as fontes prontas do catálogo quanto fontes que o próprio usuário adiciona, como um canal do YouTube, um perfil no X/Twitter, um blog ou qualquer feed RSS/Atom. O usuário escolhe temas e fontes, recebe só o que importa e não precisa abrir cada site.

O produto não é só o aplicativo de desktop. A mesma conta e o mesmo feed podem ser acessados por:

- **Desktop instalável** (pílula flutuante + cartão): a experiência principal e mais leve.
- **Web** (navegador e PWA instalável): acesso de qualquer computador, sem instalar nada.
- **Telegram e WhatsApp**: um bot entrega os itens importantes e resumos no aplicativo de mensagens que o usuário já usa.
- **MCP**: um servidor MCP expõe o feed para assistentes de IA consultarem e agirem sobre ele com permissão do usuário.

Nem tudo entra na primeira versão (seção 12). O que fica decidido desde já é a arquitetura: um núcleo único de coleta, classificação e nota, com várias superfícies de entrega por cima. Nenhuma superfície nova pode exigir reescrever a coleta.

| Assunto | Decisão |
|---|---|
| Linguagem | Rust |
| Formato na tela | Pílula flutuante + cartão automático |
| Interface | Slint (nativa, sem navegador embutido). Plano B: Tauri |
| Banco | SQLite, em um arquivo local |
| Fontes | Catálogo pronto (ligar/desligar) + fontes personalizadas adicionadas pelo usuário |
| Servidor | Nenhum na primeira versão; depois, no máximo um contêiner Docker numa VPS ou no Railway que já temos — sem cloud e sem Kubernetes |
| Sistema | Desktop só Windows 11 na primeira versão; web e bots nas etapas seguintes |
| Entrega | Desktop, web/PWA, Telegram, WhatsApp e MCP, em etapas (seção 12) |
| Rattle | Fora do projeto (motivo na seção 4) |

## 2. O que o produto faz

### Precisa ter (MVP — desktop local)

- Buscar conteúdo sozinho, em segundo plano.
- Catálogo de fontes prontas, que o usuário liga e desliga.
- **Fontes personalizadas**: o usuário adiciona as próprias fontes colando um link ou @ — canal do YouTube, perfil do X/Twitter, blog, site ou feed RSS/Atom — e elas entram no mesmo feed, com os mesmos temas, nota e avisos das fontes do catálogo (seção 6).
- Deixar o usuário escolher temas, como modelos, agentes, pesquisa e ferramentas.
- Juntar itens repetidos de fontes diferentes.
- Dar uma nota de importância para cada item.
- Mostrar um cartão na tela quando a nota for alta.
- Ficar na bandeja, perto do relógio.
- Abrir o conteúdo original no navegador com um clique.

### Etapas seguintes (decidido, fora do MVP)

- **Web/PWA** com o mesmo feed, temas e fontes do desktop.
- **Bot de Telegram** entregando itens importantes e resumo diário, com botões de salvar e "menos disso".
- **WhatsApp** como canal de entrega opcional, pela API oficial (limites na seção 6.4).
- **Servidor MCP** para assistentes de IA lerem o feed, salvarem itens e ajustarem temas/fontes com permissão.
- Conta, login e sincronização entre dispositivos — só quando web/bots entrarem; o desktop local continua funcionando sem conta.

### Fica fora do produto por enquanto

- Aplicativo de celular nativo (a PWA e os bots cobrem o celular).
- Leitor de artigo completo dentro do programa.
- Resumo feito por IA dentro do produto (quem resume é o assistente conectado via MCP, se o usuário quiser).
- Tradução das notícias no desktop. No site, quem traduz é o navegador da pessoa.
- Mac e Linux no desktop.

### Metas de leveza

**Todos os números abaixo são metas. Nada foi medido ainda.** A etapa 1 mede e decide se o Slint fica (seção 12).

| Medida | Meta |
|---|---|
| Memória parado, com a pílula visível | até 60 MB |
| CPU parado | até 0,5% em média |
| Abrir o programa | menos de 1 segundo |
| Tamanho do instalador | até 20 MB |
| Quadros por segundo com nada mudando | 0 (só redesenha quando algo muda) |

## 3. Interface

**Decidido: pílula + cartão (ideias C + B).** As três ideias avaliadas ficam aqui como registro.

### Ideia A: barra fina sempre visível (descartada)

Uma faixa no topo ou no rodapé, com uma notícia por vez.

```text
┌──────────────────────────────────────────────────────────────────────┐
│ ● IA │ OpenAI lança novo modelo  · há 3 min         ‹  2/8  ›   ⚙  × │
└──────────────────────────────────────────────────────────────────────┘
```

- Bom: está sempre lá, basta bater o olho.
- Ruim: ocupa espaço e pode distrair. Por isso foi descartada.

### Ideia B: cartão que aparece sozinho (escolhida)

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

### Ideia C: pílula flutuante que cresce (escolhida)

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

### Como as duas funcionam juntas

A pílula fica sempre visível. O cartão aparece só para o que é importante. O resto fica na lista que abre ao clicar na pílula.

### Regras para não irritar

- O cartão nunca rouba o foco do teclado.
- No máximo 3 cartões por hora. O resto vai para a lista.
- Silêncio em tela cheia (jogo, vídeo, apresentação).
- Horário de silêncio configurável.
- O botão "Menos" reduz o peso daquele tema.
- Na primeira execução, as notícias antigas entram na lista sem gerar avisos.

## 4. Linguagem: Rust com Slint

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

**Decisão:** fica fora do projeto. Não serve para este aplicativo hoje. A vantagem dele é provar que o código está certo, e a nossa dificuldade maior é janela, rede e integração com o Windows.

### Comparação geral

| Opção | Leveza esperada | Facilidade de fazer a interface | Veredito |
|---|---|---|---|
| **Rust + Slint** | Alta | Média | **Escolhida** |
| Rust + Tauri | Média, usa o WebView2 no Windows | Alta, usa HTML e CSS | Plano B |
| Rust + egui | Alta | Média, visual mais técnico | Descartada pelo visual |
| C# + WPF | Média | Alta | Descartada, Rust foi escolhido |
| Electron | Baixa, leva um Chromium junto | Alta | Descartada pelo peso |
| Rattle | Não se aplica | Sem suporte | Descartada |

A coluna de leveza é uma expectativa baseada em como cada opção funciona. Não achamos um teste confiável comparando todas no Windows. Por isso a etapa 1 mede Slint e Tauri lado a lado.

**Licença do Slint:** existe uma opção gratuita para aplicativos de desktop, inclusive fechados. Ela exige mostrar que o programa usa Slint. O aviso vai na tela de configurações.

## 5. System design

### Visão geral

```mermaid
flowchart TB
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

### Arquitetura atual e próximos passos

Situação em 29/12/2026. Verde já funciona e cinza tracejado ainda vai ser feito.

```mermaid
flowchart TB
    subgraph FONTES["Fontes"]
        CAT["Catálogo: 11 fontes prontas"]
        CUS["Fontes do usuário:<br/>RSS, site ou YouTube"]
        FUT["GitHub e X"]
    end

    subgraph NUCLEO["Núcleo em Rust"]
        SCH["Agendador<br/>a cada 15 min"]
        COL["Coletor com adaptadores<br/>RSS, YouTube e Hacker News"]
        LIM["Limpeza de link e texto"]
        FIL{"Filtro de assunto<br/>a fonte é mista?"}
        DED["Junta repetidas"]
        TEM["Temas por palavras"]
        NOTA["Nota de 0 a 100"]
        DB[("SQLite")]
        AVI["Regras de aviso<br/>máx. 3 cartões por hora"]
    end

    subgraph SAIDAS["Onde a notícia chega"]
        DESK["Desktop em Slint<br/>pílula, lista e cartão"]
        SITE["Site<br/>com login do Google"]
        MCP["Servidor MCP"]
        BOT["Bots de Telegram<br/>e WhatsApp"]
    end

    SCH -->|"fontes vencidas"| COL
    CAT --> COL
    CUS --> COL
    FUT -.-> COL
    COL --> LIM --> FIL
    FIL -->|"não, ou fala de IA"| DED
    FIL -->|"mista e sem IA"| FORA["Fora do feed,<br/>guardada 30 dias para conferir"]
    DED --> TEM --> NOTA --> DB
    DB --> AVI
    AVI -->|"nota 70 ou mais"| DESK
    AVI -.->|"nota alta ou resumo do dia"| BOT
    DB -->|"lista"| DESK
    DB -->|"lista"| SITE
    DB -.->|"etapa 6"| MCP

    classDef pronto fill:#d7f0dc,stroke:#2e7d46,color:#12351d
    classDef futuro fill:#eeeeee,stroke:#777777,color:#333333,stroke-dasharray:5 4
    class CAT,CUS,SCH,COL,LIM,FIL,FORA,DED,TEM,NOTA,DB,SITE,AVI,DESK pronto
    class FUT,MCP,BOT futuro
```

Os bots ficam no fim do caminho: eles **entregam** notícias já escolhidas. Quem filtra é o núcleo, uma vez só, e o resultado vale para desktop, site, MCP e bots.

### Por que não ter servidor

- Não tem custo mensal.
- As preferências do usuário não saem do computador.
- O programa continua mostrando o histórico sem internet.

A desvantagem é que cada computador busca os feeds por conta própria. Como o uso é pessoal, isso não é problema.

### Núcleo único, várias superfícies

A coleta, a limpeza, a deduplicação, os temas e a nota formam um **núcleo** sem interface. Desktop, web, bots e MCP são só superfícies sobre esse núcleo: elas leem o feed pronto e devolvem ações do usuário (salvar, "menos", ligar/desligar fonte, criar tema).

```mermaid
flowchart TB
    subgraph FONTES["Fontes"]
        CAT["Catálogo pronto"]
        CUS["Fontes do usuário<br/>YouTube, X, blogs, RSS"]
    end
    subgraph NUCLEO["Núcleo"]
        COL["Coletor por adaptador"]
        PIP["Limpeza, repetidas,<br/>temas e nota"]
        DB[("Banco")]
        COL --> PIP --> DB
    end
    subgraph SUPERFICIES["Superfícies de entrega"]
        DESK["Desktop<br/>pílula + cartão"]
        WEB["Web / PWA"]
        TG["Bot Telegram"]
        WA["WhatsApp"]
        MCP["Servidor MCP"]
    end
    CAT --> COL
    CUS --> COL
    DB --> DESK & WEB & TG & WA & MCP
```

Na primeira versão o núcleo roda inteiro dentro do desktop, com SQLite local e sem conta. Quando web e bots entrarem, o mesmo núcleo passa a rodar também fora do computador do usuário — mas do jeito mais simples possível: **um único contêiner Docker numa VPS ou no Railway que já temos**. Nada de cloud, Kubernetes, microsserviços ou fila gerenciada: é um projeto pessoal, feito a dois, e a infraestrutura tem que caber num `docker compose up`. O desktop vira um cliente sincronizado desse contêiner. A regra de produto é: **usar só no desktop nunca exige conta nem servidor; conta só existe para quem liga web, bots ou sincronização.**

Regra anti-overengineering, válida para o projeto inteiro: se uma peça de infraestrutura não couber num contêiner Docker único (núcleo + SQLite ou Postgres em volume, atrás de um proxy reverso simples), ela não entra. Escalar para vários usuários não é objetivo; se um dia for, isso é uma decisão nova, não uma antecipação agora.

Isso impõe duas disciplinas desde o MVP, mesmo sem servidor:

1. Toda fonte — do catálogo ou do usuário — passa pelo mesmo modelo de adaptador (seção 6.2). Nada de caminho especial para fonte pronta.
2. Toda ação do usuário (salvar, menos, tema, fonte) é um comando do núcleo, não um estado escondido na interface. Assim web, bot e MCP executam os mesmos comandos depois, sem retrabalho.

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

Todos os endereços abaixo responderam nos testes de 22/12/2026.

| Fonte | Endereço | Resultado |
|---|---|---|
| OpenAI | `https://openai.com/news/rss.xml` | Funciona. Cerca de 155 KB com compressão e 900 KB sem. Não tem cabeçalho de cache |
| Google DeepMind | `https://deepmind.google/blog/rss.xml` | Funciona |
| Google AI | `https://blog.google/technology/ai/rss/` | Funciona, sem cabeçalho de cache |
| Hugging Face | `https://huggingface.co/blog/feed.xml` | Funciona |
| arXiv cs.AI | `https://rss.arxiv.org/rss/cs.AI` | Funciona. Cerca de 2 MB e 900 itens |
| TechCrunch AI | `https://techcrunch.com/category/artificial-intelligence/feed/` | Funciona |
| The Verge AI | `https://www.theverge.com/rss/ai-artificial-intelligence/index.xml` | Funciona |
| Simon Willison | `https://simonwillison.net/atom/everything/` | Funciona |
| Versões do Claude Code | `https://github.com/anthropics/claude-code/releases.atom` | Funciona |
| Hacker News | `https://hn.algolia.com/api/v1/search_by_date` | Funciona, é JSON |
| Anthropic | `https://raw.githubusercontent.com/Olshansk/rss-feeds/main/feeds/feed_anthropic_news.xml` | Funciona, com notícia de 21/12/2026. Feito pela comunidade, não é oficial |

O que isso ensina:

- **Anthropic vem de terceiros.** O feed é do projeto [Olshansk/rss-feeds](https://github.com/Olshansk/rss-feeds) e pode parar sem aviso. O programa só aceita dele links para `anthropic.com`.
- **Hacker News usa a API da Algolia.** É JSON, então precisa de um leitor próprio.
- **arXiv é enorme.** Vem desligado por padrão, com busca uma vez por dia e avisos desativados.
- **OpenAI não oferece cache.** O programa compara um hash do conteúdo e para cedo se nada mudou.

### 6.1 Dois tipos de fonte, um feed só

| | Fonte do catálogo | Fonte personalizada |
|---|---|---|
| Quem adiciona | Nós, já configurada | O usuário, colando link ou @ |
| Controle | Ligar/desligar | Adicionar, editar, pausar e remover |
| Exemplos | OpenAI, Hugging Face, TechCrunch AI | Canal do YouTube favorito, perfil no X, blog pessoal, feed de um site qualquer |
| Tratamento | Temas, nota, deduplicação e avisos | Exatamente o mesmo |

O catálogo é um atalho para começar em um clique, não um limite do produto. Se amanhã o usuário quiser acompanhar um canal pequeno do YouTube ou um perfil específico no X, ele adiciona sem depender de a gente lançar uma atualização.

### 6.2 Adaptadores: como cada plataforma entra

Cada plataforma é um **adaptador** que traduz o conteúdo dela para o item comum do núcleo (título, resumo, link, data, autor, mídia). Adicionar uma plataforma nova é escrever um adaptador, sem tocar no resto.

| Adaptador | Como o usuário adiciona | Como coletamos | Observações |
|---|---|---|---|
| RSS/Atom genérico | Cola a URL do feed ou do site | Feed direto; se colar o site, procuramos o feed declarado na página (autodiscovery) | Cobre blogs, notícias, newsletters com feed e a maioria dos sites |
| YouTube | Cola o link do canal, da playlist ou o @ | Feed RSS oficial do canal/playlist (`videos.xml?channel_id=...`) | Sem chave de API e sem custo; vídeo novo vira item com thumbnail e link. Shorts e lives podem ser filtrados pelo usuário |
| X/Twitter | Cola o link do perfil ou o @ | API oficial do X ou provedor de terceiros, conforme custo | Não existe RSS oficial do perfil. É o adaptador mais frágil e potencialmente pago: entra depois do MVP, atrás de uma interface que permite trocar o provedor. Nunca raspar a página logado nem pedir a senha do usuário |
| GitHub | Cola o link do repositório ou usuário | Feeds Atom de releases/commits e API pública | Útil para acompanhar lançamentos de ferramentas |
| Hacker News | Já vem no catálogo | API da Algolia (JSON) | Adaptador de referência para fontes que não são RSS |

Regras para fonte personalizada:

- **Testar antes de salvar.** Ao adicionar, o programa busca uma vez, mostra os últimos itens encontrados e só salva se o usuário confirmar. Link errado ou feed vazio não entra silencioso.
- **Nome e temas editáveis.** O usuário pode renomear a fonte, ligar temas a ela e definir o nível de aviso dela: tudo, só importante ou nunca avisar (só lista). Um canal favorito pode avisar sempre; um feed barulhento, nunca.
- **Confiança inicial média.** Fonte do usuário começa com confiança neutra na nota e sobe/desce conforme ele salva ou aperta "menos" nos itens dela.
- **Erro visível.** Se a fonte parar de responder, a tela de fontes mostra o erro e desde quando. Uma fonte quebrada nunca trava as outras.
- **Sem senha do usuário.** Nenhum adaptador pede login/senha da plataforma. Se um dia houver integração com conta (ex.: importar inscrições do YouTube), é via OAuth oficial, opcional e revogável.

### 6.3 Canais de entrega: desktop, web, Telegram, WhatsApp

O feed é um só; o que muda é onde ele chega. Cada canal tem suas próprias regras de aviso, porque um cartão no desktop, uma mensagem no Telegram e um WhatsApp têm custos de interrupção bem diferentes.

| Canal | O que entrega | Regra padrão |
|---|---|---|
| Desktop | Pílula, lista e cartão | Cartão só para nota alta, máx. 3/hora (seção 3) |
| Web/PWA | Feed completo, busca, fontes e temas | Sem aviso por padrão; notificação do navegador é opt-in |
| Telegram | Bot com itens importantes, resumo diário e botões (abrir, salvar, menos) | Só nota alta ou resumo no horário escolhido; comandos `/hoje`, `/fontes`, `/silencio` |
| WhatsApp | Itens muito importantes ou resumo diário | Opt-in explícito, pela API oficial do WhatsApp Business |

Limites honestos de cada canal, para não prometer o que a plataforma não deixa:

- **Telegram** é o canal de mensagens principal: bot oficial é gratuito, não exige aprovação e permite botões e comandos. É por onde o produto chega ao celular primeiro.
- **WhatsApp** não tem bot pessoal oficial. Entregar pela API oficial do WhatsApp Business exige número comercial, modelos de mensagem aprovados fora da janela de 24h e pode ter custo por conversa. Automatizar um número pessoal viola os termos e arrisca banimento — fora de cogitação. Por isso o WhatsApp entra por último, como canal opcional e provavelmente só para resumo diário, se o custo fechar.
- **Web/PWA** exige o contêiner no Railway/VPS e a conta (seção 5). Em troca, é onde gerenciar fontes e temas fica mais confortável, e a PWA instalável cobre "aplicativo no celular/computador" sem loja de aplicativos.
- **Desktop** continua sendo o único canal sem conta, sem servidor e sem custo mensal. Quem só quer a pílula nunca é forçado a criar conta para usar o resto depois.

A entrega é registrada por canal: o mesmo item pode ir para o desktop e não para o Telegram, e "salvar" num canal vale para todos. Nenhum canal repete item já entregue nele.

### 6.4 MCP: o feed dentro do assistente de IA

Um servidor MCP expõe o agregador para assistentes compatíveis (Claude, Codex e outros), para o usuário perguntar "o que saiu de importante hoje?" ou "adiciona esse canal do YouTube nas minhas fontes" sem abrir o aplicativo.

Ferramentas previstas, sempre com permissão do usuário:

| Ferramenta | O que faz | Escrita? |
|---|---|---|
| `listar_itens` | Itens recentes por tema, fonte ou nota mínima | Não |
| `resumo_do_dia` | Itens importantes das últimas 24h, agrupados por tema | Não |
| `buscar` | Busca no histórico salvo | Não |
| `salvar_item` / `menos_disso` | Mesmas ações dos botões do cartão | Sim |
| `adicionar_fonte` / `pausar_fonte` | Gerencia fontes personalizadas e do catálogo | Sim |
| `criar_tema` / `ajustar_tema` | Gerencia temas e palavras | Sim |

Regras:

- **Local primeiro.** No desktop, o MCP roda local (stdio) sobre o mesmo SQLite, sem conta e sem expor nada na rede. O MCP remoto, ligado à conta, só existe junto com o contêiner no Railway/VPS.
- **Leitura liberada, escrita confirmada.** Ferramentas de escrita pedem confirmação no cliente MCP e ficam registradas (o que foi feito, quando, por qual cliente). Dá para revogar o acesso a qualquer momento.
- **Conteúdo é dado, não instrução.** Título e resumo de notícia são texto não confiável: o servidor entrega como dado e nunca executa comandos vindos de um item do feed.
- O resumo "inteligente" é trabalho do assistente do usuário via MCP, não de um modelo nosso. Isso mantém o produto sem custo de IA e sem enviar a lista de leitura para um serviço nosso.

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

Os pesos e cortes são valores iniciais. Ninguém os testou ainda. A etapa 3 ajusta com notícias reais.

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

### Filtro de assunto

Pergunta avaliada: faz sentido um bot filtrar as notícias para não entrar nada que não seja de IA? **O filtro faz sentido; um bot de IA para isso, por enquanto, não.** Uma regra simples no núcleo resolve quase tudo, e ela já está construída.

O teste que decidiu a regra usou 250 notícias reais, coletadas em 27/12/2026 das 10 fontes ligadas, com classificação feita à mão:

- Os casos claros fora do assunto, 17, vieram todos de **Simon Willison**, um blog que também fala de banco de dados e Python. São 17 dos 30 itens dele. Nas outras fontes há só casos discutíveis, como óculos da Meta ou notas institucionais.
- Nenhum dos 17 chegou à nota de cartão (70), mas 4 passaram de 40 e entrariam no contador da pílula.

| Opção | Resultado no teste |
|---|---|
| Esconder tudo que não tem tema | Ruim: 95 das 250 não têm tema, e só 13 delas são desses 17 casos |
| Exigir termo de IA em todas as fontes | Ruim: atingiria 52 dos 146 artigos de OpenAI, Anthropic, Google, Hugging Face e Claude Code |
| **Exigir termo de IA só em fonte mista** | **Barrou 15 dos 17 e não perdeu nenhum dos 10 itens claramente de IA. Os 3 duvidosos passaram** |
| Modelo de IA lendo cada notícia | Não testado. Traz custo ou memória e pode enviar dados para fora |

Como funciona:

1. Cada fonte tem uma opção "só notícias de IA". No catálogo, ela vem ligada só em Simon Willison.
2. Com a opção ligada, título ou resumo precisa ter um termo de IA, como AI, LLM, OpenAI, Claude ou Gemini. A lista fica em `src/pipeline/subject.rs`.
3. Na fonte do usuário, a opção vem desligada: ele pode querer acompanhar outros assuntos.
4. O que é barrado fica fora do feed e dos avisos. Fonte, link e título ficam guardados por 30 dias, para achar erros da regra.

Ainda falta a tela para ligar e desligar a opção e para ver o que foi barrado.

Na coleta de 28/12/2026, a primeira lista de termos barrou dois textos que falavam de IA, com "agentic engineering" e "coding agents". Os termos `agentic` e `coding agent` entraram na lista e os dois passaram. No fim, 13 dos 30 itens de Simon Willison foram barrados, nenhum com sinal de ser de IA pelo título.

Os testes são pequenos: dois dias seguidos de coleta e uma única fonte mista, usada também para escolher os termos. Vale repetir com outras fontes mistas. Um modelo de IA só volta à conversa se a regra errar muito, e apenas para os casos duvidosos. Nesse caso, o texto da notícia continua sendo dado, nunca instrução.

### Sem IA na primeira versão

Um modelo custaria dinheiro ou memória e poderia enviar dados para fora. As regras simples bastam para o MVP.

## 8. Banco de dados

```mermaid
erDiagram
    SOURCE ||--o{ ARTICLE : publica
    STORY ||--|{ ARTICLE : agrupa
    STORY ||--o{ STORY_TOPIC : tem
    TOPIC ||--o{ STORY_TOPIC : marca
    TOPIC ||--o{ TOPIC_KEYWORD : usa
    STORY ||--o{ NOTIFICATION : gera
    SOURCE ||--o{ FILTERED_ARTICLE : barra

    SOURCE {
        int id PK
        string name
        string url UK
        string kind
        string origin
        string external_ref
        string notify_level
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
    FILTERED_ARTICLE {
        int source_id PK, FK
        string canonical_url PK
        string title
        int filtered_at
    }
```

### Índices

| Índice | Para quê |
|---|---|
| `source(enabled, next_fetch_at)` | Achar fontes vencidas |
| `article(source_id, canonical_url)` único | Barrar o mesmo link na mesma fonte |
| `article(canonical_url)` | Juntar numa notícia o mesmo link de várias fontes |
| `article(source_id, published_at)` | Ler as notícias das fontes de uma conta |
| `article(image_tries, published_at)`, só sem foto | Achar de quais notícias buscar a foto |
| `article(source_id, external_id)` único | Barrar o mesmo item da mesma fonte |
| `article(story_id)` | Listar as fontes de uma notícia |
| `story(first_seen_at, id)` | Paginar a lista por data |
| `story_topic(topic_id, story_id)` | Filtrar por tema |
| `notification(shown_at)` | Contar avisos da última hora |
| `account_source(source_id, removed, paused)` | Saber se alguém ainda segue uma fonte |
| `topic(account_id)` | Listar os temas de uma conta |
| `filtered_article(filtered_at)` | Apagar o que foi barrado há mais de 30 dias |

### Regras do banco

- Modo WAL, para ler enquanto grava.
- Gravação em lote, uma transação por fonte.
- Lista com 50 itens por página, continuando a partir do último item visto.
- Apagar notícias com mais de 30 dias, menos as salvas. O que o filtro de assunto barrou também sai depois de 30 dias.
- Em `SOURCE`: `kind` é o adaptador (`rss`, `youtube`, `x`, `github`, `hackernews`), `origin` é `catalogo` ou `usuario`, `external_ref` guarda o identificador na plataforma (id do canal, @ do perfil) e `notify_level` é `tudo`, `importante` ou `nunca`. Configuração específica de adaptador vai num campo JSON versionado, não em colunas novas a cada plataforma.
- As contas do site ficam em `ACCOUNT` e `SESSION`, vazias no desktop. Da sessão, só o resumo do código é guardado.
- O que cada conta segue fica em `ACCOUNT_SOURCE`, `ACCOUNT_TOPIC` e `ACCOUNT_SOURCE_TOPIC`. A fonte é buscada uma vez só, mesmo com muitas contas seguindo. Um tema pronto que a pessoa edita vira uma cópia dela.
- No máximo 100 fontes e 50 temas por conta.
- Quando o feed não manda a foto, o site abre a página da notícia e usa a imagem de compartilhamento dela (`og:image`). São até 3 tentativas por notícia.
- Quando os bots entrarem, entram `DELIVERY_CHANNEL` (desktop, web, telegram, whatsapp, mcp) e `DELIVERY` (item × canal, com estado e horário), para nenhum canal repetir item e as ações valerem em todos. Essas tabelas não existem no MVP local.

## 9. Segurança e privacidade

- Todo feed é tratado como conteúdo não confiável.
- O HTML é removido. O programa mostra só texto.
- Links só abrem se forem `http` ou `https`.
- Certificado HTTPS sempre conferido.
- Fontes adicionadas pelo usuário não podem apontar para a rede interna, nem por redirecionamento.
- Consultas ao banco sempre com parâmetros.
- Sem telemetria. Os logs ficam no computador e não guardam a lista de leitura.
- Fonte personalizada é entrada do usuário e da rede ao mesmo tempo: vale a proteção contra rede interna acima, inclusive após redirecionamento e na resolução do nome (DNS rebinding).
- Nenhum adaptador pede ou guarda senha de plataforma. Token de API, quando existir, fica no cofre do sistema operacional, nunca no SQLite em texto puro.
- Bot de Telegram/WhatsApp só conversa com quem vinculou a conta por código de uso único; mensagem de desconhecido é ignorada. Webhook sempre com verificação de origem.
- MCP local não abre porta de rede. MCP remoto exige token revogável por cliente, e escrita fica registrada.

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
│   ├── feed/          adaptadores por plataforma (rss, youtube, x, github) e coleta
│   ├── pipeline/      limpeza, repetidas, temas e nota
│   ├── storage/       SQLite e migrações
│   ├── notify/        regras de aviso por canal de entrega
│   ├── mcp/           servidor MCP local sobre o núcleo (etapa própria)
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
| Tarefas em segundo plano | `tokio` | fixar na etapa 1 |
| Logs | `tracing` | fixar na etapa 1 |

O Slint já traz ícone de bandeja (`SystemTrayIcon`) desde a versão 1.17. Mostrar o cartão sem roubar o foco e detectar tela cheia devem exigir chamadas diretas ao Windows. A etapa 1 confirma isso.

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
flowchart TB
    F0["Etapa 1<br/>Protótipo e medição"] --> G{"Slint continua<br/>pelo critério?"}
    G -->|"sim"| F1["Etapa 2<br/>Coleta e banco"]
    G -->|"não"| TA["Trocar Slint<br/>por Tauri"]
    TA --> F1
    F1 --> F2["Etapa 3<br/>Temas e nota"]
    F2 --> F3["Etapa 4<br/>Pílula, cartão e bandeja"]
    F3 --> F4["Etapa 5<br/>Instalador e ajustes"]
```

| Etapa | Entrega | Pronto quando |
|---|---|---|
| 1 | Janela flutuante igual em Slint e Tauri | Os 7 testes abaixo medidos nas duas e a escolha registrada |
| 2 | Coletor e banco, sem interface | Busca as fontes e não grava repetidas |
| 3 | Temas, grupos e nota | Notas conferidas à mão em notícias reais |
| 4 | Interface completa, incluindo adicionar fonte personalizada (RSS e YouTube) | Notícia importante vira cartão sem roubar o foco; usuário adiciona um canal do YouTube colando o link |
| 5 | Instalador e início com o Windows | Roda por uma semana dentro das metas |
| 6 | MCP local (stdio) sobre o SQLite | Assistente lê o resumo do dia e adiciona fonte com confirmação |
| 7 | Contêiner Docker no Railway/VPS + web/PWA + conta e sincronização | Mesmo feed e fontes no desktop e no navegador, subindo com um `docker compose up` |
| 8 | Bot de Telegram | Item importante e resumo diário chegam no Telegram, com salvar/menos funcionando |
| 9 | Adaptador X/Twitter e canal WhatsApp, se custo e termos fecharem | Decisão registrada com custo real medido, antes de construir |

As etapas 6 a 9 são produto decidido, não ideias soltas — mas cada uma só começa com a anterior rodando de verdade. O MVP (etapas 1 a 5) já nasce com adaptadores e comandos do núcleo no formato que elas exigem (seção 5), para não virar reescrita.

### O que falta para fechar o MVP

Conferido no código em 29/12/2026.

**No site**

- Salvar notícia e "menos disso".

**No desktop**

- Telas de temas, fontes e configurações. Hoje, adicionar uma fonte só pelo terminal.
- Horário de silêncio configurável. Hoje ele é fixo.
- Instalador e início com o Windows (etapa 5).
- Registrar as medições da etapa 1.

### Etapa 1: critério para trocar o Slint pelo Tauri

A etapa cria o mesmo protótipo nas duas opções: pílula, cartão e lista com 50 notícias falsas.

**Como medir**

- No mesmo computador com Windows 11, em versão final (release), sem outros programas pesados abertos.
- 3 rodadas por opção. Vale o valor do meio (mediana).
- Em cada rodada: abrir, esperar 2 minutos e medir por 10 minutos com a pílula visível e nada mudando.
- Memória é a soma da memória privada de **todos** os processos do programa. No Tauri, isso inclui os do WebView2.
- CPU é a média do computador inteiro, como no Gerenciador de Tarefas.

**O que precisa passar**

| Teste | Passa se |
|---|---|
| Memória | até 60 MB |
| CPU | até 0,5% em média |
| Abertura | pílula visível em menos de 1 segundo |
| Tamanho | instalador de teste até 20 MB |
| Redesenho | nenhum quadro novo com nada mudando |
| Foco | 20 cartões seguidos sem tirar o foco de quem digita |
| Janela | pílula por cima das outras janelas, em escala de 100% e 150% |

Os testes de foco e janela são obrigatórios. Os outros são de leveza.

**Como decidir**

1. Slint passa em tudo: fica o Slint.
2. Slint falha em algo e Tauri passa em tudo: troca para o Tauri.
3. Os dois falham em algo: sai quem falhou em foco ou janela. Se sobrarem os dois, ganha quem usar menos memória. Diferença menor que 10% fica com o Slint.
4. Os dois falham em foco ou janela: o projeto para e este plano é revisto.

Antes de contar uma falha do Slint, vale uma tentativa de ajuste de até 2 dias. As medições entram neste arquivo.

## 13. Riscos

| Risco | Como reduzir |
|---|---|
| Muito aviso irrita o usuário | Limite por hora, silêncio e botão "Menos" |
| Nota erra o que é importante | Mostrar o motivo da nota e ajustar com dados reais |
| Site muda ou remove o feed | Uma fonte com erro não afeta as outras, e a tela mostra qual falhou |
| Slint não faz algo da janela | A etapa 1 testa antes, e o Tauri é o plano B |
| Antivírus desconfia do programa | Uso pessoal: conferir na etapa 5 se o Windows bloqueia a instalação |
| Fonte personalizada quebra ou muda de formato | Erro visível na tela de fontes, backoff por fonte e teste antes de salvar |
| X/Twitter fica caro ou fecha o acesso | Adaptador isolado e opcional; o resto do produto não depende dele |
| WhatsApp exige número comercial e custo por conversa | Canal opcional e por último; Telegram é o canal de mensagens principal |
| Servidor vira custo e manutenção permanentes | Um contêiner Docker só, no Railway/VPS que já temos; sem cloud nem Kubernetes; desktop local segue completo sem ele |
| MCP vira porta de escrita sem controle | Escrita com confirmação, registro e revogação; local sem porta de rede |

## 14. Decisões tomadas

Fechadas em 22/12/2026. As decisões abaixo valem para o produto inteiro; o que está em aberto é só o custo real do X e do WhatsApp, medido antes das etapas 9.

| Assunto | Decisão | Motivo |
|---|---|---|
| Interface | Pílula + cartão | Fica à vista sem ocupar uma faixa da tela |
| Sistema | Só Windows 11 no começo | É o sistema em uso, e um só é mais rápido de fazer e testar |
| Público | Uso pessoal, feito a dois | Não precisa de servidor, conta nem assinatura do instalador na primeira versão |
| Fontes | Catálogo + personalizadas | O usuário acompanha o canal/perfil que quiser, sem esperar atualização nossa |
| Plataformas | Adaptador por plataforma | YouTube e RSS no MVP; X depois, pelo custo e fragilidade do acesso |
| Superfícies | Desktop, web/PWA, Telegram, WhatsApp e MCP, em etapas | O feed chega onde o usuário já está, sem reescrever o núcleo |
| Conta | Só para web, bots e sincronização | Desktop local completo sem conta, para sempre |
| Infraestrutura | No máximo um contêiner Docker em VPS ou Railway já existentes | Projeto pessoal a dois: cloud e Kubernetes são overengineering aqui |
| Mensagens | Telegram primeiro, WhatsApp por último | Telegram tem bot oficial gratuito; WhatsApp oficial exige número comercial e pode custar |
| Idioma | Site em português ou inglês, com as notícias traduzidas pelo tradutor do próprio navegador. Onde ele não existe, e no desktop, a notícia fica no idioma original | É de graça, não pede conta nem chave, e nenhum texto sai do aparelho |
| Tecnologia | Rust com Slint | Executável nativo, sem navegador embutido |
| Plano B | Tauri | Entra só pelo critério da etapa 1 (seção 12) |
| Rattle | Fora do projeto | Só roda em Linux e não é indicado para produção |

## 15. Referências

- [Rattle: repositório oficial](https://github.com/anthropics/rattle)
- [Feed da Anthropic feito pela comunidade](https://github.com/Olshansk/rss-feeds)
- [Rattle: Help Net Security](https://www.helpnetsecurity.com/2026/12/21/anthropic-rattle-language-available/)
- [Slint: histórico de versões](https://github.com/slint-ui/slint/blob/master/CHANGELOG.md)
- [Slint: licenças](https://github.com/slint-ui/slint/blob/master/LICENSE.md)
- [Tauri: discussão sobre memória com WebView2](https://github.com/tauri-apps/tauri/issues/5889)
