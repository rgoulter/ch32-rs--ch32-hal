//! ch32x035_usbfs_device.c / .h: USBFS device driver and interrupt handler.
//! USBFSD->X register accesses go through the PAC (`pac::usb::Usbd` over the
//! USBFS base). The PAC models UEPn_TX_LEN / UEPn_CTRL_H as 8-bit registers
//! while the C struct has them as 16-bit; DataUp keeps the C 16-bit pointer
//! casts, the rest use the PAC's 8-bit accessors.
#![allow(non_snake_case, non_upper_case_globals, dead_code)]

use core::cell::Cell;
use core::ptr::{copy_nonoverlapping, read_volatile, write_volatile};
use core::sync::atomic::{AtomicU8, Ordering};

use critical_section::{CriticalSection, Mutex};

use ch32_hal::pac;
use ch32_hal::pac::usb::vals::{EpRxResponse, EpTxResponse};
use ch32_hal::pac::usb::regs::{UepDma, UepMod, UsbBaseCtrl, UsbDevAd, UsbIntFg};
use ch32_hal::pac::usb::Usbd;
use ch32_hal::pac::{AFIO, GPIOC, USBFS};

use crate::isr_cell::{DmaBuf, IsrOwned};
use crate::sdk::*;
use crate::usb_desc::*;
use crate::usbd_composite_km::{KB_LED_Cur_Status, MCU_Sleep_Wakeup_Operate};

/* Macro Definition */
pub const DEF_UEP_IN: u8 = 0x80;
pub const DEF_UEP_OUT: u8 = 0x00;
pub const DEF_UEP_BUSY: u8 = 0x01;
pub const DEF_UEP_FREE: u8 = 0x00;
pub const DEF_UEP_NUM: usize = 0x08;
pub const DEF_UEP0: u8 = 0x00;
pub const DEF_UEP1: u8 = 0x01;
pub const DEF_UEP2: u8 = 0x02;
pub const DEF_UEP3: u8 = 0x03;
pub const DEF_UEP4: u8 = 0x04;
pub const DEF_UEP5: u8 = 0x05;
pub const DEF_UEP6: u8 = 0x06;
pub const DEF_UEP7: u8 = 0x07;

pub const USBFSD_UEP_RX_EN: u8 = 0x08;
pub const USBFSD_UEP_TX_EN: u8 = 0x04;
pub const USBFSD_UEP_BUF_MOD: u8 = 0x01;
pub const DEF_UEP_DMA_LOAD: u8 = 0;
pub const DEF_UEP_CPY_LOAD: u8 = 1;

/* ch32x035_usb.h USBFS bits */
const USBFS_UDA_GP_BIT: u8 = 0x80;
const USBFS_UIS_TOG_OK: u8 = 0x40;
const USBFS_UIS_TOKEN_MASK: u8 = 0x30;
const USBFS_UIS_TOKEN_OUT: u8 = 0x00;
const USBFS_UIS_TOKEN_SOF: u8 = 0x10;
const USBFS_UIS_TOKEN_IN: u8 = 0x20;
const USBFS_UIS_TOKEN_SETUP: u8 = 0x30;
const USBFS_UIS_ENDP_MASK: u8 = 0x0F;
const USBFS_UEP1_TX_EN: u8 = 0x40;
const USBFS_UEP2_TX_EN: u8 = 0x04;
const USBFS_UEP3_TX_EN: u8 = 0x40;
const USBFS_UEP_T_TOG: u8 = 1 << 6;
const USBFS_UEP_T_RES_MASK: u8 = 3 << 0;
const USBFS_UEP_T_RES_ACK: u8 = 0 << 1;

/* Variable Definition */
// Only the USBFS handler touches these three.
static USBFS_DevConfig: AtomicU8 = AtomicU8::new(0);
static USBFS_DevAddr: AtomicU8 = AtomicU8::new(0);
static USBFS_DevSleepStatus: AtomicU8 = AtomicU8::new(0);
// Set by the USBFS handler, polled by the foreground.
pub static USBFS_DevEnumStatus: AtomicU8 = AtomicU8::new(0);

// USBFS_IRQHandler exclusively owns these per-interface settings.
static HID_SETTINGS: IsrOwned<HidSettings> = IsrOwned::new(HidSettings::new());

