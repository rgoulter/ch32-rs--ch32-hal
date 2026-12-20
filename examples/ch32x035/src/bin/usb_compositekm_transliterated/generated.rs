//! Board-specific values, transliterated from the C build's nickel-generated output
//! for board ch32x-48 / keymap 48key-rgoulter.
//!
//! Sources (read-only; do not run nickel):
//! - build-ch32x-48-keymap-48key-rgoulter/keyboard/generated/keyboard_matrix.c
//! - build-ch32x-48-keymap-48key-rgoulter/keyboard/generated/keyboard_led.h
//! - build-ch32x-48-keymap-48key-rgoulter/keyboard/{keyboard,keyboard_led,keyboard_matrix}.cmake
//! - ncl/boards/ch32x-48.ncl (split not enabled: no keyboard_split.cmake generated)
#![allow(non_snake_case, non_upper_case_globals, dead_code)]

use ch32_hal::pac::{GPIOA, GPIOB, GPIOC};

use crate::keyboard_gpio::KeyboardGpio;

/* keyboard_matrix.cmake */
pub const KEYBOARD_MATRIX_IMPL_ROW_TO_COL: bool = true;
pub const KEYBOARD_MATRIX_KEY_COUNT: usize = 48;
pub const KEYBOARD_MATRIX_ROW_COUNT: usize = 7;
pub const KEYBOARD_MATRIX_COL_COUNT: usize = 7;

/* keyboard.cmake */
pub const KEYBOARD_DISABLE_SWD: bool = true;

/* keyboard_led.cmake */
pub const KEYBOARD_LED_ENABLED: bool = true;

/* No keyboard_split.cmake for this board: KEYBOARD_SPLIT is off. */
pub const KEYBOARD_SPLIT_ENABLED: bool = false;

/* generated/keyboard_matrix.c (port: 0=A, 1=B, 2=C) */
pub const keyboard_matrix_cols: [KeyboardGpio; KEYBOARD_MATRIX_COL_COUNT] = [
    KeyboardGpio::new(GPIOB, 1),  /* B1 */
    KeyboardGpio::new(GPIOA, 6),  /* A6 */
    KeyboardGpio::new(GPIOA, 9),  /* A9 */
    KeyboardGpio::new(GPIOA, 0),  /* A0 */
    KeyboardGpio::new(GPIOC, 3),  /* C3 */
    KeyboardGpio::new(GPIOA, 10), /* A10 */
    KeyboardGpio::new(GPIOA, 11), /* A11 */
];
pub const keyboard_matrix_rows: [KeyboardGpio; KEYBOARD_MATRIX_ROW_COUNT] = [
    KeyboardGpio::new(GPIOA, 4),  /* A4 */
    KeyboardGpio::new(GPIOC, 19), /* C19 */
    KeyboardGpio::new(GPIOA, 3),  /* A3 */
    KeyboardGpio::new(GPIOA, 2),  /* A2 */
    KeyboardGpio::new(GPIOA, 1),  /* A1 */
    KeyboardGpio::new(GPIOC, 18), /* C18 */
    KeyboardGpio::new(GPIOA, 7),  /* A7 */
];
pub const keymap_indices: [[i16; KEYBOARD_MATRIX_COL_COUNT]; KEYBOARD_MATRIX_ROW_COUNT] = [
    [0, 37, 27, 17, 7, 44, 34],
    [12, 2, 39, 29, 19, 9, 46],
    [24, 14, 4, 41, 31, 21, 11],
    [36, 26, 16, 6, 43, 33, 23],
    [1, 38, 28, 18, 8, 45, 35],
    [13, 3, 40, 30, 20, 10, 47],
    [25, 15, 5, 42, 32, 22, -1],
];

/* generated/keyboard_led.h: KEYBOARD_LED_PORT GPIOA, KEYBOARD_LED_PIN GPIO_Pin_5 */
pub const KEYBOARD_LED_PORT: ch32_hal::pac::gpio::Gpio = ch32_hal::pac::GPIOA;
pub const KEYBOARD_LED_PIN: u32 = 1 << 5;
