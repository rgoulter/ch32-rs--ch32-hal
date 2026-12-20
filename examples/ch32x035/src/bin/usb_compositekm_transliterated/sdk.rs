//! Stand-ins for the WCH SDK helpers (ch32x035_rcc.c, _gpio.c, _exti.c, _tim.c,
//! _misc.c, _pwr.c, debug.c, core_riscv.h) that the C app calls.
//! Each is a direct transliteration over the PAC (ch32_hal::pac), except where
//! noted. PWR is not described by the PAC, so it uses raw register addresses.
#![allow(non_snake_case, non_upper_case_globals, non_camel_case_types, dead_code)]

use core::fmt::Write;
use core::sync::atomic::{AtomicU16, AtomicU32, AtomicU8, Ordering};
use core::ptr::{read_volatile, write_volatile};

use ch32_hal::pac;
use ch32_hal::pac::{AFIO, EXTI, FLASH, GPIOA, GPIOB, GPIOC, PFIC, RCC, SYSTICK, TIM3, USART1};

use crate::system_ch32x035::system_core_clock;

pub const ENABLE: bool = true;
pub const DISABLE: bool = false;
pub type FunctionalState = bool;

/* Interrupt numbers (ch32x035.h) */
pub const TIM3_IRQn: u32 = 54;
pub const USBFS_IRQn: u32 = 45;

/* RCC peripheral masks */
pub const RCC_AHBPeriph_USBFS: u32 = 0x0000_1000;
pub const RCC_APB2Periph_AFIO: u32 = 0x0000_0001;
pub const RCC_APB2Periph_GPIOA: u32 = 0x0000_0004;
pub const RCC_APB2Periph_GPIOB: u32 = 0x0000_0008;
pub const RCC_APB2Periph_GPIOC: u32 = 0x0000_0010;
pub const RCC_APB2Periph_USART1: u32 = 0x0000_4000;
pub const RCC_APB1Periph_TIM3: u32 = 0x0000_0002;
pub const RCC_APB1Periph_PWR: u32 = 0x1000_0000;

/* EXTI */
pub const EXTI_Line0: u32 = 1 << 0;
pub const EXTI_Line1: u32 = 1 << 1;
pub const EXTI_Line3: u32 = 1 << 3;
pub const EXTI_Line4: u32 = 1 << 4;
pub const EXTI_Line5: u32 = 1 << 5;
pub const EXTI_Line6: u32 = 1 << 6;
pub const EXTI_Line7: u32 = 1 << 7;
pub const EXTI_Line11: u32 = 1 << 11;
pub const EXTI_Line28: u32 = 1 << 28;
pub const EXTI_Mode_Event: u32 = 0x04;
pub const EXTI_Trigger_Rising: u32 = 0x08;
pub const EXTI_Trigger_Falling: u32 = 0x0C;
pub const EXTI_Trigger_Rising_Falling: u32 = 0x10;
pub const EXTI_INTENR_MR0: u32 = 1 << 0;
pub const EXTI_INTENR_MR1: u32 = 1 << 1;
pub const EXTI_INTENR_MR3: u32 = 1 << 3;
pub const EXTI_INTENR_MR11: u32 = 1 << 11;
pub const GPIO_PortSourceGPIOB: u8 = 0x01;
pub const GPIO_PinSource0: u16 = 0;
pub const GPIO_PinSource1: u16 = 1;
pub const GPIO_PinSource3: u16 = 3;
pub const GPIO_PinSource11: u16 = 11;

/* GPIO */
pub const GPIO_Pin_16: u32 = 0x0001_0000;
pub const GPIO_Pin_17: u32 = 0x0002_0000;
pub const GPIO_Mode_IN_FLOATING: u32 = 0x04;
pub const GPIO_Mode_IPD: u32 = 0x28;
pub const GPIO_Mode_IPU: u32 = 0x48;
pub const GPIO_Mode_Out_PP: u32 = 0x10;
pub const GPIO_Mode_AF_PP: u32 = 0x18;
pub const GPIO_Speed_50MHz: u32 = 3;
pub const Bit_RESET: u8 = 0;

