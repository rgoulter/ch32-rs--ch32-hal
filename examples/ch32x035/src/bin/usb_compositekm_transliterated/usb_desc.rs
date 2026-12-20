//! usb_desc.c / usb_desc.h, plus the USB constants from ch32x035_usb.h.
#![allow(non_snake_case, non_upper_case_globals, dead_code)]

pub const DEF_USB_VID: u16 = 0x1A86;
pub const DEF_USB_PID: u16 = 0xFE00;
pub const DEF_FILE_VERSION: u8 = 0x01;
pub const DEF_IC_PRG_VER: u8 = DEF_FILE_VERSION;

pub const DEF_USBD_UEP0_SIZE: usize = 64;
pub const DEF_USBD_FS_PACK_SIZE: usize = 64;
pub const DEF_USB_EP1_FS_SIZE: usize = DEF_USBD_FS_PACK_SIZE;
pub const DEF_USB_EP2_FS_SIZE: usize = DEF_USBD_FS_PACK_SIZE;
pub const DEF_USB_EP3_FS_SIZE: usize = DEF_USBD_FS_PACK_SIZE;

pub const DEF_USBD_REPORT_DESC_LEN_KB: u16 = 0x3E;
pub const DEF_USBD_REPORT_DESC_LEN_MS: u16 = 0x34;
pub const DEF_USBD_REPORT_DESC_LEN_CONSUMER: u16 = 0x17;

pub const DEF_STRING_DESC_LANG: u8 = 0;
pub const DEF_STRING_DESC_MANU: u8 = 1;
pub const DEF_STRING_DESC_PROD: u8 = 2;
pub const DEF_STRING_DESC_SERN: u8 = 3;

pub fn DEF_USBD_DEVICE_DESC_LEN() -> u16 {
    MyDevDescr[0] as u16
}
pub fn DEF_USBD_CONFIG_DESC_LEN() -> u16 {
    MyCfgDescr[2] as u16 + ((MyCfgDescr[3] as u16) << 8)
}
pub fn DEF_USBD_LANG_DESC_LEN() -> u16 {
    MyLangDescr[0] as u16
}
pub fn DEF_USBD_MANU_DESC_LEN() -> u16 {
    MyManuInfo[0] as u16
}
pub fn DEF_USBD_PROD_DESC_LEN() -> u16 {
    MyProdInfo[0] as u16
}
pub fn DEF_USBD_SN_DESC_LEN() -> u16 {
    MySerNumInfo[0] as u16
}

/* ch32x035_usb.h */
pub const USB_GET_STATUS: u8 = 0x00;
pub const USB_CLEAR_FEATURE: u8 = 0x01;
pub const USB_SET_FEATURE: u8 = 0x03;
pub const USB_SET_ADDRESS: u8 = 0x05;
pub const USB_GET_DESCRIPTOR: u8 = 0x06;
pub const USB_GET_CONFIGURATION: u8 = 0x08;
pub const USB_SET_CONFIGURATION: u8 = 0x09;
pub const USB_GET_INTERFACE: u8 = 0x0A;
pub const USB_SET_INTERFACE: u8 = 0x0B;

pub const HID_GET_IDLE: u8 = 0x02;
pub const HID_GET_PROTOCOL: u8 = 0x03;
pub const HID_SET_REPORT: u8 = 0x09;
pub const HID_SET_IDLE: u8 = 0x0A;
pub const HID_SET_PROTOCOL: u8 = 0x0B;

pub const USB_REQ_TYP_MASK: u8 = 0x60;
pub const USB_REQ_TYP_STANDARD: u8 = 0x00;
pub const USB_REQ_TYP_CLASS: u8 = 0x20;
pub const USB_REQ_RECIP_MASK: u8 = 0x1F;
pub const USB_REQ_RECIP_DEVICE: u8 = 0x00;
pub const USB_REQ_RECIP_ENDP: u8 = 0x02;
pub const USB_REQ_FEAT_REMOTE_WAKEUP: u8 = 0x01;
pub const USB_REQ_FEAT_ENDP_HALT: u8 = 0x00;

pub const USB_DESCR_TYP_DEVICE: u8 = 0x01;
pub const USB_DESCR_TYP_CONFIG: u8 = 0x02;
pub const USB_DESCR_TYP_STRING: u8 = 0x03;
pub const USB_DESCR_TYP_HID: u8 = 0x21;
pub const USB_DESCR_TYP_REPORT: u8 = 0x22;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetupRequest {
    pub request_type: u8,
    pub code: u8,
    pub value: u16,
    pub index: u16,
    pub length: u16,
}

