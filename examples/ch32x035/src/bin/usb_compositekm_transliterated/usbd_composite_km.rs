//! usbd_composite_km.c: USB keyboard and mouse processing.
#![allow(non_snake_case, non_upper_case_globals, dead_code)]

use core::cell::Cell;
use core::sync::atomic::{AtomicU8, Ordering};

use critical_section::Mutex;

use crate::ch32x035_usbfs_device::*;
use crate::isr_cell::IsrOwned;
use crate::printf;
use crate::smart_keymap::{
    KeymapHidMouseReport, KeymapHidReport, UsbPackets, KEYMAP_HID_REPORT_CONSUMER_LEN,
};
use crate::sdk::*;
use crate::system_ch32x035::*;

/* Global Variable Definition */

/* Keyboard */
pub static KB_Scan_Done: AtomicU8 = AtomicU8::new(0x00);
// Report scratch space for keymap_tick, used only by the TIM3 handler.
static hid_report: IsrOwned<KeymapHidReport> = IsrOwned::new(KeymapHidReport {
    keyboard: [0; 8],
    custom: [0; 6],
    consumer: [0; KEYMAP_HID_REPORT_CONSUMER_LEN],
    mouse: KeymapHidMouseReport {
        pressed_buttons: 0,
        x: 0,
        y: 0,
        vertical_scroll: 0,
        horizontal_scroll: 0,
    },
});
// TIM3 produces the current reports. The foreground acknowledges each endpoint
// independently after its busy flag clears. Both are only accessed inside a
// critical section, so the pair is always seen consistently.
pub static CURRENT: Mutex<Cell<UsbPackets>> = Mutex::new(Cell::new(UsbPackets::RELEASED));
pub static ACKNOWLEDGED: Mutex<Cell<UsbPackets>> = Mutex::new(Cell::new(UsbPackets::RELEASED));
static KB_LED_Last_Status: AtomicU8 = AtomicU8::new(0x00);
// Written by the USBFS handler (HID SET_REPORT), read by the foreground.
pub static KB_LED_Cur_Status: AtomicU8 = AtomicU8::new(0x00);

/*********************************************************************
 * @fn      TIM3_Init
 */
pub unsafe fn TIM3_Init(arr: u16, psc: u16) {
    let mut TIM_TimeBaseStructure = TIM_TimeBaseInitTypeDef {
        TIM_Prescaler: 0,
        TIM_CounterMode: 0,
        TIM_Period: 0,
        TIM_ClockDivision: 0,
    };
    let mut NVIC_InitStructure = NVIC_InitTypeDef {
        NVIC_IRQChannel: 0,
        NVIC_IRQChannelPreemptionPriority: 0,
        NVIC_IRQChannelSubPriority: 0,
        NVIC_IRQChannelCmd: false,
    };

    /* Enable Timer3 Clock */
    RCC_APB1PeriphClockCmd(RCC_APB1Periph_TIM3, ENABLE);

    /* Initialize Timer3 */
    TIM_TimeBaseStructure.TIM_Period = arr;
    TIM_TimeBaseStructure.TIM_Prescaler = psc;
    TIM_TimeBaseStructure.TIM_ClockDivision = TIM_CKD_DIV1;
    TIM_TimeBaseStructure.TIM_CounterMode = TIM_CounterMode_Up;
    TIM_TimeBaseInit_TIM3(&TIM_TimeBaseStructure);

    TIM_ITConfig_TIM3(TIM_IT_Update, ENABLE);

    NVIC_InitStructure.NVIC_IRQChannel = TIM3_IRQn;
    NVIC_InitStructure.NVIC_IRQChannelPreemptionPriority = 1;
    NVIC_InitStructure.NVIC_IRQChannelSubPriority = 2;
    NVIC_InitStructure.NVIC_IRQChannelCmd = ENABLE;
    NVIC_Init(&NVIC_InitStructure);

    /* Enable Timer3 */
    TIM_Cmd_TIM3(ENABLE);
}