/* TIM */
pub const TIM_IT_Update: u16 = 0x0001;
pub const TIM_CKD_DIV1: u16 = 0x0000;
pub const TIM_CounterMode_Up: u16 = 0x0000;
const TIM_CTLR1_CKD: u16 = 0x0300;
const TIM_PSCReloadMode_Immediate: u16 = 0x0001;

/* PWR */
#[derive(Copy, Clone, PartialEq, Eq)]
pub enum PWR_VDD {
    PWR_VDD_3V3 = 0,
    PWR_VDD_5V = 1,
}
pub use PWR_VDD::*;
const PWR_BASE: usize = 0x4000_7000;
const PWR_PVDLevel_0: u32 = 0x0000_0000;
const PWR_PVDLevel_3: u32 = 0x0000_0060;
const PWR_FLAG_PVDO: u32 = 0x0000_0004;
const CTLR_DS_MASK: u32 = 0xFFFF_FFFD;
const CTLR_PLS_MASK: u32 = 0xFFFF_FF9F;
pub const PWR_STOPEntry_WFE: u8 = 0x02;

pub struct TIM_TimeBaseInitTypeDef {
    pub TIM_Prescaler: u16,
    pub TIM_CounterMode: u16,
    pub TIM_Period: u16,
    pub TIM_ClockDivision: u16,
}

pub struct NVIC_InitTypeDef {
    pub NVIC_IRQChannel: u32,
    pub NVIC_IRQChannelPreemptionPriority: u8,
    pub NVIC_IRQChannelSubPriority: u8,
    pub NVIC_IRQChannelCmd: bool,
}

pub struct EXTI_InitTypeDef {
    pub EXTI_Line: u32,
    pub EXTI_Mode: u32,
    pub EXTI_Trigger: u32,
    pub EXTI_LineCmd: bool,
}

pub struct GPIO_InitTypeDef {
    pub GPIO_Pin: u32,
    pub GPIO_Speed: u32,
    pub GPIO_Mode: u32,
}

pub const NVIC_PriorityGroup_1: u32 = 0x01;
static NVIC_Priority_Group: AtomicU32 = AtomicU32::new(0);

/* ---- ch32x035_misc.c / core_riscv.h ---- */

pub fn NVIC_PriorityGroupConfig(NVIC_PriorityGroup: u32) {
    NVIC_Priority_Group.store(NVIC_PriorityGroup, Ordering::Relaxed);
}

pub unsafe fn NVIC_SetPriority(irqn: u32, priority: u8) {
    PFIC.iprior(irqn as usize).write_value(priority);
}

/* Both IRQs the app uses (45, 54) live in IENR2/IRER2. */
pub unsafe fn NVIC_EnableIRQ(irqn: u32) {
    let bit = 1u32 << (irqn & 0x1F);
    match irqn >> 5 {
        1 => PFIC.ienr2().write_value(pac::pfic::regs::Ienr2(bit)),
        _ => unreachable!(),
    }
}

pub unsafe fn NVIC_DisableIRQ(irqn: u32) {
    let bit = 1u32 << (irqn & 0x1F);
    match irqn >> 5 {
        1 => PFIC.irer2().write_value(pac::pfic::regs::Irer2(bit)),
        _ => unreachable!(),
    }
}

