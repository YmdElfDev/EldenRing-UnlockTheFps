use std::{fmt, ptr, slice};

use crate::windows;

const IMAGE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;
const MAX_SECTION_COUNT: usize = 96;

const FRAMELOCK_PRIMARY: &[Option<u8>] = &[
    Some(0xC7),
    Some(0x43),
    Some(0x1C),
    Some(0x89),
    Some(0x88),
    Some(0x88),
    Some(0x3C),
    Some(0xEB),
];
const FRAMELOCK_PRIMARY_PATCH_OFFSET: usize = 3;

const FRAMELOCK_FUZZY: &[Option<u8>] = &[
    Some(0x89),
    Some(0x73),
    None,
    Some(0xC7),
    None,
    None,
    None,
    None,
    None,
    None,
    Some(0xEB),
    None,
    Some(0x89),
    Some(0x73),
];
const FRAMELOCK_FUZZY_PATCH_OFFSET: usize = 6;

const HERTZ_LOCK: &[Option<u8>] = &[
    Some(0xEB),
    None,
    Some(0xC7),
    None,
    None,
    Some(0x3C),
    Some(0x00),
    Some(0x00),
    Some(0x00),
    Some(0xC7),
    None,
    None,
    Some(0x01),
    Some(0x00),
    Some(0x00),
    Some(0x00),
];
const HERTZ_LOCK_PATCH_OFFSET: usize = 5;

#[derive(Debug)]
pub enum PatchError {
    NotReady(&'static str),
    InvalidImage(String),
    Ambiguous(&'static str, usize),
    UnexpectedValue(&'static str, u32),
    Write(String),
}

impl PatchError {
    pub fn retryable(&self) -> bool {
        matches!(self, Self::NotReady(_))
    }
}

impl fmt::Display for PatchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotReady(name) => write!(formatter, "{name} pattern was not found"),
            Self::InvalidImage(message) => write!(formatter, "invalid executable image: {message}"),
            Self::Ambiguous(name, count) => {
                write!(formatter, "{name} pattern matched {count} locations")
            }
            Self::UnexpectedValue(name, bits) => {
                write!(formatter, "{name} contained unexpected bits 0x{bits:08X}")
            }
            Self::Write(message) => formatter.write_str(message),
        }
    }
}

pub struct PatchResult {
    pub frame_rva: usize,
    pub previous_framerate: f32,
    pub refresh_rva: Option<usize>,
}

struct Section {
    address: *mut u8,
    length: usize,
}

pub unsafe fn apply(
    target_framerate: u32,
    unlock_refresh_rate: bool,
) -> Result<PatchResult, PatchError> {
    let module = unsafe { windows::main_module() }.map_err(PatchError::InvalidImage)?;
    let base = module.cast::<u8>();
    let sections = unsafe { executable_sections(base) }?;

    let (frame_address, frame_patch_offset) =
        unsafe { locate_framelock(&sections) }?.ok_or(PatchError::NotReady("frame lock"))?;
    let frame_value_address = unsafe { frame_address.add(frame_patch_offset) };
    let previous_frametime = unsafe { ptr::read_unaligned(frame_value_address.cast::<f32>()) };
    if !previous_frametime.is_finite() || !(0.0005..=0.2).contains(&previous_frametime) {
        return Err(PatchError::UnexpectedValue(
            "frame lock",
            previous_frametime.to_bits(),
        ));
    }
    let previous_framerate = 1.0 / previous_frametime;

    let target_frametime = 1.0f32 / target_framerate as f32;
    unsafe { windows::write_memory(frame_value_address, &target_frametime.to_le_bytes()) }
        .map_err(PatchError::Write)?;

    let written_frametime = unsafe { ptr::read_unaligned(frame_value_address.cast::<f32>()) };
    if written_frametime.to_bits() != target_frametime.to_bits() {
        return Err(PatchError::Write(
            "frame lock patch did not pass read-back verification".to_owned(),
        ));
    }

    let refresh_rva = if unlock_refresh_rate {
        match unsafe { locate_unique(&sections, HERTZ_LOCK, "60 Hz lock") }? {
            Some(address) => {
                let value_address = unsafe { address.add(HERTZ_LOCK_PATCH_OFFSET) };
                unsafe { windows::write_memory(value_address, &0u32.to_le_bytes()) }
                    .map_err(PatchError::Write)?;
                let written_value = unsafe { ptr::read_unaligned(value_address.cast::<u32>()) };
                if written_value != 0 {
                    return Err(PatchError::Write(
                        "60 Hz patch did not pass read-back verification".to_owned(),
                    ));
                }
                Some(value_address as usize - base as usize)
            }
            None => None,
        }
    } else {
        None
    };

    Ok(PatchResult {
        frame_rva: frame_value_address as usize - base as usize,
        previous_framerate,
        refresh_rva,
    })
}