// Endpoint buffers: addresses are loaded into the USBFS DMA registers, and the
// hardware writes the contents.
pub static USBFS_EP0_Buf: DmaBuf<DEF_USBD_UEP0_SIZE> = DmaBuf::new();
pub static USBFS_EP1_Buf: DmaBuf<DEF_USB_EP1_FS_SIZE> = DmaBuf::new();
pub static USBFS_EP2_Buf: DmaBuf<DEF_USB_EP2_FS_SIZE> = DmaBuf::new();
pub static USBFS_EP3_Buf: DmaBuf<DEF_USB_EP3_FS_SIZE> = DmaBuf::new();

use crate::transfer::InState;
// Shared by the foreground and the USBFS handler; accessed in critical sections.
static IN_STATE: Mutex<[Cell<InState>; DEF_UEP_NUM]> = {
    const IDLE: Cell<InState> = Cell::new(InState::Idle);
    Mutex::new([IDLE; DEF_UEP_NUM])
};

pub fn in_state(cs: CriticalSection, ep: u8) -> InState {
    IN_STATE.borrow(cs)[ep as usize].get()
}

pub fn set_in_state(cs: CriticalSection, ep: u8, state: InState) {
    IN_STATE.borrow(cs)[ep as usize].set(state);
}

/* USBFSD-> accessors */
unsafe fn usbfsd() -> Usbd {
    Usbd::from_ptr(USBFS.as_ptr())
}

/// A device endpoint number.
#[derive(Clone, Copy)]
struct Endpoint(u8);

impl Endpoint {
    const EP0: Endpoint = Endpoint(DEF_UEP0);

    /// The IN endpoint with this address (0x81..0x83), if the device has it.
    fn from_in_address(addr: u8) -> Option<Endpoint> {
        match addr {
            EP1_IN => Some(Endpoint(DEF_UEP1)),
            EP2_IN => Some(Endpoint(DEF_UEP2)),
            EP3_IN => Some(Endpoint(DEF_UEP3)),
            _ => None,
        }
    }

    /// UEPn_TX_LEN is 16-bit in hardware but 8-bit in the PAC, so write it
    /// directly as 16 bits.
    unsafe fn set_tx_len(self, len: u16) {
        write_volatile(usbfsd().as_ptr().cast::<u8>().add(0x20 + self.0 as usize * 4).cast::<u16>(), len);
    }

    unsafe fn clear_halt(self) {
        usbfsd().uep01234_ctrl(self.0 as usize).write(|w| w.set_t_res(EpTxResponse::NAK));
    }

    unsafe fn halt(self) {
        usbfsd().uep01234_ctrl(self.0 as usize).modify(|w| w.set_t_res(EpTxResponse::STALL));
    }

    unsafe fn is_halted(self) -> bool {
        usbfsd().uep01234_ctrl(self.0 as usize).read().t_res() == EpTxResponse::STALL
    }
}

/* Interrupt Service Routine: wired to the PAC `USBFS` vector in main.rs */

/*********************************************************************
 * @fn      USBFS_RCC_Init
 */
pub unsafe fn USBFS_RCC_Init() {
    RCC_APB2PeriphClockCmd(RCC_APB2Periph_AFIO, ENABLE);
    RCC_AHBPeriphClockCmd(RCC_AHBPeriph_USBFS, ENABLE);
}

/*********************************************************************
 * @fn      USBFS_Device_Endp_Init
 */
pub unsafe fn USBFS_Device_Endp_Init() {
    let d = usbfsd();
    d.uep4_1_mod().write_value(UepMod(USBFS_UEP1_TX_EN));
    d.uep2_3_mod().write_value(UepMod(USBFS_UEP2_TX_EN | USBFS_UEP3_TX_EN));

    d.uep0123_dma(0).write_value(UepDma(USBFS_EP0_Buf.as_mut_ptr() as usize as u32));
    d.uep0123_dma(1).write_value(UepDma(USBFS_EP1_Buf.as_mut_ptr() as usize as u32));
    d.uep0123_dma(2).write_value(UepDma(USBFS_EP2_Buf.as_mut_ptr() as usize as u32));
    d.uep0123_dma(3).write_value(UepDma(USBFS_EP3_Buf.as_mut_ptr() as usize as u32));

    d.uep01234_ctrl(0).write(|w| {
        w.set_r_res(EpRxResponse::ACK);
        w.set_t_res(EpTxResponse::NAK);
    });
    d.uep01234_ctrl(1).write(|w| w.set_t_res(EpTxResponse::NAK));
    d.uep01234_ctrl(2).write(|w| w.set_t_res(EpTxResponse::NAK));
    d.uep01234_ctrl(3).write(|w| w.set_t_res(EpTxResponse::NAK));

    /* Clear End-points Busy Status */
    critical_section::with(|cs| {
        for ep in 0..DEF_UEP_NUM as u8 {
            set_in_state(cs, ep, InState::Reset);
        }
    });
}

