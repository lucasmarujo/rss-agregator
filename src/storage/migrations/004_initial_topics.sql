-- Temas iniciais da seção 7 do planejamento, com mais palavras em inglês e em português.
-- Entram uma vez só: depois disso, a pessoa pode mudar ou apagar.

INSERT OR IGNORE INTO topic (name, weight) VALUES
    ('Modelos', 20),
    ('Agentes', 20),
    ('Ferramentas de código', 20),
    ('Pesquisa', 20),
    ('Negócios', 20),
    ('Segurança e leis', 20);

WITH word (topic, keyword) AS (VALUES
    ('Modelos', 'model'),
    ('Modelos', 'modelo'),
    ('Modelos', 'LLM'),
    ('Modelos', 'GPT'),
    ('Modelos', 'ChatGPT'),
    ('Modelos', 'Claude'),
    ('Modelos', 'Opus'),
    ('Modelos', 'Gemini'),
    ('Modelos', 'Llama'),
    ('Modelos', 'DeepSeek'),
    ('Modelos', 'Qwen'),
    ('Modelos', 'Mistral'),
    ('Modelos', 'release'),
    ('Agentes', 'agent'),
    ('Agentes', 'agente'),
    ('Agentes', 'agentic'),
    ('Agentes', 'MCP'),
    ('Agentes', 'tool use'),
    ('Ferramentas de código', 'Claude Code'),
    ('Ferramentas de código', 'Codex'),
    ('Ferramentas de código', 'Copilot'),
    ('Ferramentas de código', 'Cursor'),
    ('Ferramentas de código', 'IDE'),
    ('Pesquisa', 'paper'),
    ('Pesquisa', 'benchmark'),
    ('Pesquisa', 'arXiv'),
    ('Pesquisa', 'research'),
    ('Pesquisa', 'researcher'),
    ('Pesquisa', 'pesquisa'),
    ('Negócios', 'funding'),
    ('Negócios', 'acquisition'),
    ('Negócios', 'acquire'),
    ('Negócios', 'partnership'),
    ('Negócios', 'investor'),
    ('Negócios', 'investimento'),
    ('Negócios', 'parceria'),
    ('Segurança e leis', 'safety'),
    ('Segurança e leis', 'security'),
    ('Segurança e leis', 'regulation'),
    ('Segurança e leis', 'lawsuit'),
    ('Segurança e leis', 'AI Act'),
    ('Segurança e leis', 'segurança'),
    ('Segurança e leis', 'regulamentação')
)
INSERT OR IGNORE INTO topic_keyword (topic_id, keyword)
SELECT topic.id, word.keyword FROM word JOIN topic ON topic.name = word.topic;
