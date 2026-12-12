pub const SONY: u16 = 0x054C;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    DualSense,
    DualShock4,
}

impl Model {
    pub fn from_product(product: u16) -> Option<Model> {
        match product {
            0x0CE6 | 0x0DF2 => Some(Model::DualSense),
            0x05C4 | 0x09CC | 0x0BA0 => Some(Model::DualShock4),
            _ => None,
        }
    }

    pub fn full_report_feature(self) -> (u8, usize) {
        match self {
            Model::DualSense => (0x05, 41),
            Model::DualShock4 => (0x02, 37),
        }
    }
}

pub const DPAD_UP: u16 = 0x0001;
pub const DPAD_DOWN: u16 = 0x0002;
pub const DPAD_LEFT: u16 = 0x0004;
pub const DPAD_RIGHT: u16 = 0x0008;
pub const START: u16 = 0x0010;
pub const BACK: u16 = 0x0020;
pub const LEFT_THUMB: u16 = 0x0040;
pub const RIGHT_THUMB: u16 = 0x0080;
pub const LEFT_SHOULDER: u16 = 0x0100;
pub const RIGHT_SHOULDER: u16 = 0x0200;
pub const GUIDE: u16 = 0x0400;
pub const A: u16 = 0x1000;
pub const B: u16 = 0x2000;
pub const X: u16 = 0x4000;
pub const Y: u16 = 0x8000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pad {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub thumb_lx: i16,
    pub thumb_ly: i16,
    pub thumb_rx: i16,
    pub thumb_ry: i16,
}

fn hat(value: u8) -> u16 {
    match value & 0x0F {
        0 => DPAD_UP,
        1 => DPAD_UP | DPAD_RIGHT,
        2 => DPAD_RIGHT,
        3 => DPAD_RIGHT | DPAD_DOWN,
        4 => DPAD_DOWN,
        5 => DPAD_DOWN | DPAD_LEFT,
        6 => DPAD_LEFT,
        7 => DPAD_LEFT | DPAD_UP,
        _ => 0,
    }
}

const BUTTONS: [(usize, u8, u16); 12] = [
    (0, 0x10, X),
    (0, 0x20, A),
    (0, 0x40, B),
    (0, 0x80, Y),
    (1, 0x01, LEFT_SHOULDER),
    (1, 0x02, RIGHT_SHOULDER),
    (1, 0x10, BACK),
    (1, 0x20, START),
    (1, 0x40, LEFT_THUMB),
    (1, 0x80, RIGHT_THUMB),
    (2, 0x01, GUIDE),
    (2, 0x02, BACK),
];

fn axis(value: u8, flip: bool) -> i16 {
    let centred = i32::from(value) * 257 - 32768;
    let v = if flip { -centred - 1 } else { centred };
    v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
}

pub fn parse(report: &[u8], model: Model, usb: bool) -> Option<Pad> {
    let (sticks, triggers, buttons) = match (report.first()?, model, usb) {
        (0x01, Model::DualSense, true) => (1, 5, 8),
        (0x31, Model::DualSense, false) => (2, 6, 9),
        (0x11, Model::DualShock4, false) => (3, 10, 7),
        (0x01, _, _) => (1, 8, 5),
        _ => return None,
    };
    let needed = (sticks + 4).max(triggers + 2).max(buttons + 3);
    if report.len() < needed {
        return None;
    }
    let bytes = &report[buttons..buttons + 3];
    let mut pressed = hat(bytes[0]);
    for (byte, bit, button) in BUTTONS {
        if bytes[byte] & bit != 0 {
            pressed |= button;
        }
    }
    Some(Pad {
        buttons: pressed,
        left_trigger: report[triggers],
        right_trigger: report[triggers + 1],
        thumb_lx: axis(report[sticks], false),
        thumb_ly: axis(report[sticks + 1], true),
        thumb_rx: axis(report[sticks + 2], false),
        thumb_ry: axis(report[sticks + 3], true),
    })
}

