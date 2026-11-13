//! Controller GUIDs per platform.
//!
//! SDL builds its GUID from the driver, the bus, the vendor, the product and the device name;
//! they are not the same on Windows and macOS. The Windows values below are the ones already
//! used by the adapters' tests. The macOS column is left empty on purpose: capture it on the
//! Mac with the E2 GUID dump tool (`gu-app` pads dump) for each controller, never invent it.

/// A controller family and its known GUIDs, when they have been captured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownPadGuid {
    /// Stable family name (`xbox360`, `switch-pro`…).
    pub family: &'static str,
    /// SDL's name for the controller.
    pub name: &'static str,
    pub vendor: u16,
    pub product: u16,
    /// GUID with SDL's RawInput driver allowed (xemu, RPCS3, Azahar, Cemu, Ryujinx).
    pub windows_raw: Option<&'static str>,
    /// GUID with RawInput off (XInput driver): Eden.
    pub windows_xinput: Option<&'static str>,
    /// GUID on macOS. Empty until captured on the Mac: `TODO(Wabfall)` in the table.
    pub macos_raw: Option<&'static str>,
}

pub static KNOWN_GUIDS: &[KnownPadGuid] = &[
    KnownPadGuid {
        family: "xbox360",
        name: "Xbox 360 Controller",
        vendor: 0x045e,
        product: 0x028e,
        windows_raw: Some("030000005e0400008e02000000007200"),
        windows_xinput: Some("030012345e0400008e02000014017801"),
        // TODO(Wabfall): capture on the Mac with the E2 GUID dump tool.
        macos_raw: None,
    },
    KnownPadGuid {
        family: "switch-pro",
        name: "Nintendo Switch Pro Controller",
        vendor: 0x057e,
        product: 0x2009,
        windows_raw: Some("0300b7e67e0500000920000000006803"),
        windows_xinput: Some("0300b7e67e0500000920000000006803"),
        // TODO(Wabfall): capture on the Mac with the E2 GUID dump tool.
        macos_raw: None,
    },
];

/// The macOS GUID of a controller, once it has been captured.
pub fn macos_guid(vendor: u16, product: u16) -> Option<&'static str> {
    KNOWN_GUIDS
        .iter()
        .find(|g| g.vendor == vendor && g.product == product)
        .and_then(|g| g.macos_raw)
}

/// The controller family of a vendor/product pair.
pub fn family(vendor: u16, product: u16) -> Option<&'static str> {
    KNOWN_GUIDS
        .iter()
        .find(|g| g.vendor == vendor && g.product == product)
        .map(|g| g.family)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_values_are_the_ones_the_adapters_use() {
        let xbox = KNOWN_GUIDS.iter().find(|g| g.family == "xbox360").unwrap();
        assert_eq!(xbox.windows_raw, Some("030000005e0400008e02000000007200"));
        assert_eq!(
            xbox.windows_xinput,
            Some("030012345e0400008e02000014017801")
        );

        let pro = KNOWN_GUIDS
            .iter()
            .find(|g| g.family == "switch-pro")
            .unwrap();
        assert_eq!(pro.windows_raw, Some("0300b7e67e0500000920000000006803"));
    }

    #[test]
    fn macos_guids_are_not_guessed() {
        for g in KNOWN_GUIDS {
            assert!(
                g.macos_raw.is_none(),
                "{}: macOS GUID must be captured on the Mac, not guessed",
                g.family
            );
            assert_eq!(macos_guid(g.vendor, g.product), None);
        }
    }

    #[test]
    fn lookup_by_vendor_product() {
        assert_eq!(family(0x045e, 0x028e), Some("xbox360"));
        assert_eq!(family(0x057e, 0x2009), Some("switch-pro"));
        assert_eq!(family(0x1234, 0x5678), None);
    }
}
