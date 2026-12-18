use mcrs_minecraft_collision_query::GridRow;
use mcrs_minecraft_entity_key::TileKey;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TileRows {
    rows: Vec<GridRow>,
    tiles: Vec<usize>,
    missed: Vec<(GridRow, TileKey)>,
    sorted: Vec<GridRow>,
    ends: Vec<usize>,
}

impl TileRows {
    pub(crate) fn push(&mut self, row: GridRow, key: TileKey, tile: Option<usize>) {
        match tile {
            Some(tile) => {
                self.tiles.push(tile);
                self.rows.push(row);
            }
            None => self.missed.push((row, key)),
        }
    }

    pub(crate) fn resolve_missed(&mut self, mut tile_of: impl FnMut(TileKey) -> usize) {
        for (row, key) in self.missed.drain(..) {
            self.tiles.push(tile_of(key));
            self.rows.push(row);
        }
    }

    pub fn sort(&mut self) {
        let Self {
            rows,
            tiles,
            sorted,
            ends,
            ..
        } = self;
        ends.clear();
        let tile_count = tiles.iter().max().map_or(0, |last| last.saturating_add(1));
        ends.resize(tile_count, 0);
        for &tile in &*tiles {
            if let Some(end) = ends.get_mut(tile) {
                *end += 1;
            }
        }
        let mut start = 0;
        for end in &mut *ends {
            let count = *end;
            *end = start;
            start += count;
        }
        sorted.clear();
        sorted.extend_from_slice(rows);
        for (&tile, row) in tiles.iter().zip(&*rows) {
            let Some(end) = ends.get_mut(tile) else {
                continue;
            };
            if let Some(slot) = sorted.get_mut(*end) {
                *slot = *row;
            }
            *end += 1;
        }
    }

    pub(crate) fn rows_of(&self, tile: usize) -> &[GridRow] {
        let start = tile.checked_sub(1).and_then(|before| self.ends.get(before));
        let end = self.ends.get(tile);
        match (start.copied().unwrap_or_default(), end) {
            (start, Some(&end)) => self.sorted.get(start..end).unwrap_or_default(),
            _ => &[],
        }
    }

    pub(crate) fn clear(&mut self) {
        self.rows.clear();
        self.tiles.clear();
        self.missed.clear();
        self.sorted.clear();
        self.ends.clear();
    }
}
