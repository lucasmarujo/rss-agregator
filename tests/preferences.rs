//! Preferências da pessoa, num banco em memória.

use std::path::Path;

use rss_agregator::storage;

#[test]
fn remembers_the_last_place_of_the_pill() {
    let connection = storage::open(Path::new(":memory:")).unwrap();
    assert_eq!(storage::pill_position(&connection).unwrap(), None);

    // Um monitor à esquerda do principal tem posições negativas.
    for place in [(1200, 300), (-900, 40)] {
        storage::save_pill_position(&connection, place).unwrap();
        assert_eq!(storage::pill_position(&connection).unwrap(), Some(place));
    }
}