impl SetupRequest {
    pub const fn decode(bytes: [u8; 8]) -> Self {
        Self {
            request_type: bytes[0],
            code: bytes[1],
            value: u16::from_le_bytes([bytes[2], bytes[3]]),
            index: u16::from_le_bytes([bytes[4], bytes[5]]),
            length: u16::from_le_bytes([bytes[6], bytes[7]]),
        }
    }
}

#[test]
fn setup_decodes_all_eight_wire_bytes() {
    let request = SetupRequest::decode([0x81, 6, 0, 0x22, 1, 2, 0x34, 0x12]);
    assert_eq!((request.request_type, request.code, request.value, request.index, request.length),
               (0x81, 6, 0x2200, 0x0201, 0x1234));
}

/* Device Descriptor */
pub static MyDevDescr: [u8; 18] = [
    0x12,                                           // bLength
    0x01,                                           // bDescriptorType
    0x00, 0x02,                                     // bcdUSB
    0x00,                                           // bDeviceClass
    0x00,                                           // bDeviceSubClass
    0x00,                                           // bDeviceProtocol
    DEF_USBD_UEP0_SIZE as u8,                       // bMaxPacketSize0
    DEF_USB_VID as u8, (DEF_USB_VID >> 8) as u8,    // idVendor
    DEF_USB_PID as u8, (DEF_USB_PID >> 8) as u8,    // idProduct
    0x00, DEF_IC_PRG_VER,                           // bcdDevice
    0x01,                                           // iManufacturer
    0x02,                                           // iProduct
    0x03,                                           // iSerialNumber
    0x01,                                           // bNumConfigurations
];

/* Configuration Descriptor Set */
pub static MyCfgDescr: [u8; 84] = [
    /* Configuration Descriptor */
    0x09,       // bLength
    0x02,       // bDescriptorType
    0x54, 0x00, // wTotalLength
    0x03,       // bNumInterfaces
    0x01,       // bConfigurationValue
    0x00,       // iConfiguration
    0xA0,       // bmAttributes: Bus Powered; Remote Wakeup
    0x32,       // MaxPower: 100mA
    /* Interface Descriptor (Keyboard) */
    0x09,       // bLength
    0x04,       // bDescriptorType
    0x00,       // bInterfaceNumber
    0x00,       // bAlternateSetting
    0x01,       // bNumEndpoints
    0x03,       // bInterfaceClass
    0x01,       // bInterfaceSubClass
    0x01,       // bInterfaceProtocol: Keyboard
    0x00,       // iInterface
    /* HID Descriptor (Keyboard) */
    0x09,       // bLength
    0x21,       // bDescriptorType
    0x11, 0x01, // bcdHID
    0x00,       // bCountryCode
    0x01,       // bNumDescriptors
    0x22,       // bDescriptorType
    0x3E, 0x00, // wDescriptorLength
    /* Endpoint Descriptor (Keyboard) */
    0x07,       // bLength
    0x05,       // bDescriptorType
    0x81,       // bEndpointAddress: IN Endpoint 1
    0x03,       // bmAttributes
    0x08, 0x00, // wMaxPacketSize
    0x0A,       // bInterval: 10mS
    /* Interface Descriptor (Mouse) */
    0x09,       // bLength
    0x04,       // bDescriptorType
    0x01,       // bInterfaceNumber
    0x00,       // bAlternateSetting
    0x01,       // bNumEndpoints
    0x03,       // bInterfaceClass
    0x01,       // bInterfaceSubClass
    0x02,       // bInterfaceProtocol: Mouse
    0x00,       // iInterface
    /* HID Descriptor (Mouse) */
    0x09,       // bLength
    0x21,       // bDescriptorType
    0x10, 0x01, // bcdHID
    0x00,       // bCountryCode
    0x01,       // bNumDescriptors
    0x22,       // bDescriptorType
    0x34, 0x00, // wDescriptorLength
    /* Endpoint Descriptor (Mouse) */
    0x07,       // bLength
    0x05,       // bDescriptorType
    0x82,       // bEndpointAddress: IN Endpoint 2
    0x03,       // bmAttributes
    0x08, 0x00, // wMaxPacketSize
    0x01,       // bInterval: 1mS
    /* Interface Descriptor (Consumer) */
    0x09,       // bLength
    0x04,       // bDescriptorType
    0x02,       // bInterfaceNumber
    0x00,       // bAlternateSetting
    0x01,       // bNumEndpoints
    0x03,       // bInterfaceClass
    0x00,       // bInterfaceSubClass
    0x00,       // bInterfaceProtocol
    0x00,       // iInterface
    /* HID Descriptor (Consumer) */
    0x09,       // bLength
    0x21,       // bDescriptorType
    0x11, 0x01, // bcdHID
    0x00,       // bCountryCode
    0x01,       // bNumDescriptors
    0x22,       // bDescriptorType
    0x17, 0x00, // wDescriptorLength
    /* Endpoint Descriptor (Consumer) */
    0x07,       // bLength
    0x05,       // bDescriptorType
    0x83,       // bEndpointAddress: IN Endpoint 3
    0x03,       // bmAttributes
    0x04, 0x00, // wMaxPacketSize
    0x0A,       // bInterval: 10mS
];

