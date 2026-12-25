-- Para a tela de fontes mostrar o erro e desde quando ele acontece.

ALTER TABLE source ADD COLUMN failing_since INTEGER;
ALTER TABLE source ADD COLUMN last_error TEXT;
