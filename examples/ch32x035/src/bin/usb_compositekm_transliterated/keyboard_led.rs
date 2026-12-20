//! keyboard_led.c: board LED blink. Enabled for this board
//! (KEYBOARD_LED_ENABLED); the `#ifdef KEYBOARD_LED_ENABLED` gating is
//! expressed via that const at the call sites.
#![allow(non_snake_case)]

use core::sync::atomic::{AtomicU16, AtomicU8, Ordering};

use crate::generated::*;
use crate::sdk::*;

// C: keyboard_led.c: keyboard_led_timer, keyboard_led_state
// Only keyboard_led_tick (TIM3) touches these, so load/store is enough.
static keyboard_led_timer: AtomicU16 = AtomicU16::new(0);
static keyboard_led_state: AtomicU8 = AtomicU8::new(0);

// C: keyboard_led.c: keyboard_led_init
pub unsafe fn keyboard_led_init() {
    let gpio_init_structure = GPIO_InitTypeDef {
        GPIO_Pin: KEYBOARD_LED_PIN,
        GPIO_Speed: GPIO_Speed_50MHz,
        GPIO_Mode: GPIO_Mode_Out_PP,
    };
    GPIO_Init(KEYBOARD_LED_PORT, &gpio_init_structure);
}

// C: keyboard_led.c: keyboard_led_tick
pub unsafe fn keyboard_led_tick() {
    // Toggle the LED every 1000 ticks
    let timer = keyboard_led_timer.load(Ordering::Relaxed) + 1;
    if timer > 1000 {
        keyboard_led_timer.store(0, Ordering::Relaxed);
        let state = 1 - keyboard_led_state.load(Ordering::Relaxed);
        keyboard_led_state.store(state, Ordering::Relaxed);

        GPIO_WriteBit(KEYBOARD_LED_PORT, KEYBOARD_LED_PIN, state);
    } else {
        keyboard_led_timer.store(timer, Ordering::Relaxed);
    }
}
