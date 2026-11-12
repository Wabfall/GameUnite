//! Physical network interfaces of this host, for Wake-on-LAN (Task 5).

/// Uppercase `AA:BB:CC:DD:EE:FF`, one per interface with a six-byte address.
#[cfg(windows)]
pub fn macs() -> Vec<String> {
    use windows::Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
        GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows::Win32::Networking::WinSock::AF_UNSPEC;

    const ERROR_BUFFER_OVERFLOW: u32 = 111;
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let family = AF_UNSPEC.0 as u32;
    let mut size = 0u32;
    let first = unsafe { GetAdaptersAddresses(family, flags, None, None, &mut size) };
    if first != ERROR_BUFFER_OVERFLOW || size == 0 {
        return Vec::new();
    }
    let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
    let result = unsafe {
        GetAdaptersAddresses(
            family,
            flags,
            None,
            Some(buffer.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
            &mut size,
        )
    };
    if result != 0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut current = buffer.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    while !current.is_null() {
        let adapter = unsafe { &*current };
        if adapter.PhysicalAddressLength == 6 {
            let bytes = &adapter.PhysicalAddress[..6];
            if bytes.iter().any(|b| *b != 0) {
                let mac = bytes
                    .iter()
                    .map(|b| format!("{b:02X}"))
                    .collect::<Vec<_>>()
                    .join(":");
                if !out.contains(&mac) {
                    out.push(mac);
                }
            }
        }
        current = adapter.Next;
    }
    out
}

#[cfg(not(windows))]
pub fn macs() -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mac_is_a_valid_address() {
        for mac in macs() {
            assert_eq!(mac.len(), 17, "{mac}");
            assert!(gu_link::wake::parse_mac(&mac).is_ok(), "{mac}");
        }
    }
}