/* Keyboard Report Descriptor */
pub static KeyRepDesc: [u8; 62] = [
    0x05, 0x01,       // Usage Page (Generic Desktop)
    0x09, 0x06,       // Usage (Keyboard)
    0xA1, 0x01,       // Collection (Application)
    0x05, 0x07,       // Usage Page (Key Codes)
    0x19, 0xE0,       // Usage Minimum (224)
    0x29, 0xE7,       // Usage Maximum (231)
    0x15, 0x00,       // Logical Minimum (0)
    0x25, 0x01,       // Logical Maximum (1)
    0x75, 0x01,       // Report Size (1)
    0x95, 0x08,       // Report Count (8)
    0x81, 0x02,       // Input (Data,Variable,Absolute)
    0x95, 0x01,       // Report Count (1)
    0x75, 0x08,       // Report Size (8)
    0x81, 0x01,       // Input (Constant)
    0x95, 0x03,       // Report Count (3)
    0x75, 0x01,       // Report Size (1)
    0x05, 0x08,       // Usage Page (LEDs)
    0x19, 0x01,       // Usage Minimum (1)
    0x29, 0x03,       // Usage Maximum (3)
    0x91, 0x02,       // Output (Data,Variable,Absolute)
    0x95, 0x05,       // Report Count (5)
    0x75, 0x01,       // Report Size (1)
    0x91, 0x01,       // Output (Constant,Array,Absolute)
    0x95, 0x06,       // Report Count (6)
    0x75, 0x08,       // Report Size (8)
    0x26, 0xFF, 0x00, // Logical Maximum (255)
    0x05, 0x07,       // Usage Page (Key Codes)
    0x19, 0x00,       // Usage Minimum (0)
    0x29, 0x91,       // Usage Maximum (145)
    0x81, 0x00,       // Input(Data,Array,Absolute)
    0xC0,             // End Collection
];

/* Consumer Report Descriptor */
pub static ConsumerRepDesc: [u8; 23] = [
    0x05, 0x0C,       // Usage Page (Consumer)
    0x09, 0x01,       // Usage (Consumer Control)
    0xA1, 0x01,       // Collection (Application)
    0x15, 0x00,       //   Logical Minimum (0)
    0x26, 0xFF, 0x00, //   Logical Maximum (255)
    0x19, 0x00,       //   Usage Minimum (0)
    0x2A, 0xFF, 0x00, //   Usage Maximum (255)
    0x75, 0x08,       //   Report Size (8)
    0x95, 0x04,       //   Report Count (4)
    0x81, 0x00,       //   Input (Data,Array,Absolute)
    0xC0,             // End Collection
];

/* Mouse Report Descriptor */
pub static MouseRepDesc: [u8; 52] = [
    0x05, 0x01, // Usage Page (Generic Desktop)
    0x09, 0x02, // Usage (Mouse)
    0xA1, 0x01, // Collection (Application)
    0x09, 0x01, // Usage (Pointer)
    0xA1, 0x00, // Collection (Physical)
    0x05, 0x09, // Usage Page (Button)
    0x19, 0x01, // Usage Minimum (Button 1)
    0x29, 0x03, // Usage Maximum (Button 3)
    0x15, 0x00, // Logical Minimum (0)
    0x25, 0x01, // Logical Maximum (1)
    0x75, 0x01, // Report Size (1)
    0x95, 0x03, // Report Count (3)
    0x81, 0x02, // Input (Data,Variable,Absolute)
    0x75, 0x05, // Report Size (5)
    0x95, 0x01, // Report Count (1)
    0x81, 0x01, // Input (Constant,Array,Absolute)
    0x05, 0x01, // Usage Page (Generic Desktop)
    0x09, 0x30, // Usage (X)
    0x09, 0x31, // Usage (Y)
    0x09, 0x38, // Usage (Wheel)
    0x15, 0x81, // Logical Minimum (-127)
    0x25, 0x7F, // Logical Maximum (127)
    0x75, 0x08, // Report Size (8)
    0x95, 0x03, // Report Count (3)
    0x81, 0x06, // Input (Data,Variable,Relative)
    0xC0,       // End Collection
    0xC0,       // End Collection
];