/*********************************************************************
 * @fn      GPIO_USB_INIT
 */
pub unsafe fn GPIO_USB_INIT() {
    RCC_APB2PeriphClockCmd(RCC_APB2Periph_GPIOC, ENABLE);

    GPIO_Init_GPIOC(&GPIO_InitTypeDef {
        GPIO_Pin: GPIO_Pin_16,
        GPIO_Speed: 0,
        GPIO_Mode: GPIO_Mode_IN_FLOATING,
    });

    GPIO_Init_GPIOC(&GPIO_InitTypeDef {
        GPIO_Pin: GPIO_Pin_17,
        GPIO_Speed: 0,
        GPIO_Mode: GPIO_Mode_IPU,
    });
}

/*********************************************************************
 * @fn      USBFS_Device_Init
 */
pub unsafe fn USBFS_Device_Init(sta: FunctionalState, VDD_Voltage: PWR_VDD) {
    let d = usbfsd();
    if sta {
        GPIO_USB_INIT();

        if VDD_Voltage == PWR_VDD_5V {
            AFIO.ctlr().modify(|w| {
                w.set_udp_pue(2);
                w.set_udm_pue(0);
                w.set_usb_phy_v33(false);
                w.set_usb_ioen(true);
            });
        } else {
            AFIO.ctlr().modify(|w| {
                w.set_udp_pue(3);
                w.set_udm_pue(0);
                w.set_usb_phy_v33(true);
                w.set_usb_ioen(true);
            });
        }

        d.ctrl().write_value(UsbBaseCtrl(0x00));
        USBFS_Device_Endp_Init();

        d.dev_ad().write_value(UsbDevAd(0x00));
        d.ctrl().write(|w| {
            w.set_dev_pu_en(true);
            w.set_int_busy(true);
            w.set_dma_en(true);
        });
        d.int_fg().write_value(UsbIntFg(0xff));
        d.udev_ctrl().write(|w| {
            w.set_pd_dis(true);
            w.set_port_en(true);
        });
        d.int_en().write(|w| {
            w.set_suspend(true);
            w.set_bus_rst(true);
            w.set_transfer(true);
        });

        NVIC_EnableIRQ(USBFS_IRQn);
    } else {
        AFIO.ctlr().modify(|w| {
            w.set_udp_pue(0);
            w.set_udm_pue(0);
            w.set_usb_ioen(false);
        });
        d.ctrl().write(|w| {
            w.set_reset_sie(true);
            w.set_clr_all(true);
        });
        Delay_Us(10);
        d.ctrl().write_value(UsbBaseCtrl(0x00));
        NVIC_DisableIRQ(USBFS_IRQn);
    }
}

/*********************************************************************
 * @fn      USBFS_Endp_DataUp
 */