/* INTSYSCR_INEST is enabled in the C build, so only the nesting branch is kept. */
pub unsafe fn NVIC_Init(init: &NVIC_InitTypeDef) {
    if NVIC_Priority_Group.load(Ordering::Relaxed) == NVIC_PriorityGroup_1 {
        if init.NVIC_IRQChannelPreemptionPriority == 1 {
            NVIC_SetPriority(
                init.NVIC_IRQChannel,
                (1 << 7) | (init.NVIC_IRQChannelSubPriority << 5),
            );
        } else if init.NVIC_IRQChannelPreemptionPriority == 0 {
            NVIC_SetPriority(
                init.NVIC_IRQChannel,
                (0 << 7) | (init.NVIC_IRQChannelSubPriority << 5),
            );
        }
    }

    if init.NVIC_IRQChannelCmd != DISABLE {
        NVIC_EnableIRQ(init.NVIC_IRQChannel);
    } else {
        NVIC_DisableIRQ(init.NVIC_IRQChannel);
    }
}

pub unsafe fn __enable_irq() {
    core::arch::asm!("csrs 0x800, {0}", in(reg) 0x88u32);
}

/* core_riscv.h: NVIC_SystemReset */
const NVIC_KEY3: u32 = 0xBEEF0000;

pub unsafe fn NVIC_SystemReset() {
    PFIC.cfgr().write_value(pac::pfic::regs::Cfgr(NVIC_KEY3 | (1 << 7)));
}

pub unsafe fn __disable_irq() {
    core::arch::asm!("csrc 0x800, {0}", in(reg) 0x88u32);
}

unsafe fn _SEV() {
    let sctlr = PFIC.sctlr();
    let t = sctlr.read().setevent();
    sctlr.modify(|w| {
        w.set_wfitowfe(true);
        w.set_setevent(true);
    });
    sctlr.modify(|w| w.set_setevent(t));
}

unsafe fn _WFE() {
    PFIC.sctlr().modify(|w| w.set_wfitowfe(true));
    core::arch::asm!("wfi");
}

pub unsafe fn __WFE() {
    _SEV();
    _WFE();
    _WFE();
}

/* ---- ch32x035_rcc.c ---- */

pub unsafe fn RCC_AHBPeriphClockCmd(periph: u32, new_state: FunctionalState) {
    let r = RCC.ahbpcenr();
    let v = r.read().0;
    r.write_value(pac::rcc::regs::Ahbpcenr(if new_state { v | periph } else { v & !periph }));
}

pub unsafe fn RCC_APB2PeriphClockCmd(periph: u32, new_state: FunctionalState) {
    let r = RCC.apb2pcenr();
    let v = r.read().0;
    r.write_value(pac::rcc::regs::Apb2pcenr(if new_state { v | periph } else { v & !periph }));
}

pub unsafe fn RCC_APB1PeriphClockCmd(periph: u32, new_state: FunctionalState) {
    let r = RCC.apb1pcenr();
    let v = r.read().0;
    r.write_value(pac::rcc::regs::Apb1pcenr(if new_state { v | periph } else { v & !periph }));
}

/* ---- ch32x035_gpio.c ---- */

/* Split per port/pin range: PC16/PC17 (CFGXR) and PB10 (CFGHR) are all the app
 * uses. The SDK's 0x1FFFF704 CFGHR shadow-copy workaround is omitted. */
pub unsafe fn GPIO_Init_GPIOC(init: &GPIO_InitTypeDef) {
    let mut currentmode = init.GPIO_Mode & 0x0F;
    if init.GPIO_Mode & 0x10 != 0 {
        currentmode |= init.GPIO_Speed;
    }
    let mut tmpreg = GPIOC.cfgxr().read().0;
    for pinpos in 0..8u32 {
        let pos = 1u32 << (pinpos + 0x10);
        if init.GPIO_Pin & pos == pos {
            let pos = pinpos << 2;
            tmpreg &= !(0x0F << pos);
            tmpreg |= currentmode << pos;
            if init.GPIO_Mode == GPIO_Mode_IPU {
                GPIOC.bsxr().write(|w| w.set_bs(pinpos as usize, true));
            }
        }
    }
    GPIOC.cfgxr().write_value(pac::gpio::regs::Cfgxr(tmpreg));
}