unsafe fn locate_framelock(sections: &[Section]) -> Result<Option<(*mut u8, usize)>, PatchError> {
    if let Some(address) =
        unsafe { locate_unique(sections, FRAMELOCK_PRIMARY, "frame lock (primary)") }?
    {
        return Ok(Some((address, FRAMELOCK_PRIMARY_PATCH_OFFSET)));
    }

    unsafe { locate_unique(sections, FRAMELOCK_FUZZY, "frame lock (fuzzy)") }
        .map(|address| address.map(|address| (address, FRAMELOCK_FUZZY_PATCH_OFFSET)))
}

unsafe fn locate_unique(
    sections: &[Section],
    pattern: &[Option<u8>],
    name: &'static str,
) -> Result<Option<*mut u8>, PatchError> {
    let mut result = None;
    let mut count = 0usize;

    for section in sections {
        let bytes = unsafe { slice::from_raw_parts(section.address, section.length) };
        for offset in find_offsets(bytes, pattern) {
            count += 1;
            if result.is_none() {
                result = Some(unsafe { section.address.add(offset) });
            }
        }
    }

    if count > 1 {
        Err(PatchError::Ambiguous(name, count))
    } else {
        Ok(result)
    }
}

fn find_offsets(data: &[u8], pattern: &[Option<u8>]) -> Vec<usize> {
    if pattern.is_empty() || data.len() < pattern.len() {
        return Vec::new();
    }

    data.windows(pattern.len())
        .enumerate()
        .filter_map(|(offset, window)| {
            pattern
                .iter()
                .zip(window)
                .all(|(expected, actual)| expected.is_none_or(|expected| expected == *actual))
                .then_some(offset)
        })
        .collect()
}

unsafe fn executable_sections(base: *mut u8) -> Result<Vec<Section>, PatchError> {
    let dos_signature = unsafe { read_u16(base, 0) };
    if dos_signature != 0x5A4D {
        return Err(PatchError::InvalidImage("missing MZ signature".to_owned()));
    }

    let nt_offset = unsafe { read_u32(base, 0x3C) } as usize;
    if !(0x40..=0x10_0000).contains(&nt_offset) {
        return Err(PatchError::InvalidImage(
            "invalid PE header offset".to_owned(),
        ));
    }
    if unsafe { read_u32(base, nt_offset) } != 0x0000_4550 {
        return Err(PatchError::InvalidImage("missing PE signature".to_owned()));
    }

    let section_count = unsafe { read_u16(base, nt_offset + 6) } as usize;
    if section_count == 0 || section_count > MAX_SECTION_COUNT {
        return Err(PatchError::InvalidImage(format!(
            "invalid section count {section_count}"
        )));
    }

    let optional_header_size = unsafe { read_u16(base, nt_offset + 20) } as usize;
    let optional_header = nt_offset + 24;
    if optional_header_size < 64 || unsafe { read_u16(base, optional_header) } != 0x20B {
        return Err(PatchError::InvalidImage(
            "expected a PE32+ optional header".to_owned(),
        ));
    }

    let image_size = unsafe { read_u32(base, optional_header + 56) } as usize;
    if image_size == 0 {
        return Err(PatchError::InvalidImage("image size is zero".to_owned()));
    }

    let section_table = optional_header + optional_header_size;
    let mut sections = Vec::new();
    for index in 0..section_count {
        let header = section_table + index * 40;
        let virtual_size = unsafe { read_u32(base, header + 8) } as usize;
        let virtual_address = unsafe { read_u32(base, header + 12) } as usize;
        let raw_size = unsafe { read_u32(base, header + 16) } as usize;
        let characteristics = unsafe { read_u32(base, header + 36) };

        if characteristics & IMAGE_SCN_MEM_EXECUTE == 0 || virtual_address >= image_size {
            continue;
        }

        let length = virtual_size.max(raw_size).min(image_size - virtual_address);
        if length != 0 {
            sections.push(Section {
                address: unsafe { base.add(virtual_address) },
                length,
            });
        }
    }

    if sections.is_empty() {
        Err(PatchError::InvalidImage(
            "no executable sections were found".to_owned(),
        ))
    } else {
        Ok(sections)
    }
}

unsafe fn read_u16(base: *mut u8, offset: usize) -> u16 {
    unsafe { ptr::read_unaligned(base.add(offset).cast::<u16>()) }
}