/// Must run inside a critical section so that the IN state and the endpoint
/// registers change together; the caller supplies the token.
pub unsafe fn USBFS_Endp_DataUp(cs: CriticalSection, endp: u8, pbuf: *mut u8, len: u16, mod_: u8) -> u8 {
    let mut endp_mode: u8;
    let mut buf_load_offset: u8;
    let mut uep_tx_len: *mut u16 = core::ptr::null_mut();
    let mut uep_ctrl: *mut u16 = core::ptr::null_mut();
    let mut uep_dma: *mut u8 = core::ptr::null_mut();
    let d = usbfsd();
    let base = d.as_ptr().cast::<u8>();

    match endp {
        1 => {
            uep_tx_len = base.add(0x24).cast();
            uep_ctrl = base.add(0x26).cast();
            uep_dma = base.add(0x14);
        }
        2 => {
            uep_tx_len = base.add(0x28).cast();
            uep_ctrl = base.add(0x2A).cast();
            uep_dma = base.add(0x18);
        }
        3 => {
            uep_tx_len = base.add(0x2C).cast();
            uep_ctrl = base.add(0x2E).cast();
            uep_dma = base.add(0x1C);
        }
        4 => {
            uep_tx_len = base.add(0x30).cast();
            uep_ctrl = base.add(0x32).cast();
            uep_dma = base.add(0x10); // UEP0_DMA, as in the C source
        }
        5 => {
            uep_tx_len = base.add(0x64).cast();
            uep_ctrl = base.add(0x66).cast();
            uep_dma = base.add(0x54);
        }
        6 => {
            uep_tx_len = base.add(0x68).cast();
            uep_ctrl = base.add(0x6A).cast();
            uep_dma = base.add(0x58);
        }
        7 => {
            uep_tx_len = base.add(0x6C).cast();
            uep_ctrl = base.add(0x6E).cast();
            uep_dma = base.add(0x5C);
        }
        _ => {}
    }

    /* DMA config, endp_ctrl config, endp_len config */
    if (endp >= DEF_UEP1) && (endp <= DEF_UEP7) {
        if matches!(in_state(cs, endp), InState::Idle | InState::Reset) {
            if (endp == DEF_UEP1) || (endp == DEF_UEP4) {
                /* endp1/endp4 */
                endp_mode = d.uep4_1_mod().read().0;
                if endp == DEF_UEP1 {
                    endp_mode = endp_mode >> 4;
                }
            } else if (endp == DEF_UEP2) || (endp == DEF_UEP3) {
                /* endp2/endp3 */
                endp_mode = d.uep2_3_mod().read().0;
                if endp == DEF_UEP3 {
                    endp_mode = endp_mode >> 4;
                }
            } else {
                /* endp5/endp6/endp7 */
                endp_mode = d.uep567_mod().read().0;
                if endp == DEF_UEP5 {
                    endp_mode = endp_mode << 2;
                } else if endp == DEF_UEP7 {
                    endp_mode = endp_mode >> 2;
                }
                endp_mode &= 0xfe;
            }

            if endp_mode & USBFSD_UEP_TX_EN != 0 {
                if endp_mode & USBFSD_UEP_RX_EN != 0 {
                    if endp_mode & USBFSD_UEP_BUF_MOD != 0 {
                        if read_volatile(uep_ctrl) & USBFS_UEP_T_TOG as u16 != 0 {
                            buf_load_offset = 192;
                        } else {
                            buf_load_offset = 128;
                        }
                    } else {
                        buf_load_offset = 64;
                    }
                } else {
                    if endp_mode & USBFSD_UEP_BUF_MOD != 0 {
                        /* double tx buffer */
                        if read_volatile(uep_ctrl) & USBFS_UEP_T_TOG as u16 != 0 {
                            buf_load_offset = 64;
                        } else {
                            buf_load_offset = 0;
                        }
                    } else {
                        buf_load_offset = 0;
                    }
                }

                if endp == DEF_UEP4 {
                    buf_load_offset += 64;
                }

                if buf_load_offset == 0 {
                    if mod_ == DEF_UEP_DMA_LOAD {
                        /* DMA mode: the C stores through a uint8_t * */
                        write_volatile(uep_dma, (pbuf as usize as u32 as u16) as u8);
                    } else {
                        /* copy mode */
                        copy_nonoverlapping(
                            pbuf,
                            (read_volatile(uep_dma.cast::<u32>()) as usize + 0x2000_0000) as *mut u8,
                            len as usize,
                        );
                    }
                } else {
                    copy_nonoverlapping(
                        pbuf,
                        ((read_volatile(uep_dma.cast::<u32>()) as usize + 0x2000_0000) as *mut u8)
                            .add(buf_load_offset as usize),
                        len as usize,
                    );
                }

                /* tx length */
                write_volatile(uep_tx_len, len);
                /* response ack */
                write_volatile(
                    uep_ctrl,
                    (read_volatile(uep_ctrl) & !(USBFS_UEP_T_RES_MASK as u16))
                        | USBFS_UEP_T_RES_ACK as u16,
                );
                /* Set end-point busy */
                set_in_state(cs, endp, InState::Armed);
            } else {
                return 1;
            }
        } else {
            return 1;
        }
    } else {
        return 1;
    }
    0
}