pub unsafe fn GPIO_Init_GPIOB(init: &GPIO_InitTypeDef) {
    let mut currentmode = init.GPIO_Mode & 0x0F;
    if init.GPIO_Mode & 0x10 != 0 {
        currentmode |= init.GPIO_Speed;
    }
    let mut tmpreg = GPIOB.cfghr().read().0;
    for pinpos in 0..8u32 {
        let pos = 1u32 << (pinpos + 0x08);
        if init.GPIO_Pin & pos == pos {
            let pos = pinpos << 2;
            tmpreg &= !(0x0F << pos);
            tmpreg |= currentmode << pos;
        }
    }
    GPIOB.cfghr().write_value(pac::gpio::regs::Cfghr(tmpreg));
}

/* Full transliteration of the SDK's GPIO_Init (ch32x035_gpio.c), used by the
 * keyboard code. Pins 0-7 go to CFGLR, 8-15 to CFGHR, 16+ to CFGXR. */
static CFGHR_tmpA: AtomicU32 = AtomicU32::new(0x44444444);
static CFGHR_tmpB: AtomicU32 = AtomicU32::new(0x44444444);
static CFGHR_tmpC: AtomicU32 = AtomicU32::new(0x44444444);

pub unsafe fn GPIO_Init(GPIOx: pac::gpio::Gpio, init: &GPIO_InitTypeDef) {
    let mut currentmode = init.GPIO_Mode & 0x0F;
    if init.GPIO_Mode & 0x10 != 0 {
        currentmode |= init.GPIO_Speed;
    }

    if init.GPIO_Pin & 0x0000FF != 0 {
        let mut tmpreg = GPIOx.cfglr().read().0;
        for pinpos in 0..8u32 {
            let pos = 1u32 << pinpos;
            let currentpin = init.GPIO_Pin & pos;
            if currentpin == pos {
                let pos = pinpos << 2;
                let pinmask = 0x0Fu32 << pos;
                tmpreg &= !pinmask;
                tmpreg |= currentmode << pos;
                if init.GPIO_Mode == GPIO_Mode_IPD {
                    GPIOx.bcr().write(|w| w.set_br(pinpos as usize, true));
                } else if init.GPIO_Mode == GPIO_Mode_IPU {
                    GPIOx.bshr().write(|w| w.set_bs(pinpos as usize, true));
                }
            }
        }
        GPIOx.cfglr().write_value(pac::gpio::regs::Cfglr(tmpreg));
    }

    if init.GPIO_Pin & 0x00FF00 != 0 {
        let mut tmpreg;
        if read_volatile(0x1FFFF704 as *const u32) & 0x000000F0 == 0 {
            tmpreg = if GPIOx.as_ptr() == GPIOA.as_ptr() {
                CFGHR_tmpA.load(Ordering::Relaxed)
            } else if GPIOx.as_ptr() == GPIOB.as_ptr() {
                CFGHR_tmpB.load(Ordering::Relaxed)
            } else {
                CFGHR_tmpC.load(Ordering::Relaxed)
            };
        } else {
            tmpreg = GPIOx.cfghr().read().0;
        }
        for pinpos in 0..8u32 {
            let pos = 1u32 << (pinpos + 0x08);
            let currentpin = init.GPIO_Pin & pos;
            if currentpin == pos {
                let pos = pinpos << 2;
                let pinmask = 0x0Fu32 << pos;
                tmpreg &= !pinmask;
                tmpreg |= currentmode << pos;
                if init.GPIO_Mode == GPIO_Mode_IPD {
                    GPIOx.bcr().write(|w| w.set_br((pinpos + 0x08) as usize, true));
                }
                if init.GPIO_Mode == GPIO_Mode_IPU {
                    GPIOx.bshr().write(|w| w.set_bs((pinpos + 0x08) as usize, true));
                }
            }
        }
        GPIOx.cfghr().write_value(pac::gpio::regs::Cfghr(tmpreg));
        // NOTE: the C condition here is `(*p) & (0xF0) == 0`; `==` binds
        // tighter than `&`, so it is `(*p) & 0`, always false: the SDK never
        // writes the shadow back. Replicated as written.
        if read_volatile(0x1FFFF704 as *const u32) & ((0x000000F0u32 == 0) as u32) != 0 {
            if GPIOx.as_ptr() == GPIOA.as_ptr() {
                CFGHR_tmpA.store(tmpreg, Ordering::Relaxed);
            } else if GPIOx.as_ptr() == GPIOB.as_ptr() {
                CFGHR_tmpB.store(tmpreg, Ordering::Relaxed);
            } else {
                CFGHR_tmpC.store(tmpreg, Ordering::Relaxed);
            }
        }
    }

    if init.GPIO_Pin > 0x00FFFF {
        let mut tmpreg = GPIOx.cfgxr().read().0;
        for pinpos in 0..8u32 {
            let pos = 1u32 << (pinpos + 0x10);
            let currentpin = init.GPIO_Pin & pos;
            if currentpin == pos {
                let pos = pinpos << 2;
                let pinmask = 0x0Fu32 << pos;
                tmpreg &= !pinmask;
                tmpreg |= currentmode << pos;
                if init.GPIO_Mode == GPIO_Mode_IPD {
                    GPIOx.bcr().write(|w| w.set_br((pinpos + 0x10) as usize, true));
                }
                if init.GPIO_Mode == GPIO_Mode_IPU {
                    GPIOx.bsxr().write(|w| w.set_bs(pinpos as usize, true));
                }
            }
        }
        GPIOx.cfgxr().write_value(pac::gpio::regs::Cfgxr(tmpreg));
    }
}

