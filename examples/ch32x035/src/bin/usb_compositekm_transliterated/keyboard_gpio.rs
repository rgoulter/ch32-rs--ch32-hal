//! GPIO operations used by the keyboard matrix scanner.
use ch32_hal::pac::gpio::Gpio;

use crate::sdk::*;

#[derive(Copy, Clone)]
pub struct KeyboardGpio {
    port: Gpio,
    pin: u8,
}

impl KeyboardGpio {
    pub const fn new(port: Gpio, pin: u8) -> Self {
        assert!(pin < 24);
        Self { port, pin }
    }

    pub fn is_low(self) -> bool {
        !self.port.indr().read().idr(usize::from(self.pin))
    }

    pub unsafe fn configure_pull_up(self) {
        self.configure(GPIO_Mode_IPU);
    }

    pub unsafe fn configure_output(self) {
        self.configure(GPIO_Mode_Out_PP);
    }

    unsafe fn configure(self, mode: u32) {
        GPIO_Init(self.port, &GPIO_InitTypeDef {
            GPIO_Pin: 1 << self.pin,
            GPIO_Mode: mode,
            GPIO_Speed: GPIO_Speed_50MHz,
        });
    }

    pub unsafe fn set_high(self) {
        GPIO_SetBits(self.port, 1 << self.pin);
    }

    pub unsafe fn set_low(self) {
        GPIO_ResetBits(self.port, 1 << self.pin);
    }
}