unsafe fn ep_in_complete(ep: u8) {
    let n = ep as usize;
    let d = usbfsd();
    d.uep01234_ctrl(n).modify(|w| w.set_t_res(EpTxResponse::NAK));
    d.uep01234_ctrl(n).modify(|w| w.set_t_tog(!w.t_tog()));
    critical_section::with(|cs| set_in_state(cs, ep, in_state(cs, ep).after_in()));
}

const TOKEN_IN_EP0: u8 = USBFS_UIS_TOKEN_IN | DEF_UEP0;
const TOKEN_IN_EP1: u8 = USBFS_UIS_TOKEN_IN | DEF_UEP1;
const TOKEN_IN_EP2: u8 = USBFS_UIS_TOKEN_IN | DEF_UEP2;
const TOKEN_IN_EP3: u8 = USBFS_UIS_TOKEN_IN | DEF_UEP3;
const TOKEN_OUT_EP0: u8 = USBFS_UIS_TOKEN_OUT | DEF_UEP0;
const EP1_IN: u8 = DEF_UEP_IN | DEF_UEP1;
const EP2_IN: u8 = DEF_UEP_IN | DEF_UEP2;
const EP3_IN: u8 = DEF_UEP_IN | DEF_UEP3;

/*********************************************************************
 * @fn      USBFS_IRQHandler
 */