/* ch32x035_gpio.c: GPIO_SetBits */
pub unsafe fn GPIO_SetBits(GPIOx: pac::gpio::Gpio, pin: u32) {
    GPIOx.bshr().write_value(pac::gpio::regs::Bshr(pin & 0x0000FFFF));
    GPIOx.bsxr().write_value(pac::gpio::regs::Bsxr((pin & 0xFFFF0000) >> 0x10));
}

/* ch32x035_gpio.c: GPIO_ResetBits */
pub unsafe fn GPIO_ResetBits(GPIOx: pac::gpio::Gpio, pin: u32) {
    GPIOx.bcr().write_value(pac::gpio::regs::Bcr(pin));
}

/* ch32x035_gpio.c: GPIO_WriteBit */
pub unsafe fn GPIO_WriteBit(GPIOx: pac::gpio::Gpio, pin: u32, bit_val: u8) {
    if bit_val != Bit_RESET {
        GPIOx.bshr().write_value(pac::gpio::regs::Bshr(pin & 0x0000FFFF));
        GPIOx.bsxr().write_value(pac::gpio::regs::Bsxr((pin & 0xFFFF0000) >> 0x10));
    } else {
        GPIOx.bcr().write_value(pac::gpio::regs::Bcr(pin));
    }
}

/* ch32x035_gpio.c: GPIO_PinRemapConfig */
pub const GPIO_Remap_SWJ_Disable: u32 = 0x08300400;

/* Only GPIO_Remap_SWJ_Disable is used: clear bits [27:24] (mask 0xF0FFFFFF), then set SW_CFG to 0b100. */
pub unsafe fn GPIO_PinRemapConfig(remap: u32, new_state: FunctionalState) {
    debug_assert!(remap == GPIO_Remap_SWJ_Disable);
    AFIO.pcfr1().modify(|w| w.0 &= 0xF0FF_FFFF);
    if new_state != DISABLE {
        AFIO.pcfr1().modify(|w| w.set_sw_cfg(0b100));
    }
}