pub fn crc32(parts: &[&[u8]]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for part in parts {
        for &byte in *part {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
    }
    !crc
}

fn seal(report: &mut [u8]) {
    let end = report.len() - 4;
    let crc = crc32(&[&[0xA2], &report[..end]]);
    report[end..].copy_from_slice(&crc.to_le_bytes());
}

pub fn rumble_report(model: Model, usb: bool, strong: u8, weak: u8, seq: u8) -> Vec<u8> {
    match (model, usb) {
        (Model::DualShock4, true) => {
            let mut r = vec![0u8; 32];
            r[0] = 0x05;
            r[1] = 0x01;
            r[4] = weak;
            r[5] = strong;
            r
        }
        (Model::DualShock4, false) => {
            let mut r = vec![0u8; 78];
            r[0] = 0x11;
            r[1] = 0xC0;
            r[3] = 0x01;
            r[6] = weak;
            r[7] = strong;
            seal(&mut r);
            r
        }
        (Model::DualSense, usb) => {
            let (mut r, common) = if usb {
                (vec![0u8; 48], 1)
            } else {
                let mut r = vec![0u8; 78];
                r[1] = (seq & 0x0F) << 4;
                r[2] = 0x10;
                (r, 3)
            };
            r[0] = if usb { 0x02 } else { 0x31 };
            r[common] = 0x03;
            r[common + 2] = weak;
            r[common + 3] = strong;
            r[common + 38] = 0x04;
            if !usb {
                seal(&mut r);
            }
            r
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_come_from_the_product_id() {
        assert_eq!(Model::from_product(0x0CE6), Some(Model::DualSense));
        assert_eq!(Model::from_product(0x0DF2), Some(Model::DualSense));
        assert_eq!(Model::from_product(0x05C4), Some(Model::DualShock4));
        assert_eq!(Model::from_product(0x09CC), Some(Model::DualShock4));
        assert_eq!(Model::from_product(0x1234), None);
    }

    #[test]
    fn axes_are_centred_and_y_points_up() {
        assert_eq!(axis(0, false), i16::MIN);
        assert_eq!(axis(255, false), i16::MAX);
        assert_eq!(axis(0, true), i16::MAX);
        assert_eq!(axis(255, true), i16::MIN);
        assert!(axis(128, false).abs() < 300);
        assert!(axis(128, true).abs() < 300);
    }

    fn idle(len: usize) -> Vec<u8> {
        let mut r = vec![0u8; len];
        r[0] = 0x01;
        r
    }

    #[test]
    fn dualsense_usb_report() {
        let mut r = idle(64);
        r[1..5].copy_from_slice(&[128, 0, 255, 128]);
        r[5] = 200;
        r[6] = 10;
        r[8] = 0x20 | 0x02;
        r[9] = 0x20 | 0x01;
        r[10] = 0x01;
        let pad = parse(&r, Model::DualSense, true).unwrap();
        assert_eq!(pad.buttons, A | DPAD_RIGHT | START | LEFT_SHOULDER | GUIDE);
        assert_eq!((pad.left_trigger, pad.right_trigger), (200, 10));
        assert_eq!(pad.thumb_ly, i16::MAX);
        assert_eq!(pad.thumb_rx, i16::MAX);
    }

    #[test]
    fn dualsense_bluetooth_full_report() {
        let mut r = vec![0u8; 78];
        r[0] = 0x31;
        r[2..6].copy_from_slice(&[128, 128, 128, 255]);
        r[6] = 255;
        r[9] = 0x80 | 0x08;
        let pad = parse(&r, Model::DualSense, false).unwrap();
        assert_eq!(pad.buttons, Y);
        assert_eq!(pad.left_trigger, 255);
        assert_eq!(pad.thumb_ry, i16::MIN);
    }

    #[test]
    fn dualshock4_usb_and_short_bluetooth_reports() {
        let mut r = idle(64);
        r[1..5].copy_from_slice(&[0, 128, 128, 128]);
        r[5] = 0x40 | 0x08;
        r[6] = 0x80;
        r[7] = 0x02;
        r[8] = 5;
        r[9] = 250;
        for usb in [true, false] {
            let pad = parse(&r, Model::DualShock4, usb).unwrap();
            assert_eq!(pad.buttons, B | RIGHT_THUMB | BACK);
            assert_eq!((pad.left_trigger, pad.right_trigger), (5, 250));
            assert_eq!(pad.thumb_lx, i16::MIN);
        }
        assert!(parse(&r, Model::DualSense, false).is_some());
    }

    #[test]
    fn dualshock4_bluetooth_full_report() {
        let mut r = vec![0u8; 78];
        r[0] = 0x11;
        r[3..7].copy_from_slice(&[128, 128, 128, 128]);
        r[7] = 0x10 | 0x06;
        r[10] = 77;
        let pad = parse(&r, Model::DualShock4, false).unwrap();
        assert_eq!(pad.buttons, X | DPAD_LEFT);
        assert_eq!(pad.left_trigger, 77);
    }

    #[test]
    fn other_and_short_reports_are_skipped() {
        assert_eq!(parse(&[], Model::DualSense, true), None);
        assert_eq!(parse(&[0x01, 1, 2], Model::DualSense, true), None);
        assert_eq!(parse(&[0x05; 64], Model::DualShock4, true), None);
        assert_eq!(parse(&[0x31; 78], Model::DualSense, true), None);
    }

    #[test]
    fn crc32_matches_the_standard_check_value() {
        assert_eq!(crc32(&[b"123456789"]), 0xCBF4_3926);
        assert_eq!(crc32(&[b"1234", b"56789"]), 0xCBF4_3926);
    }

    #[test]
    fn rumble_reports_carry_the_motors() {
        let r = rumble_report(Model::DualShock4, true, 200, 50, 0);
        assert_eq!((r.len(), r[0], r[4], r[5]), (32, 0x05, 50, 200));
        let r = rumble_report(Model::DualSense, true, 200, 50, 0);
        assert_eq!(
            (r.len(), r[0], r[3], r[4], r[39]),
            (48, 0x02, 50, 200, 0x04)
        );
        for (model, id) in [(Model::DualSense, 0x31), (Model::DualShock4, 0x11)] {
            let r = rumble_report(model, false, 9, 8, 3);
            assert_eq!((r.len(), r[0]), (78, id));
            let crc = crc32(&[&[0xA2], &r[..74]]);
            assert_eq!(r[74..], crc.to_le_bytes());
        }
    }
}