pub unsafe fn USBFS_IRQHandler() {
    // Only this interrupt handler accesses EP0 progress across tokens.
    static EP0: IsrOwned<ControlTransfer> =
        IsrOwned::new(ControlTransfer::new(SetupRequest::decode([0; 8])));
    // SAFETY: EP0 is only used here, and the USBFS handler does not re-enter.
    let control = EP0.get_mut();
    let d = usbfsd();
    let intflag: UsbIntFg;
    let intst: u8;
    let mut errflag: u8;
    let mut len: u16;

    intflag = d.int_fg().read();
    intst = d.int_st().read().0;

    if intflag.transfer() {
        match intst & USBFS_UIS_TOKEN_MASK {
            /* data-in stage processing */
            USBFS_UIS_TOKEN_IN => match intst & (USBFS_UIS_TOKEN_MASK | USBFS_UIS_ENDP_MASK) {
                /* end-point 0 data in interrupt */
                TOKEN_IN_EP0 => {
                    if control.finished() {
                        d.uep01234_ctrl(0).write(|w| {
                            w.set_r_tog(true);
                            w.set_r_res(EpRxResponse::ACK);
                        });
                    }

                    if (control.request.request_type & USB_REQ_TYP_MASK)
                        != USB_REQ_TYP_STANDARD
                    {
                        /* Non-standard request endpoint 0 Data upload */
                    } else {
                        match control.request.code {
                            USB_GET_DESCRIPTOR => {
                                let packet = control.stage_descriptor();
                                USBFS_EP0_Buf.copy_from(packet);
                                len = control.advance_in(packet.len() as u16);
                                Endpoint::EP0.set_tx_len(len);
                                d.uep01234_ctrl(0).modify(|w| w.set_t_tog(!w.t_tog()));
                            }
                            USB_SET_ADDRESS => {
                                d.dev_ad().write_value(UsbDevAd(
                                    (d.dev_ad().read().0 & USBFS_UDA_GP_BIT)
                                        | USBFS_DevAddr.load(Ordering::Relaxed),
                                ));
                            }
                            _ => {}
                        }
                    }
                }
                /* end-point 1 data in interrupt */
                TOKEN_IN_EP1 => ep_in_complete(DEF_UEP1),
                /* end-point 2 data in interrupt */
                TOKEN_IN_EP2 => ep_in_complete(DEF_UEP2),
                /* end-point 3 data in interrupt */
                TOKEN_IN_EP3 => ep_in_complete(DEF_UEP3),
                _ => {}
            },
            /* data-out stage processing */
            USBFS_UIS_TOKEN_OUT => match intst & (USBFS_UIS_TOKEN_MASK | USBFS_UIS_ENDP_MASK) {
                /* end-point 0 data out interrupt */
                TOKEN_OUT_EP0 => {
                    if intst & USBFS_UIS_TOG_OK != 0 {
                        let req_type = control.request.request_type;
                        if (req_type & USB_REQ_TYP_MASK) != USB_REQ_TYP_STANDARD {
                            if (req_type & USB_REQ_TYP_MASK) == USB_REQ_TYP_CLASS {
                                match control.request.code {
                                    HID_SET_REPORT => {
                                        KB_LED_Cur_Status.store(USBFS_EP0_Buf.read_byte(0), Ordering::Relaxed);
                                        control.limit(0);
                                    }
                                    _ => {}
                                }
                            }
                        } else {
                            /* Standard request end-point 0 Data download */
                            /* Add your code here */
                        }
                    }

                    if control.finished() {
                        Endpoint::EP0.set_tx_len(0);
                        d.uep01234_ctrl(0).write(|w| {
                            w.set_t_tog(true);
                            w.set_t_res(EpTxResponse::ACK);
                        });
                    }
                }
                _ => {}
            },
            /* Setup stage processing */
            USBFS_UIS_TOKEN_SETUP => {
                d.uep01234_ctrl(0).write(|w| {
                    w.set_t_tog(true);
                    w.set_t_res(EpTxResponse::NAK);
                    w.set_r_tog(true);
                    w.set_r_res(EpRxResponse::NAK);
                });

                /* Store All Setup Values */
                // The SETUP token supplies eight bytes in the aligned EP0 DMA buffer.
                let request = SetupRequest::decode(USBFS_EP0_Buf.read_setup());
                *control = ControlTransfer::new(request);
                len = 0;
                errflag = 0;

                let SetupRequest { request_type: req_type, code: req_code, value: req_value, index: req_index, .. } = request;
                if (req_type & USB_REQ_TYP_MASK) != USB_REQ_TYP_STANDARD {
                    if (req_type & USB_REQ_TYP_MASK) == USB_REQ_TYP_CLASS {
                        /* Class Request */
                        // SAFETY: HID_SETTINGS is only used here, in the non-reentrant USBFS handler.
                        match HID_SETTINGS.get_mut().handle(request) {
                            HidReply::Status => {}
                            HidReply::Byte(byte) => {
                                USBFS_EP0_Buf.write_byte(0, byte);
                                len = 1;
                            }
                            HidReply::Stall => errflag = 0xFF,
                        }
                    }
                } else {
                    /* usb standard request processing */
                    match req_code {
                        /* get device/configuration/string/report/... descriptors */
                        USB_GET_DESCRIPTOR => {
                            if let Some(bytes) = descriptor(req_value, req_index) {
                                control.select_descriptor(bytes);
                                let packet = control.stage_descriptor();
                                len = packet.len() as u16;
                                USBFS_EP0_Buf.copy_from(packet);
                            } else {
                                errflag = 0xFF;
                                control.limit(0);
                            }
                        }
                        /* Set usb address */
                        USB_SET_ADDRESS => {
                            USBFS_DevAddr.store((req_value & 0xFF) as u8, Ordering::Relaxed);
                        }
                        /* Get usb configuration now set */
                        USB_GET_CONFIGURATION => {
                            USBFS_EP0_Buf.write_byte(0, USBFS_DevConfig.load(Ordering::Relaxed));
                            control.limit(1);
                        }
                        /* Set usb configuration to use */
                        USB_SET_CONFIGURATION => {
                            USBFS_DevConfig.store((req_value & 0xFF) as u8, Ordering::Relaxed);
                            USBFS_DevEnumStatus.store(0x01, Ordering::Relaxed);
                        }
                        /* Clear or disable one usb feature */
                        USB_CLEAR_FEATURE => {
                            if (req_type & USB_REQ_RECIP_MASK) == USB_REQ_RECIP_DEVICE {
                                /* clear one device feature */
                                if (req_value & 0xFF) as u8 == USB_REQ_FEAT_REMOTE_WAKEUP {
                                    /* clear usb sleep status, device not prepare to sleep */
                                    USBFS_DevSleepStatus.store(
                                        USBFS_DevSleepStatus.load(Ordering::Relaxed) & !0x01,
                                        Ordering::Relaxed,
                                    );
                                } else {
                                    errflag = 0xFF;
                                }
                            } else if (req_type & USB_REQ_RECIP_MASK) == USB_REQ_RECIP_ENDP {
                                if (req_value & 0xFF) as u8 == USB_REQ_FEAT_ENDP_HALT {
                                    /* Clear End-point Feature */
                                    match Endpoint::from_in_address((req_index & 0xFF) as u8) {
                                        Some(ep) => ep.clear_halt(),
                                        None => {
                                            errflag = 0xFF;
                                        }
                                    }
                                } else {
                                    errflag = 0xFF;
                                }
                            } else {
                                errflag = 0xFF;
                            }
                        }
                        /* set or enable one usb feature */
                        USB_SET_FEATURE => {
                            if (req_type & USB_REQ_RECIP_MASK) == USB_REQ_RECIP_DEVICE {
                                /* Set Device Feature */
                                if (req_value & 0xFF) as u8 == USB_REQ_FEAT_REMOTE_WAKEUP {
                                    if MyCfgDescr[7] & 0x20 != 0 {
                                        /* Set Wake-up flag, device prepare to sleep */
                                        USBFS_DevSleepStatus.store(
                                            USBFS_DevSleepStatus.load(Ordering::Relaxed) | 0x01,
                                            Ordering::Relaxed,
                                        );
                                    } else {
                                        errflag = 0xFF;
                                    }
                                } else {
                                    errflag = 0xFF;
                                }
                            } else if (req_type & USB_REQ_RECIP_MASK) == USB_REQ_RECIP_ENDP {
                                /* Set Endpoint Feature */
                                if (req_value & 0xFF) as u8 == USB_REQ_FEAT_ENDP_HALT {
                                    match Endpoint::from_in_address((req_index & 0xFF) as u8) {
                                        Some(ep) => ep.halt(),
                                        None => {
                                            errflag = 0xFF;
                                        }
                                    }
                                } else {
                                    errflag = 0xFF;
                                }
                            } else {
                                errflag = 0xFF;
                            }
                        }
                        /* This request allows the host to select another setting for the
                         * specified interface  */
                        USB_GET_INTERFACE => {
                            USBFS_EP0_Buf.write_byte(0, 0x00);
                            control.limit(1);
                        }
                        USB_SET_INTERFACE => {}
                        /* host get status of specified device/interface/end-points */
                        USB_GET_STATUS => {
                            USBFS_EP0_Buf.write_byte(0, 0x00);
                            USBFS_EP0_Buf.write_byte(1, 0x00);

                            if (req_type & USB_REQ_RECIP_MASK) == USB_REQ_RECIP_DEVICE {
                                if USBFS_DevSleepStatus.load(Ordering::Relaxed) & 0x01 != 0 {
                                    USBFS_EP0_Buf.write_byte(0, 0x02);
                                } else {
                                    USBFS_EP0_Buf.write_byte(0, 0x00);
                                }
                            } else if (req_type & USB_REQ_RECIP_MASK) == USB_REQ_RECIP_ENDP {
                                match Endpoint::from_in_address((req_index & 0xFF) as u8) {
                                    Some(ep) => {
                                        if ep.is_halted() {
                                            USBFS_EP0_Buf.write_byte(0, 0x01);
                                        }
                                    }
                                    None => {
                                        errflag = 0xFF;
                                    }
                                }
                            } else {
                                errflag = 0xFF;
                            }

                            control.limit(2);
                        }
                        _ => {
                            errflag = 0xFF;
                        }
                    }
                }

                /* errflag = 0xFF means a request not support or some errors occurred,
                 * else correct */
                if errflag == 0xFF {
                    /* if one request not support, return stall */
                    d.uep01234_ctrl(0).write(|w| {
                        w.set_t_tog(true);
                        w.set_t_res(EpTxResponse::STALL);
                        w.set_r_tog(true);
                        w.set_r_res(EpRxResponse::STALL);
                    });
                } else {
                    /* end-point 0 data Tx/Rx */
                    if control.request.request_type & DEF_UEP_IN != 0 {
                        len = control.advance_in(DEF_USBD_UEP0_SIZE as u16);
                        Endpoint::EP0.set_tx_len(len);
                        d.uep01234_ctrl(0).write(|w| {
                            w.set_t_tog(true);
                            w.set_t_res(EpTxResponse::ACK);
                        });
                    } else {
                        if control.finished() {
                            Endpoint::EP0.set_tx_len(0);
                            d.uep01234_ctrl(0).write(|w| {
                                w.set_t_tog(true);
                                w.set_t_res(EpTxResponse::ACK);
                            });
                        } else {
                            d.uep01234_ctrl(0).write(|w| {
                                w.set_r_tog(true);
                                w.set_r_res(EpRxResponse::ACK);
                            });
                        }
                    }
                }
            }
            /* Sof pack processing */
            USBFS_UIS_TOKEN_SOF => {}
            _ => {}
        }

        d.int_fg().write(|w| w.set_transfer(true));
    } else if intflag.bus_rst() {
        /* usb reset interrupt processing */
        USBFS_DevConfig.store(0, Ordering::Relaxed);
        USBFS_DevAddr.store(0, Ordering::Relaxed);
        USBFS_DevSleepStatus.store(0, Ordering::Relaxed);
        USBFS_DevEnumStatus.store(0, Ordering::Relaxed);

        d.dev_ad().write_value(UsbDevAd(0));
        USBFS_Device_Endp_Init();
        d.int_fg().write(|w| w.set_bus_rst(true));
    } else if intflag.suspend() {
        d.int_fg().write(|w| w.set_suspend(true));

        /* usb suspend interrupt processing */
        if d.mis_st().read().suspend() {
            USBFS_DevSleepStatus.store(
                USBFS_DevSleepStatus.load(Ordering::Relaxed) | 0x02,
                Ordering::Relaxed,
            );
            if USBFS_DevSleepStatus.load(Ordering::Relaxed) == 0x03 {
                /* Handling usb sleep here */
                MCU_Sleep_Wakeup_Operate();
            }
        } else {
            USBFS_DevSleepStatus.store(
                USBFS_DevSleepStatus.load(Ordering::Relaxed) & !0x02,
                Ordering::Relaxed,
            );
        }
    } else {
        /* other interrupts */
        d.int_fg().write_value(intflag);
    }
}