pub unsafe fn GPIO_EXTILineConfig(port_source: u8, pin_source: u16) {
    let tmp = 0x03u32 << (0x02 * (pin_source & 0x0F));
    let r = AFIO.exticr((pin_source >> 0x04) as usize);
    let v = r.read().0 & !tmp;
    r.write_value(pac::afio::regs::Exticr(v));
    let v = r.read().0 | ((port_source as u32) << (0x02 * (pin_source & 0x0F)));
    r.write_value(pac::afio::regs::Exticr(v));
}

/* ---- ch32x035_exti.c ---- */

pub unsafe fn EXTI_Init(init: &EXTI_InitTypeDef) {
    // The SDK adds EXTI_Mode (0x00 INTENR / 0x04 EVENR) and EXTI_Trigger
    // (0x08 RTENR / 0x0C FTENR) to EXTI_BASE and ORs the line into that register.
    let set_mode = |set: bool| {
        if init.EXTI_Mode == EXTI_Mode_Event {
            let r = EXTI.evenr();
            let v = r.read().0;
            r.write_value(pac::exti::regs::Evenr(if set { v | init.EXTI_Line } else { v & !init.EXTI_Line }));
        } else {
            let r = EXTI.intenr();
            let v = r.read().0;
            r.write_value(pac::exti::regs::Intenr(if set { v | init.EXTI_Line } else { v & !init.EXTI_Line }));
        }
    };
    if init.EXTI_LineCmd != DISABLE {
        let intenr = EXTI.intenr();
        intenr.write_value(pac::exti::regs::Intenr(intenr.read().0 & !init.EXTI_Line));
        let evenr = EXTI.evenr();
        evenr.write_value(pac::exti::regs::Evenr(evenr.read().0 & !init.EXTI_Line));
        set_mode(true);

        let rtenr = EXTI.rtenr();
        rtenr.write_value(pac::exti::regs::Rtenr(rtenr.read().0 & !init.EXTI_Line));
        let ftenr = EXTI.ftenr();
        ftenr.write_value(pac::exti::regs::Ftenr(ftenr.read().0 & !init.EXTI_Line));
        if init.EXTI_Trigger == EXTI_Trigger_Rising_Falling {
            rtenr.write_value(pac::exti::regs::Rtenr(rtenr.read().0 | init.EXTI_Line));
            ftenr.write_value(pac::exti::regs::Ftenr(ftenr.read().0 | init.EXTI_Line));
        } else if init.EXTI_Trigger == EXTI_Trigger_Falling {
            ftenr.write_value(pac::exti::regs::Ftenr(ftenr.read().0 | init.EXTI_Line));
        } else {
            rtenr.write_value(pac::exti::regs::Rtenr(rtenr.read().0 | init.EXTI_Line));
        }
    } else {
        set_mode(false);
    }
}

pub unsafe fn EXTI_ClearFlag(line: u32) {
    EXTI.intfr().write_value(pac::exti::regs::Intfr(line));
}

pub unsafe fn EXTI_GetFlagStatus(line: u32) -> bool {
    EXTI.intfr().read().0 & line != 0
}

/* ---- ch32x035_tim.c (TIM3 only) ---- */

pub unsafe fn TIM_TimeBaseInit_TIM3(init: &TIM_TimeBaseInitTypeDef) {
    let mut tmpcr1 = TIM3.ctlr1().read().0 as u16;
    tmpcr1 &= !TIM_CTLR1_CKD;
    tmpcr1 |= init.TIM_ClockDivision;
    TIM3.ctlr1().write_value(pac::timer::regs::Ctlr1Gp(tmpcr1 as _));
    TIM3.atrlr().write_value(init.TIM_Period);
    TIM3.psc().write_value(init.TIM_Prescaler);
    TIM3.swevgr().write_value(pac::timer::regs::SwevgrGp(TIM_PSCReloadMode_Immediate as _));
}