/*********************************************************************
 * @fn      TIM3_IRQHandler
 */
pub unsafe fn TIM3_IRQHandler() {
    if TIM_GetITStatus_TIM3(TIM_IT_Update) {
        /* Handle keyboard scan */
        KB_Scan();

        /* Handle keyboard scan data */
        KB_Scan_Handle();

        // C: `#ifdef KEYBOARD_LED_ENABLED keyboard_led_tick();` (enabled here)
        if crate::generated::KEYBOARD_LED_ENABLED {
            crate::keyboard_led::keyboard_led_tick();
        }

        let in_sync = critical_section::with(|cs| CURRENT.borrow(cs).get() == ACKNOWLEDGED.borrow(cs).get());
        if in_sync {
            // SAFETY: hid_report is only used here, and the TIM3 handler does not re-enter.
            let report = hid_report.get_mut();
            crate::smart_keymap::keymap_tick(report);
            let packets = UsbPackets::from(*report);
            critical_section::with(|cs| CURRENT.borrow(cs).set(packets));
        }

        /* Clear interrupt flag */
        TIM_ClearITPendingBit_TIM3(TIM_IT_Update);
    }
}

/*********************************************************************
 * @fn      KB_Scan_Init
 */
pub unsafe fn KB_Scan_Init() {
    crate::keyboard::keyboard_init();

    crate::smart_keymap::keymap_init();
}

/*********************************************************************
 * @fn      KB_Sleep_Wakeup_Cfg
 */
pub unsafe fn KB_Sleep_Wakeup_Cfg() {
    let mut EXTI_InitStructure = EXTI_InitTypeDef {
        EXTI_Line: 0,
        EXTI_Mode: 0,
        EXTI_Trigger: 0,
        EXTI_LineCmd: false,
    };

    /* Enable GPIOB clock */
    RCC_APB2PeriphClockCmd(RCC_APB2Periph_AFIO, ENABLE);

    GPIO_EXTILineConfig(GPIO_PortSourceGPIOB, GPIO_PinSource0);
    EXTI_InitStructure.EXTI_Line = EXTI_Line0;
    EXTI_InitStructure.EXTI_Mode = EXTI_Mode_Event;
    EXTI_InitStructure.EXTI_Trigger = EXTI_Trigger_Falling;
    EXTI_InitStructure.EXTI_LineCmd = ENABLE;
    EXTI_Init(&EXTI_InitStructure);

    GPIO_EXTILineConfig(GPIO_PortSourceGPIOB, GPIO_PinSource1);
    EXTI_InitStructure.EXTI_Line = EXTI_Line1;
    EXTI_InitStructure.EXTI_Mode = EXTI_Mode_Event;
    EXTI_InitStructure.EXTI_Trigger = EXTI_Trigger_Falling;
    EXTI_InitStructure.EXTI_LineCmd = ENABLE;
    EXTI_Init(&EXTI_InitStructure);

    GPIO_EXTILineConfig(GPIO_PortSourceGPIOB, GPIO_PinSource3);
    EXTI_InitStructure.EXTI_Line = EXTI_Line3;
    EXTI_InitStructure.EXTI_Mode = EXTI_Mode_Event;
    EXTI_InitStructure.EXTI_Trigger = EXTI_Trigger_Falling;
    EXTI_InitStructure.EXTI_LineCmd = ENABLE;
    EXTI_Init(&EXTI_InitStructure);

    GPIO_EXTILineConfig(GPIO_PortSourceGPIOB, GPIO_PinSource11);
    EXTI_InitStructure.EXTI_Line = EXTI_Line11;
    EXTI_InitStructure.EXTI_Mode = EXTI_Mode_Event;
    EXTI_InitStructure.EXTI_Trigger = EXTI_Trigger_Falling;
    EXTI_InitStructure.EXTI_LineCmd = ENABLE;
    EXTI_Init(&EXTI_InitStructure);

    // EXTI->INTENR |= MR0 | MR1 | MR3 | MR11
    ch32_hal::pac::EXTI.intenr().modify(|w| {
        for line in [0, 1, 3, 11] {
            w.set_mr(line, true);
        }
    });
}

