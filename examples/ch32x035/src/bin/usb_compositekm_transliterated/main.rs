//! Transliteration of main.c (CH32X035 USB composite keyboard + mouse).
#![no_std]
#![no_main]
#![allow(non_snake_case, non_upper_case_globals)]

use core::cell::Cell;
use core::sync::atomic::Ordering;

use ch32_hal as _;
use panic_halt as _;

#[macro_use]
mod sdk;
mod report_policy;
mod transfer;
use report_policy::ReportPolicy;
mod ch32x035_it;
mod ch32x035_usbfs_device;
mod debounce;
mod generated;
mod isr_cell;
mod keyboard;
mod keyboard_gpio;
mod keyboard_led;
mod keyboard_matrix;
mod keyboard_split;
mod keyboard_split_rx_dma;
mod keyboard_split_tx_dma;
mod matrix_col_to_row;
mod matrix_coordinate;
mod matrix_row_to_col;
mod smart_keymap;
mod system_ch32x035;
mod usb_desc;
mod usbd_composite_km;

use ch32x035_usbfs_device::*;
use sdk::*;
use smart_keymap::UsbPackets;
use system_ch32x035::*;
use usbd_composite_km::*;


struct ReportSender<const N: usize> {
    submitted: [u8; N],
    endpoint: u8,
    policy: ReportPolicy,
}

impl<const N: usize> ReportSender<N> {
    fn new(endpoint: u8, policy: ReportPolicy) -> Self {
        Self { submitted: [0; N], endpoint, policy }
    }

    // Reports are shared with TIM3, so snapshot, arm and acknowledge one
    // endpoint inside a critical section; no USBFS or TIM3 interrupt can
    // change the reports or IN state halfway through.
    fn poll(&mut self, field: fn(&mut UsbPackets) -> &mut [u8; N]) {
        critical_section::with(|cs| {
            if USBFS_DevEnumStatus.load(Ordering::Relaxed) == 0 {
                return;
            }
            let snapshot = |packets: &critical_section::Mutex<Cell<UsbPackets>>| {
                let mut copy = packets.borrow(cs).get();
                *field(&mut copy)
            };
            let state = in_state(cs, self.endpoint);
            if state == transfer::InState::Complete {
                let mut acknowledged = ACKNOWLEDGED.borrow(cs).get();
                *field(&mut acknowledged) = self.submitted;
                ACKNOWLEDGED.borrow(cs).set(acknowledged);
                set_in_state(cs, self.endpoint, transfer::InState::Idle);
            } else if state.should_submit(|| {
                let current = snapshot(&CURRENT);
                self.policy.should_send(current != snapshot(&ACKNOWLEDGED), || current != [0; N])
            }) {
                self.submitted = snapshot(&CURRENT);
                // SAFETY: `submitted` is valid for N bytes, and the endpoint
                // registers are only touched inside this critical section.
                unsafe {
                    USBFS_Endp_DataUp(cs, self.endpoint, self.submitted.as_mut_ptr(), N as u16, DEF_UEP_CPY_LOAD);
                }
            }
        });
    }
}

// The C startup code calls SystemInit() before main().
#[qingke_rt::entry]
fn entry() -> ! {
    unsafe {
        SystemInit();
        main()
    }
}

unsafe fn main() -> ! {
    NVIC_PriorityGroupConfig(NVIC_PriorityGroup_1);
    SystemCoreClockUpdate();
    Delay_Init();
    USART_Printf_Init(115200);
    printf!("SystemClk:{}\r\n", system_core_clock());
    printf!("ChipID:{:08x}\r\n", DBGMCU_GetCHIPID());

    /* Initialize GPIO for keyboard scan */
    KB_Scan_Init();
    KB_Sleep_Wakeup_Cfg();
    printf!("KB Scan Init OK!\r\n");

    /* Initialize timer for Keyboard and mouse scan timing */
    TIM3_Init(47999, 0);
    printf!("TIM3 Init OK!\r\n");

    /* Usb Init */
    USBFS_RCC_Init();
    USBFS_Device_Init(ENABLE, PWR_VDD_SupplyVoltage());
    USB_Sleep_Wakeup_CFG();
    let mut kb = ReportSender::new(DEF_UEP1, ReportPolicy::OnChange);
    let mut mouse = ReportSender::new(DEF_UEP2, ReportPolicy::RepeatNonzero);
    let mut consumer = ReportSender::new(DEF_UEP3, ReportPolicy::OnChange);
    loop {
        if USBFS_DevEnumStatus.load(Ordering::Relaxed) != 0 {
            kb.poll(|p| &mut p.keyboard);
            mouse.poll(|p| &mut p.mouse);
            consumer.poll(|p| &mut p.consumer);

            /* Handle keyboard lighting */
            KB_LED_Handle();
        }
    }
}