pub unsafe fn TIM_ITConfig_TIM3(it: u16, new_state: FunctionalState) {
    let r = TIM3.dmaintenr();
    let v = r.read().0;
    r.write_value(pac::timer::regs::DmaintenrGp(if new_state {
        v | it
    } else {
        v & !it
    }));
}

pub unsafe fn TIM_Cmd_TIM3(new_state: FunctionalState) {
    TIM3.ctlr1().modify(|w| w.set_cen(new_state));
}

pub unsafe fn TIM_GetITStatus_TIM3(it: u16) -> bool {
    let itstatus = TIM3.intfr().read().0 & it;
    let itenable = TIM3.dmaintenr().read().0 & it;
    itstatus != 0 && itenable != 0
}

pub unsafe fn TIM_ClearITPendingBit_TIM3(it: u16) {
    TIM3.intfr().write_value(pac::timer::regs::Intfr(!it));
}

/* ---- ch32x035_pwr.c ---- */

unsafe fn pwr_ctlr() -> *mut u32 {
    PWR_BASE as *mut u32
}

unsafe fn pwr_csr() -> *mut u32 {
    (PWR_BASE + 0x04) as *mut u32
}

unsafe fn PWR_PVDLevelConfig(level: u32) {
    let mut tmpreg = read_volatile(pwr_ctlr());
    tmpreg &= CTLR_PLS_MASK;
    tmpreg |= level;
    write_volatile(pwr_ctlr(), tmpreg);
}

pub unsafe fn PWR_VDD_SupplyVoltage() -> PWR_VDD {
    let mut vdd_voltage = PWR_VDD_3V3;
    Delay_Init();
    RCC_APB1PeriphClockCmd(RCC_APB1Periph_PWR, ENABLE);
    PWR_PVDLevelConfig(PWR_PVDLevel_3);
    Delay_Us(10);
    if read_volatile(pwr_csr()) & PWR_FLAG_PVDO == 0 {
        vdd_voltage = PWR_VDD_5V;
    }
    PWR_PVDLevelConfig(PWR_PVDLevel_0);
    vdd_voltage
}

pub unsafe fn PWR_EnterSTOPMode(stop_entry: u8) {
    let mut tmpreg = read_volatile(pwr_ctlr());
    tmpreg &= CTLR_DS_MASK;
    write_volatile(pwr_ctlr(), tmpreg);

    PFIC.sctlr().modify(|w| w.set_sleepdeep(true));
    if stop_entry == 0x01 {
        core::arch::asm!("wfi");
    } else {
        __WFE();
    }
    PFIC.sctlr().modify(|w| w.set_sleepdeep(false));
}

/* ---- ch32x035_flash.c ---- */

pub const Start_Mode_USER: u32 = 0x00000000;
pub const Start_Mode_BOOT: u32 = 0x00004000;
const FLASH_KEY1: u32 = 0x45670123;
const FLASH_KEY2: u32 = 0xCDEF89AB;
const CR_LOCK_Set: u32 = 0x00000080;

/* ch32x035_flash.c: FLASH_Unlock */
pub unsafe fn FLASH_Unlock() {
    /* Authorize the FPEC of Bank1 Access */
    FLASH.keyr().write_value(pac::flash::regs::Keyr(FLASH_KEY1));
    FLASH.keyr().write_value(pac::flash::regs::Keyr(FLASH_KEY2));
}

/* ch32x035_flash.c: FLASH_Lock */
pub unsafe fn FLASH_Lock() {
    FLASH.ctlr().modify(|w| w.set_lock(true));
}

/* ch32x035_flash.c: SystemReset_StartMode */
pub unsafe fn SystemReset_StartMode(mode: u32) {
    FLASH_Unlock();

    // PAC names BOOT_MODEKEYR (offset 0x28) `boot_modekeyp`.
    FLASH.boot_modekeyp().write_value(pac::flash::regs::BootModekeyp(FLASH_KEY1));
    FLASH.boot_modekeyp().write_value(pac::flash::regs::BootModekeyp(FLASH_KEY2));

    FLASH.statr().modify(|w| w.set_boot_mode(false));
    if mode == Start_Mode_BOOT {
        FLASH.statr().modify(|w| w.set_boot_mode(true));
    }

    FLASH_Lock();
}

