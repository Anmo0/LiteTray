//! Monitor name from an EDID block (descriptor tag 0xFC), e.g. "ZOWIE XL LCD".

pub fn monitor_name(edid: &[u8]) -> Option<String> {
    if edid.len() < 128 {
        return None;
    }
    for start in [54usize, 72, 90, 108] {
        let d = &edid[start..start + 18];
        if d[0] == 0 && d[1] == 0 && d[2] == 0 && d[3] == 0xFC {
            let raw = &d[5..18];
            let end = raw.iter().position(|&b| b == 0x0A || b == 0).unwrap_or(raw.len());
            let s = String::from_utf8_lossy(&raw[..end]).trim().to_string();
            return (!s.is_empty()).then_some(s);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edid_with(desc_at: usize, name: &[u8]) -> Vec<u8> {
        let mut e = vec![0u8; 128];
        e[desc_at + 3] = 0xFC;
        let mut field = [0x20u8; 13];
        field[..name.len()].copy_from_slice(name);
        if name.len() < 13 {
            field[name.len()] = 0x0A;
        }
        e[desc_at + 5..desc_at + 18].copy_from_slice(&field);
        e
    }

    #[test]
    fn finds_name_in_any_descriptor() {
        assert_eq!(monitor_name(&edid_with(90, b"VG27AQ3A")).as_deref(), Some("VG27AQ3A"));
        assert_eq!(monitor_name(&edid_with(54, b"ZOWIE XL LCD")).as_deref(), Some("ZOWIE XL LCD"));
        assert_eq!(monitor_name(&edid_with(108, b"THIRTEENCHARS")).as_deref(), Some("THIRTEENCHARS"));
    }

    #[test]
    fn none_without_descriptor_or_when_short() {
        assert_eq!(monitor_name(&[0u8; 128]), None);
        assert_eq!(monitor_name(&[0u8; 20]), None);
    }
}
