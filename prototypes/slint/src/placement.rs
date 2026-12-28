//! Onde a lista abre, em pixels da tela.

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
}