/* Qualifier Descriptor */
pub static MyQuaDesc: [u8; 10] = [
    0x0A,       // bLength
    0x06,       // bDescriptorType
    0x00, 0x02, // bcdUSB
    0x00,       // bDeviceClass
    0x00,       // bDeviceSubClass
    0x00,       // bDeviceProtocol
    0x40,       // bMaxPacketSize0
    0x00,       // bNumConfigurations
    0x00,       // bReserved
];

/* Language Descriptor */
pub static MyLangDescr: [u8; 4] = [0x04, 0x03, 0x09, 0x04];

/* Manufacturer Descriptor */
pub static MyManuInfo: [u8; 14] = [
    0x0E, 0x03, b'w', 0, b'c', 0, b'h', 0, b'.', 0, b'c', 0, b'n', 0,
];

/* Product Information */
pub static MyProdInfo: [u8; 18] = [
    0x12, 0x03, b'C', 0, b'H', 0, b'3', 0, b'2', 0, b'x', 0, b'0', 0, b'3', 0, b'5', 0,
];

/* Serial Number Information */
pub static MySerNumInfo: [u8; 22] = [
    0x16, 0x03, b'0', 0, b'1', 0, b'2', 0, b'3', 0, b'4', 0, b'5', 0, b'6', 0, b'7', 0, b'8', 0,
    b'9', 0,
];

/// Descriptor bytes selected by the setup packet's wValue and wIndex.
pub fn descriptor(value: u16, index: u16) -> Option<&'static [u8]> {
    match (value >> 8) as u8 {
        USB_DESCR_TYP_DEVICE => Some(&MyDevDescr),
        USB_DESCR_TYP_CONFIG => Some(&MyCfgDescr),
        USB_DESCR_TYP_HID => match index {
            0 => Some(&MyCfgDescr[18..27]),
            1 => Some(&MyCfgDescr[43..52]),
            2 => Some(&MyCfgDescr[68..77]),
            _ => None,
        },
        USB_DESCR_TYP_REPORT => match index {
            0 => Some(&KeyRepDesc),
            1 => Some(&MouseRepDesc),
            2 => Some(&ConsumerRepDesc),
            _ => None,
        },
        USB_DESCR_TYP_STRING => match value as u8 {
            DEF_STRING_DESC_LANG => Some(&MyLangDescr),
            DEF_STRING_DESC_MANU => Some(&MyManuInfo),
            DEF_STRING_DESC_PROD => Some(&MyProdInfo),
            DEF_STRING_DESC_SERN => Some(&MySerNumInfo),
            _ => None,
        },
        _ => None,
    }
}

#[test]
fn descriptor_lengths_match_the_advertised_lengths() {
    assert_eq!(descriptor(0x0100, 0).unwrap().len(), DEF_USBD_DEVICE_DESC_LEN() as usize);
    assert_eq!(descriptor(0x0200, 0).unwrap().len(), DEF_USBD_CONFIG_DESC_LEN() as usize);
    for interface in 0..3 {
        let hid = descriptor(0x2100, interface).unwrap();
        assert_eq!(&hid[..2], &[9, 0x21]);
        assert_eq!(descriptor(0x2200, interface).unwrap().len(), u16::from_le_bytes([hid[7], hid[8]]) as usize);
    }
    for index in 0..4 {
        let string = descriptor(0x0300 + index, 0x409).unwrap();
        assert_eq!(usize::from(string[0]), string.len());
    }
    for (value, index) in [(0x0304, 0), (0x2100, 3), (0x2200, 256), (0x0600, 0)] {
        assert!(descriptor(value, index).is_none());
    }
}

/// Consume at most one control packet from the selected descriptor.
pub fn descriptor_packet<'a>(remaining: &mut &'a [u8], requested: u16) -> &'a [u8] {
    let count = remaining.len().min(usize::from(requested)).min(DEF_USBD_UEP0_SIZE);
    let (packet, tail) = remaining.split_at(count);
    *remaining = tail;
    packet
}

#[test]
fn configuration_transfer_respects_short_requests_and_packet_boundaries() {
    for size in [0, 1, 63, 64, 65, 84, 255] {
        let mut rest = &MyCfgDescr[..size.min(MyCfgDescr.len())];
        let first = descriptor_packet(&mut rest, size as u16);
        assert_eq!(first, &MyCfgDescr[..size.min(64)]);
        let second = descriptor_packet(&mut rest, 64);
        assert_eq!(second, &MyCfgDescr[first.len()..size.min(84)]);
        assert!(descriptor_packet(&mut rest, 64).is_empty());
    }
}