/* ---- ch32x035_dbgmcu.c ---- */

pub unsafe fn DBGMCU_GetCHIPID() -> u32 {
    read_volatile(0x1FFF_F704 as *const u32)
}

/* ---- debug.c ---- */

static p_us: AtomicU8 = AtomicU8::new(0);
static p_ms: AtomicU16 = AtomicU16::new(0);

pub fn Delay_Init() {
    let us = (system_core_clock() / 8_000_000) as u8;
    p_us.store(us, Ordering::Relaxed);
    p_ms.store((us as u16) * 1000, Ordering::Relaxed);
}

unsafe fn delay_ticks(i: u32) {
    SYSTICK.sr().modify(|w| w.set_cntif(false));
    SYSTICK.cmp().write_value(i as u64);
    SYSTICK.ctlr().modify(|w| w.set_mode(pac::systick::vals::Mode::DOWNCOUNT));
    SYSTICK.ctlr().modify(|w| {
        w.set_init(true);
        w.set_ste(true);
    });
    while !SYSTICK.sr().read().cntif() {}
    SYSTICK.ctlr().modify(|w| w.set_ste(false));
}

pub unsafe fn Delay_Us(n: u32) {
    delay_ticks(n * p_us.load(Ordering::Relaxed) as u32);
}

pub unsafe fn Delay_Ms(n: u32) {
    delay_ticks(n * p_ms.load(Ordering::Relaxed) as u32);
}

/* DEBUG == DEBUG_UART1: TX on PB10 */
pub unsafe fn USART_Printf_Init(baudrate: u32) {
    use pac::usart::regs::Brr;

    RCC_APB2PeriphClockCmd(RCC_APB2Periph_USART1, ENABLE);
    RCC_APB2PeriphClockCmd(RCC_APB2Periph_GPIOB, ENABLE);
    GPIO_Init_GPIOB(&GPIO_InitTypeDef {
        GPIO_Pin: 1 << 10,
        GPIO_Speed: GPIO_Speed_50MHz,
        GPIO_Mode: GPIO_Mode_AF_PP,
    });

    // USART_Init(USART1, ...): 8N1, no flow control, Tx only
    USART1.ctlr2().modify(|w| w.set_stop(0));
    USART1.ctlr1().modify(|w| w.set_te(true));
    USART1.ctlr3().modify(|w| {
        w.set_rtse(false);
        w.set_ctse(false);
    });
    let apbclock = system_core_clock();
    let integerdivider = (25 * apbclock) / (4 * baudrate);
    let mut tmpreg = (integerdivider / 100) << 4;
    let fractionaldivider = integerdivider - (100 * (tmpreg >> 4));
    tmpreg |= (((fractionaldivider * 16) + 50) / 100) & 0x0F;
    USART1.brr().write_value(Brr(tmpreg as _));
    // USART_Cmd(USART1, ENABLE)
    USART1.ctlr1().modify(|w| w.set_ue(true));
}

/* _write() for UART1 */
unsafe fn _write(buf: &[u8]) {
    use pac::usart::regs::Datar;
    for b in buf {
        while !USART1.statr().read().tc() {}
        USART1.datar().write_value(Datar((*b as u32 & 0x1FF) as _));
    }
}

pub struct Printf;

impl Write for Printf {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        unsafe { _write(s.as_bytes()) };
        Ok(())
    }
}

/* printf() substitute: core::fmt over _write() */
#[macro_export]
macro_rules! printf {
    ($($arg:tt)*) => {{
        let _ = core::fmt::Write::write_fmt(&mut $crate::sdk::Printf, format_args!($($arg)*));
    }};
}
