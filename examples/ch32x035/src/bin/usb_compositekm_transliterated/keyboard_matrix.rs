//! keyboard_matrix.c: debounced matrix scan feeding the keymap.
#![allow(non_snake_case, non_camel_case_types)]

use crate::isr_cell::IsrOwned;

use crate::generated::*;
use crate::smart_keymap::*;

// C: keyboard_matrix.c: keyboard_matrix_init / keyboard_matrix_scan_raw /
// keyboard_matrix_is_sw_1_1_pressed are defined in the matrix implementation
// selected by KEYBOARD_MATRIX_IMPL_ROW_TO_COL.
pub unsafe fn keyboard_matrix_init() {
    if KEYBOARD_MATRIX_IMPL_ROW_TO_COL {
        crate::matrix_row_to_col::keyboard_matrix_init();
    } else {
        crate::matrix_col_to_row::keyboard_matrix_init();
    }
}

pub unsafe fn keyboard_matrix_scan_raw(scan_buf: &mut [bool; KEYBOARD_MATRIX_KEY_COUNT]) {
    if KEYBOARD_MATRIX_IMPL_ROW_TO_COL {
        crate::matrix_row_to_col::keyboard_matrix_scan_raw(scan_buf);
    } else {
        crate::matrix_col_to_row::keyboard_matrix_scan_raw(scan_buf);
    }
}

pub unsafe fn keyboard_matrix_is_sw_1_1_pressed() -> bool {
    if KEYBOARD_MATRIX_IMPL_ROW_TO_COL {
        crate::matrix_row_to_col::keyboard_matrix_is_sw_1_1_pressed()
    } else {
        crate::matrix_col_to_row::keyboard_matrix_is_sw_1_1_pressed()
    }
}

// C: keyboard_matrix.c: key_state_changed
pub unsafe fn key_state_changed(index: u32, new_state: bool) {
    let ev = KeymapInputEvent::from_key_state(index, new_state);
    keymap_register_input_event(ev);

    // C: `#ifdef KEYBOARD_SPLIT keyboard_split_write(ev);`
    // (Off for this board: generated::KEYBOARD_SPLIT_ENABLED == false.)
    if KEYBOARD_SPLIT_ENABLED {
        crate::keyboard_split_tx_dma::keyboard_split_write(ev);
    }
}

/// State owned by the TIM3 handler, the sole caller of `keyboard_matrix_scan`.
struct ScanState {
    raw: [bool; KEYBOARD_MATRIX_KEY_COUNT],
    debouncer: crate::debounce::MatrixDebouncer<KEYBOARD_MATRIX_KEY_COUNT>,
}

static SCAN_STATE: IsrOwned<ScanState> = IsrOwned::new(ScanState {
    raw: [false; KEYBOARD_MATRIX_KEY_COUNT],
    debouncer: crate::debounce::MatrixDebouncer::new(),
});

pub unsafe fn keyboard_matrix_scan() {
    // SAFETY: only the TIM3 handler calls this, and it does not re-enter.
    let state = SCAN_STATE.get_mut();
    keyboard_matrix_scan_raw(&mut state.raw);
    let ScanState { raw, debouncer } = state;
    debouncer.update(raw, |index, pressed| key_state_changed(index as u32, pressed));
}