pub enum HidReply {
    Status,
    Byte(u8),
    Stall,
}

pub struct HidSettings {
    idle: [u8; 3],
    protocol: [u8; 3],
}

impl HidSettings {
    pub const fn new() -> Self {
        Self { idle: [0; 3], protocol: [0; 3] }
    }

    pub fn handle(&mut self, request: SetupRequest) -> HidReply {
        if request.code == HID_SET_REPORT {
            // The OUT stage consumes the LED byte.
            return HidReply::Status;
        }
        let index = usize::from(request.index);
        if index >= self.idle.len() {
            return HidReply::Stall;
        }
        match request.code {
            HID_SET_IDLE => self.idle[index] = (request.value >> 8) as u8,
            HID_SET_PROTOCOL => self.protocol[index] = request.value as u8,
            HID_GET_IDLE => return HidReply::Byte(self.idle[index]),
            HID_GET_PROTOCOL => return HidReply::Byte(self.protocol[index]),
            _ => return HidReply::Stall,
        }
        HidReply::Status
    }
}

#[test]
fn class_requests_keep_interface_settings_independent() {
    let mut settings = HidSettings::new();
    let mut request = SetupRequest::decode([0x21, HID_SET_IDLE, 1, 7, 2, 0, 0, 0]);
    assert!(matches!(settings.handle(request), HidReply::Status));
    request.code = HID_GET_IDLE;
    assert!(matches!(settings.handle(request), HidReply::Byte(7)));
    request.index = 0;
    assert!(matches!(settings.handle(request), HidReply::Byte(0)));
    request.index = 256;
    assert!(matches!(settings.handle(request), HidReply::Stall));
    request.code = HID_SET_REPORT;
    assert!(matches!(settings.handle(request), HidReply::Status));
}

/// Progress of the control transfer currently being serviced by EP0.
pub struct ControlTransfer {
    pub request: SetupRequest,
    remaining: u16,
    descriptor_tail: &'static [u8],
}

impl ControlTransfer {
    pub const fn new(request: SetupRequest) -> Self {
        Self { request, remaining: request.length, descriptor_tail: &[] }
    }

    pub fn finished(&self) -> bool {
        self.remaining == 0
    }

    pub fn limit(&mut self, available: u16) {
        self.remaining = self.remaining.min(available);
    }

    pub fn select_descriptor(&mut self, bytes: &'static [u8]) {
        self.remaining = usize::from(self.remaining).min(bytes.len()) as u16;
        self.descriptor_tail = &bytes[..usize::from(self.remaining)];
    }

    // SETUP stages descriptor bytes before the common IN path charges them.
    pub fn stage_descriptor(&mut self) -> &'static [u8] {
        descriptor_packet(&mut self.descriptor_tail, self.remaining)
    }

    pub fn advance_in(&mut self, available: u16) -> u16 {
        let count = self.remaining.min(available).min(DEF_USBD_UEP0_SIZE as u16);
        self.remaining -= count;
        count
    }
}

#[test]
fn setup_supersedes_an_unfinished_descriptor_read() {
    let request = SetupRequest::decode([0x80, 6, 0, 2, 0, 0, 255, 0]);
    let mut ep0 = ControlTransfer::new(request);
    ep0.select_descriptor(&MyCfgDescr);
    assert_eq!(ep0.stage_descriptor(), &MyCfgDescr[..64]);
    assert_eq!(ep0.advance_in(64), 64);
    assert_eq!(ep0.remaining, 20);

    ep0 = ControlTransfer::new(SetupRequest { length: 8, ..request });
    assert!(ep0.stage_descriptor().is_empty());
    assert_eq!(ep0.remaining, 8);
    ep0.select_descriptor(&MyDevDescr);
    assert_eq!(ep0.stage_descriptor(), &MyDevDescr[..8]);
    assert_eq!(ep0.advance_in(64), 8);
    assert!(ep0.finished());
}

#[test]
fn descriptor_continuation_and_status_stage_account_once() {
    let mut ep0 = ControlTransfer::new(SetupRequest::decode([0x80, 6, 0, 2, 0, 0, 65, 0]));
    ep0.select_descriptor(&MyCfgDescr);
    for (start, end) in [(0, 64), (64, 65), (65, 65)] {
        let packet = ep0.stage_descriptor();
        assert_eq!(packet, &MyCfgDescr[start..end]);
        assert_eq!(ep0.advance_in(packet.len() as u16), (end - start) as u16);
    }
    assert!(ep0.finished());
}
