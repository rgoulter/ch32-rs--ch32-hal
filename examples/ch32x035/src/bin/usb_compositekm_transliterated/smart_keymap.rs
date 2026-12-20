//! smart_keymap.h: hand-declared `extern "C"` items for the prebuilt static lib
//! libsmart_keymap.a (linked from build.rs via SMART_KEYMAP_LIB_DIR).
#![allow(non_snake_case, non_camel_case_types)]

pub const MESSAGE_BUFFER_LEN: usize = 4;
// Full-header mirror: the C call graph only uses KEYMAP_CALLBACK_BOOTLOADER.
#[allow(dead_code)]
pub const KEYMAP_CALLBACK_RESET: u8 = 0;
pub const KEYMAP_CALLBACK_BOOTLOADER: u8 = 1;
pub const KEYMAP_HID_REPORT_KEYBOARD_LEN: usize = 8;
pub const KEYMAP_HID_REPORT_CUSTOM_LEN: usize = 6;
pub const KEYMAP_HID_REPORT_CONSUMER_LEN: usize = 4;

// C: smart_keymap.h: KeymapInputEventType (C enum: 32-bit)
// (Full-header mirror: virtual variants unused by this call graph.)
#[allow(dead_code)]
#[repr(u32)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub enum KeymapInputEventType {
    KeymapEventPress = 0,
    KeymapEventRelease = 1,
    KeymapEventVirtualPress = 2,
    KeymapEventVirtualRelease = 3,
}

// C: smart_keymap.h: BluetoothProfileCommand (C enum: 32-bit)
// (Only used by the unused keymap_register_bluetooth_callback decl.)
#[allow(dead_code)]
#[repr(u32)]
#[derive(Copy, Clone, PartialEq, Eq)]
pub enum BluetoothProfileCommand {
    BluetoothProfileDisconnect = 0,
    BluetoothProfileClear = 1,
    BluetoothProfileClearAll = 2,
    BluetoothProfilePrevious = 3,
    BluetoothProfileNext = 4,
    BluetoothProfileSelect0 = 5,
    BluetoothProfileSelect1 = 6,
    BluetoothProfileSelect2 = 7,
    BluetoothProfileSelect3 = 8,
    BluetoothProfileSelect4 = 9,
    BluetoothProfileSelect5 = 10,
}

// C: smart_keymap.h: KeymapInputEvent
#[repr(C)]
#[derive(Copy, Clone)]
pub struct KeymapInputEvent {
    pub event_type: KeymapInputEventType,
    pub value: u16,
}

impl KeymapInputEvent {
    pub fn from_key_state(index: u32, pressed: bool) -> Self {
        Self {
            event_type: if pressed {
                KeymapInputEventType::KeymapEventPress
            } else {
                KeymapInputEventType::KeymapEventRelease
            },
            value: index as u16,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_key_state_to_the_ffi_event() {
        for (index, pressed, event_type, value) in [
            (0, true, 0, 0), (47, false, 1, 47),
            (65535, false, 1, 65535), (65536, true, 0, 0),
        ] {
            let event = KeymapInputEvent::from_key_state(index, pressed);
            assert_eq!((event.event_type as u32, event.value), (event_type, value));
        }
    }
}

// C: smart_keymap.h: KeymapHidMouseReport
#[repr(C)]
#[derive(Copy, Clone)]
pub struct KeymapHidMouseReport {
    pub pressed_buttons: u8,
    pub x: i8,
    pub y: i8,
    pub vertical_scroll: i8,
    pub horizontal_scroll: i8,
}

// C: smart_keymap.h: KeymapHidReport
#[repr(C)]
#[derive(Copy, Clone)]
pub struct KeymapHidReport {
    pub keyboard: [u8; KEYMAP_HID_REPORT_KEYBOARD_LEN],
    pub custom: [u8; KEYMAP_HID_REPORT_CUSTOM_LEN],
    pub consumer: [u8; KEYMAP_HID_REPORT_CONSUMER_LEN],
    pub mouse: KeymapHidMouseReport,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct UsbPackets {
    pub keyboard: [u8; KEYMAP_HID_REPORT_KEYBOARD_LEN],
    pub consumer: [u8; KEYMAP_HID_REPORT_CONSUMER_LEN],
    pub mouse: [u8; 4],
}

impl UsbPackets {
    pub const RELEASED: Self = Self {
        keyboard: [0; KEYMAP_HID_REPORT_KEYBOARD_LEN],
        consumer: [0; KEYMAP_HID_REPORT_CONSUMER_LEN],
        mouse: [0; 4],
    };
}

impl From<KeymapHidReport> for UsbPackets {
    fn from(report: KeymapHidReport) -> Self {
        let mouse = report.mouse;
        Self {
            keyboard: report.keyboard,
            consumer: report.consumer,
            mouse: [mouse.pressed_buttons, mouse.x as u8, mouse.y as u8, mouse.vertical_scroll as u8],
        }
    }
}

// C: smart_keymap.h: `void (*callback_fn)(void)`
pub type KeymapCallbackFn = Option<unsafe extern "C" fn()>;

// Full-header mirror: the C call graph uses a subset of these.
#[allow(dead_code)]
#[cfg_attr(not(test), link(name = "smart_keymap", kind = "static"))]
unsafe extern "C" {
    pub fn keymap_init();
    pub fn keymap_set_ms_per_tick(ms_per_tick: u8);
    pub fn keymap_register_input_event(event: KeymapInputEvent);
    pub fn keymap_register_input_keypress(keymap_index: u16);
    pub fn keymap_register_input_keyrelease(keymap_index: u16);
    pub fn keymap_tick(report: *mut KeymapHidReport);
    pub fn keymap_register_input_after_ms(
        delta_ms: u32,
        event: KeymapInputEvent,
        report: *mut KeymapHidReport,
    ) -> u32;
    pub fn keymap_next_event_timeout(report: *mut KeymapHidReport) -> u32;
    pub fn keymap_requires_polling() -> bool;
    pub fn keymap_clear_callbacks();
    pub fn keymap_register_callback(callback_id: u8, callback_fn: KeymapCallbackFn);
    pub fn keymap_register_custom_callback(
        custom_0: u8,
        custom_1: u8,
        callback_fn: KeymapCallbackFn,
    );
    pub fn keymap_register_bluetooth_callback(
        cmd: BluetoothProfileCommand,
        callback_fn: KeymapCallbackFn,
    );
    pub fn keymap_serialize_event(buf: *mut u8, event: KeymapInputEvent);
    pub fn keymap_message_buffer_receive_byte(
        buf: *mut [u8; MESSAGE_BUFFER_LEN],
        recv_byte: u8,
        event: *mut KeymapInputEvent,
    ) -> bool;
}

#[test]
fn usb_packets_preserve_rollover_and_signed_mouse_bytes() {
    let packets = UsbPackets::from(KeymapHidReport {
        keyboard: [2, 0, 1, 1, 1, 1, 1, 1],
        custom: [255; 6],
        consumer: [0, 128, 255, 1],
        mouse: KeymapHidMouseReport {
            pressed_buttons: 5, x: -128, y: 127, vertical_scroll: -1, horizontal_scroll: 42,
        },
    });
    assert_eq!(packets.keyboard, [2, 0, 1, 1, 1, 1, 1, 1]);
    assert_eq!(packets.consumer, [0, 128, 255, 1]);
    assert_eq!(packets.mouse, [5, 128, 127, 255]);
}
