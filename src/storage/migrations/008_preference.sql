-- O que a pessoa escolheu para o programa todo. O valor é JSON, para caber qualquer escolha.

CREATE TABLE preference (
    name  TEXT NOT NULL PRIMARY KEY,
    value TEXT NOT NULL CHECK (json_valid(value))
) STRICT, WITHOUT ROWID;