/*********************************************************************
 * @fn      USBFS_Send_Resume
 */
pub unsafe fn USBFS_Send_Resume() {
    use pac::gpio::regs::{Bsxr, Cfgxr};

    if PWR_VDD_SupplyVoltage() == PWR_VDD_5V {
        GPIOC.bsxr().write_value(Bsxr(0x0002_0001));
        GPIOC.cfgxr().write_value(Cfgxr((GPIOC.cfgxr().read().0 & !0x0000_00FF) | 0x0000_0088));
        AFIO.ctlr().modify(|w| {
            w.set_udp_pue(w.udp_pue() & 1);
            w.set_udm_pue(w.udm_pue() | 2);
        });
        Delay_Ms(8);
        AFIO.ctlr().modify(|w| {
            w.set_udm_pue(w.udm_pue() & 1);
            w.set_udp_pue(w.udp_pue() | 2);
        });
        GPIOC.cfgxr().write_value(Cfgxr((GPIOC.cfgxr().read().0 & !0x0000_00FF) | 0x0000_0084));
        GPIOC.bsxr().write_value(Bsxr(0x0001_0002));
    } else {
        GPIOC.bsxr().write_value(Bsxr(0x0002_0001));
        GPIOC.cfgxr().write_value(Cfgxr((GPIOC.cfgxr().read().0 & !0x0000_00FF) | 0x0000_0088));
        AFIO.ctlr().modify(|w| {
            w.set_udp_pue(0);
            w.set_udm_pue(3);
        });
        Delay_Ms(8);
        AFIO.ctlr().modify(|w| {
            w.set_udm_pue(0);
            w.set_udp_pue(3);
        });
        GPIOC.cfgxr().write_value(Cfgxr((GPIOC.cfgxr().read().0 & !0x0000_00FF) | 0x0000_0084));
        GPIOC.bsxr().write_value(Bsxr(0x0001_0002));
    }
}
