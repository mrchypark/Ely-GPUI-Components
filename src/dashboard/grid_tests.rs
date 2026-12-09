use super::{Grip, pulled};
use crate::dashboard::Tile;

#[test]
fn a_pull_moves_or_grows_a_tile_by_whole_cells() {
    let tile = Tile::new("a", (2, 1), (3, 2));
    assert_eq!(
        pulled(&tile, Grip::Move, (130.0, -70.0), (100.0, 80.0)),
        Tile::new("a", (3, 0), (3, 2))
    );
    assert_eq!(
        pulled(&tile, Grip::Move, (-900.0, 0.0), (100.0, 80.0)),
        Tile::new("a", (0, 1), (3, 2)),
        "not past the left edge"
    );
    assert_eq!(
        pulled(&tile, Grip::Size, (-400.0, 90.0), (100.0, 80.0)),
        Tile::new("a", (2, 1), (1, 3)),
        "at least a cell"
    );
}
