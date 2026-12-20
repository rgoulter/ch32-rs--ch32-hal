// C: keyboard_matrix.h: keyboard_matrix_coordinate_t
#[repr(C)]
#[derive(Copy, Clone)]
pub struct KeyboardMatrixCoordinate {
    pub row: u8,
    pub column: u8,
}

impl KeyboardMatrixCoordinate {
    pub fn keymap_index<const COLS: usize>(&self, indices: &[[i16; COLS]]) -> Option<usize> {
        usize::try_from(indices[usize::from(self.row)][usize::from(self.column)]).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::KeyboardMatrixCoordinate;

    #[test]
    fn looks_up_row_then_column_and_skips_negative_entries() {
        let indices = [[0, -1, 47], [31, i16::MAX, i16::MIN]];
        for (row, column, expected) in [
            (0, 0, Some(0)), (0, 1, None), (0, 2, Some(47)),
            (1, 0, Some(31)), (1, 1, Some(32767)), (1, 2, None),
        ] {
            assert_eq!(KeyboardMatrixCoordinate { row, column }.keymap_index(&indices), expected);
        }
    }
}