/*********************************************************************
 * @fn      KB_Scan
 */
pub unsafe fn KB_Scan() {
    crate::keyboard_matrix::keyboard_matrix_scan();
    KB_Scan_Done.store(1, Ordering::Relaxed);
}

/*********************************************************************
 * @fn      KB_Scan_Handle
 */
pub unsafe fn KB_Scan_Handle() {}

/*********************************************************************
 * @fn      KB_LED_Handle
 */
pub fn KB_LED_Handle() {
    let cur = KB_LED_Cur_Status.load(Ordering::Relaxed);
    let last = KB_LED_Last_Status.load(Ordering::Relaxed);
    if cur != last {
        if (cur & 0x01) != (last & 0x01) {
            if cur & 0x01 != 0 {
                printf!("Turn on the NUM LED\r\n");
            } else {
                printf!("Turn off the NUM LED\r\n");
            }
        }
        if (cur & 0x02) != (last & 0x02) {
            if cur & 0x02 != 0 {
                printf!("Turn on the CAPS LED\r\n");
            } else {
                printf!("Turn off the CAPS LED\r\n");
            }
        }
        if (cur & 0x04) != (last & 0x04) {
            if cur & 0x04 != 0 {
                printf!("Turn on the SCROLL LED\r\n");
            } else {
                printf!("Turn off the SCROLL LED\r\n");
            }
        }
        KB_LED_Last_Status.store(cur, Ordering::Relaxed);
    }
}

/*********************************************************************
 * @fn      USB_Sleep_Wakeup_CFG
 */
pub unsafe fn USB_Sleep_Wakeup_CFG() {
    let mut EXTI_InitStructure = EXTI_InitTypeDef {
        EXTI_Line: 0,
        EXTI_Mode: 0,
        EXTI_Trigger: 0,
        EXTI_LineCmd: false,
    };

    EXTI_InitStructure.EXTI_Line = EXTI_Line28;
    EXTI_InitStructure.EXTI_Mode = EXTI_Mode_Event;
    EXTI_InitStructure.EXTI_Trigger = EXTI_Trigger_Rising;
    EXTI_InitStructure.EXTI_LineCmd = ENABLE;
    EXTI_Init(&EXTI_InitStructure);
}

/*********************************************************************
 * @fn      MCU_Sleep_Wakeup_Operate
 */
pub unsafe fn MCU_Sleep_Wakeup_Operate() {
    printf!("Sleep\r\n");
    __disable_irq();
    EXTI_ClearFlag(EXTI_Line0 | EXTI_Line1 | EXTI_Line3 | EXTI_Line11);
    EXTI_ClearFlag(EXTI_Line4 | EXTI_Line5 | EXTI_Line6 | EXTI_Line7);

    PWR_EnterSTOPMode(PWR_STOPEntry_WFE);
    SystemInit();
    SystemCoreClockUpdate();
    USBFS_RCC_Init();

    if EXTI_GetFlagStatus(EXTI_Line0 | EXTI_Line1 | EXTI_Line3 | EXTI_Line11) {
        EXTI_ClearFlag(EXTI_Line0 | EXTI_Line1 | EXTI_Line3 | EXTI_Line11);
        USBFS_Send_Resume();
    } else if EXTI_GetFlagStatus(EXTI_Line4 | EXTI_Line5 | EXTI_Line6 | EXTI_Line7) {
        EXTI_ClearFlag(EXTI_Line4 | EXTI_Line5 | EXTI_Line6 | EXTI_Line7);
        USBFS_Send_Resume();
    }
    __enable_irq();
    printf!("Wake\r\n");
}