unsafe fn read_u32(base: *mut u8, offset: usize) -> u32 {
    unsafe { ptr::read_unaligned(base.add(offset).cast::<u32>()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scanner_supports_wildcards_and_last_possible_offset() {
        let data = [0x00, 0xC7, 0x43, 0x1C, 0x89, 0x88, 0x88, 0x3C, 0xEB];
        assert_eq!(find_offsets(&data, FRAMELOCK_PRIMARY), vec![1]);
    }

    #[test]
    fn primary_signature_does_not_match_other_frame_constants() {
        let data = [0xC7, 0x43, 0x1C, 0x89, 0x88, 0x08, 0x3C, 0xEB];
        assert!(find_offsets(&data, FRAMELOCK_PRIMARY).is_empty());
    }

    #[test]
    fn scanner_returns_every_match_for_ambiguity_checks() {
        let data = [0xEB, 0x01, 0xEB, 0x02];
        let pattern = [Some(0xEB), None];
        assert_eq!(find_offsets(&data, &pattern), vec![0, 2]);
    }

    #[test]
    fn scanner_handles_short_data() {
        assert!(find_offsets(&[0xC7], FRAMELOCK_PRIMARY).is_empty());
    }

    #[test]
    fn elden_ring_1_16_2_and_1_17_frame_context_targets_the_same_frametime() {
        // This basic block is byte-for-byte identical in eldenring.exe 2.6.2.0 and 2.7.0.0.
        // The executable update moved it by 0x1E00 RVA without changing its control flow.
        let context = [
            0x02, 0x00, 0x00, 0xE9, 0x90, 0x00, 0x00, 0x00, 0xC7, 0x43, 0x18, 0x02, 0x00, 0x00,
            0x00, 0xC7, 0x43, 0x1C, 0x89, 0x88, 0x08, 0x3D, 0xEB, 0x79, 0x89, 0x73, 0x18, 0xC7,
            0x43, 0x1C, 0x89, 0x88, 0x88, 0x3C, 0xEB, 0x6D, 0x89, 0x73, 0x18, 0xEB, 0xC7, 0x89,
            0x73, 0x18, 0xC7, 0x43, 0x1C, 0x89, 0x88, 0x08, 0x3D, 0xEB, 0x5C, 0xC7, 0x43, 0x1C,
            0x61, 0x0B, 0x36, 0x3B, 0xEB, 0x4F,
        ];

        let primary = find_offsets(&context, FRAMELOCK_PRIMARY);
        let fuzzy = find_offsets(&context, FRAMELOCK_FUZZY);
        assert_eq!(primary, vec![27]);
        assert_eq!(fuzzy, vec![24]);

        let primary_target = primary[0] + FRAMELOCK_PRIMARY_PATCH_OFFSET;
        let fuzzy_target = fuzzy[0] + FRAMELOCK_FUZZY_PATCH_OFFSET;
        assert_eq!(primary_target, fuzzy_target);
        let bits = u32::from_le_bytes(
            context[primary_target..primary_target + 4]
                .try_into()
                .unwrap(),
        );
        assert_eq!(bits, 0x3C88_8889);
        assert!((1.0 / f32::from_bits(bits) - 60.0).abs() < 0.001);
    }

    #[test]
    fn elden_ring_1_16_2_and_1_17_refresh_context_targets_the_numerator() {
        // Both executable versions use this fallback DXGI refresh-rate fraction: 60 / 1 Hz.
        let context = [
            0x01, 0x00, 0x00, 0x74, 0x15, 0x39, 0x8B, 0x50, 0x01, 0x00, 0x00, 0x76, 0x0D, 0x48,
            0x8B, 0x83, 0x4C, 0x01, 0x00, 0x00, 0x48, 0x89, 0x45, 0xEF, 0xEB, 0x0E, 0xC7, 0x45,
            0xEF, 0x3C, 0x00, 0x00, 0x00, 0xC7, 0x45, 0xF3, 0x01, 0x00, 0x00, 0x00, 0x8B, 0x87,
            0xBC, 0x0E, 0x00, 0x00, 0x44, 0x8B, 0xB3, 0x54, 0x01, 0x00, 0x00, 0x45, 0x85, 0xF6,
            0x0F, 0x10, 0x83, 0x44, 0x01, 0x00, 0x00, 0x44,
        ];

        let matches = find_offsets(&context, HERTZ_LOCK);
        assert_eq!(matches, vec![24]);
        let numerator = matches[0] + HERTZ_LOCK_PATCH_OFFSET;
        assert_eq!(
            u32::from_le_bytes(context[numerator..numerator + 4].try_into().unwrap()),
            60
        );
        assert_eq!(
            u32::from_le_bytes(context[numerator + 7..numerator + 11].try_into().unwrap()),
            1
        );
    }
}
