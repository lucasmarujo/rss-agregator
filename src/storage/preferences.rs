//! O que a pessoa escolheu para o programa todo.

use rusqlite::{Connection, OptionalExtension, params};

use super::StorageError;

const PILL_POSITION: &str = "pill_position";

/// Onde a pessoa deixou a pílula, em pixels da tela. `None` se ela nunca foi movida.
pub fn pill_position(connection: &Connection) -> Result<Option<(i32, i32)>, StorageError> {
    let position = connection
        .query_row(
            "SELECT value ->> 0, value ->> 1 FROM preference WHERE name = ?1",
            [PILL_POSITION],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    Ok(position)
}

pub fn save_pill_position(connection: &Connection, (x, y): (i32, i32)) -> Result<(), StorageError> {
    connection.execute(
        "INSERT INTO preference (name, value) VALUES (?1, json_array(?2, ?3))
         ON CONFLICT (name) DO UPDATE SET value = excluded.value",
        params![PILL_POSITION, x, y],
    )?;
    Ok(())
}
