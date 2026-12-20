//! matrix/row_to_col.c: ROWS as input (pull-up), COLS as output (driven low).
//! Active impl for this board (KEYBOARD_MATRIX_IMPL_ROW_TO_COL).
#![allow(non_snake_case)]

use crate::generated::*;
use crate::keyboard_gpio::KeyboardGpio;
use crate::matrix_coordinate::KeyboardMatrixCoordinate;
use crate::sdk::*;

// C: row_to_col.c: init_column
pub unsafe fn init_column(col: KeyboardGpio) {
    col.configure_output();
}

// C: row_to_col.c: init_row
pub unsafe fn init_row(row: KeyboardGpio) {
    row.configure_pull_up();
}

// C: row_to_col.c: keyboard_matrix_init
// NOTE: this implementation is for diode's cathodes(-) which face COLUMNS.
//  i.e. that current flows from ROWS to COLUMNS.
// This implementation configures ROWS as Input (Pull Up),
// and COLS as Output (reset to low when scanned).
pub unsafe fn keyboard_matrix_init() {
    RCC_APB2PeriphClockCmd(RCC_APB2Periph_GPIOA, ENABLE);
    RCC_APB2PeriphClockCmd(RCC_APB2Periph_GPIOB, ENABLE);
    RCC_APB2PeriphClockCmd(RCC_APB2Periph_GPIOC, ENABLE);

    // Cols
    for i in 0u8..KEYBOARD_MATRIX_COL_COUNT as u8 {
        init_column(keyboard_matrix_cols[i as usize]);
        keyboard_matrix_cols[i as usize].set_high();
    }

    // Rows
    for i in 0u8..KEYBOARD_MATRIX_ROW_COUNT as u8 {
        init_row(keyboard_matrix_rows[i as usize]);
    }
}

// C: row_to_col.c: keyboard_matrix_scan_row_for_column
pub unsafe fn keyboard_matrix_scan_row_for_column(
    index: KeyboardMatrixCoordinate,
    scan_buf: &mut [bool; KEYBOARD_MATRIX_KEY_COUNT],
) {
    let row = keyboard_matrix_rows[usize::from(index.row)];

    if let Some(keymap_index) = index.keymap_index(&keymap_indices) {
        scan_buf[keymap_index] = row.is_low();
    }
}

// C: row_to_col.c: keyboard_matrix_scan_column
pub unsafe fn keyboard_matrix_scan_column(column_index: u8, scan_buf: &mut [bool; KEYBOARD_MATRIX_KEY_COUNT]) {
    let col = keyboard_matrix_cols[column_index as usize];

    col.set_low();
    Delay_Us(5);

    for row_index in 0u8..KEYBOARD_MATRIX_ROW_COUNT as u8 {
        let index = KeyboardMatrixCoordinate {
            column: column_index,
            row: row_index,
        };
        keyboard_matrix_scan_row_for_column(index, scan_buf);
    }

    col.set_high();
}

// C: row_to_col.c: keyboard_matrix_scan_raw
pub unsafe fn keyboard_matrix_scan_raw(scan_buf: &mut [bool; KEYBOARD_MATRIX_KEY_COUNT]) {
    for col_index in 0u8..KEYBOARD_MATRIX_COL_COUNT as u8 {
        keyboard_matrix_scan_column(col_index, scan_buf);
    }
}

// C: row_to_col.c: keyboard_matrix_is_sw_1_1_pressed
pub unsafe fn keyboard_matrix_is_sw_1_1_pressed() -> bool {
    let col = keyboard_matrix_cols[0];
    let row = keyboard_matrix_rows[0];
    col.set_low();
    Delay_Us(5);
    row.is_low()
}
