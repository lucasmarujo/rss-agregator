//! Onde a lista e o cartão abrem, em pixels da tela.

use slint::{PhysicalPosition, PhysicalSize};

/// Um pedaço da tela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    pub fn new(position: PhysicalPosition, size: PhysicalSize) -> Self {
        Self {
            x: position.x,
            y: position.y,
            width: size.width.cast_signed(),
            height: size.height.cast_signed(),
        }
    }
}

/// Põe a lista embaixo da pílula. Sem espaço, põe em cima. Nunca sai da tela.
pub fn beside(pill: Area, list: PhysicalSize, gap: i32, screen: Area) -> PhysicalPosition {
    let list = Area::new(PhysicalPosition::new(0, 0), list);
    let right = screen.x + screen.width - list.width;
    let bottom = screen.y + screen.height - list.height;

    let below = pill.y + pill.height + gap;
    let above = pill.y - gap - list.height;
    let y = if below > bottom && above >= screen.y {
        above
    } else {
        below
    };

    // Numa tela menor que a lista, vale o canto de cima, à esquerda.
    PhysicalPosition::new(pill.x.min(right).max(screen.x), y.min(bottom).max(screen.y))
}

/// Põe o cartão no canto de baixo, à direita, com a mesma margem dos dois lados.
/// A sombra fica dentro da margem.
pub fn corner(card: PhysicalSize, shadow: i32, margin: i32, free: Area) -> PhysicalPosition {
    let card = Area::new(PhysicalPosition::new(0, 0), card);
    PhysicalPosition::new(
        free.x + free.width - margin - card.width,
        free.y + free.height - margin - card.height + shadow,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: PhysicalSize = PhysicalSize {
        width: 400,
        height: 518,
    };
    const SCREEN: Area = Area {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };

    fn open_from(x: i32, y: i32, screen: Area) -> (i32, i32) {
        let pill = Area {
            x,
            y,
            width: 145,
            height: 58,
        };
        let position = beside(pill, LIST, 6, screen);
        (position.x, position.y)
    }

    #[test]
    fn opens_below_the_pill() {
        assert_eq!(open_from(56, 56, SCREEN), (56, 120));
    }

    #[test]
    fn opens_above_when_there_is_no_room_below() {
        assert_eq!(open_from(56, 1000, SCREEN), (56, 476));
    }

    #[test]
    fn stays_inside_the_screen() {
        assert_eq!(open_from(1800, 56, SCREEN), (1520, 120));

        let second = Area {
            x: -1280,
            height: 600,
            width: 1280,
            ..SCREEN
        };
        assert_eq!(open_from(-1300, 300, second), (-1280, 82));
    }

    #[test]
    fn puts_the_card_above_the_taskbar() {
        let free = Area {
            height: 1032,
            ..SCREEN
        };
        let position = corner(PhysicalSize::new(400, 192), 10, 24, free);
        assert_eq!((position.x, position.y), (1496, 826));
    }
}
