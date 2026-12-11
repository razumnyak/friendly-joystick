//! Read-only PnP inspection. A proven physical bus path may be enrolled while outputs exist.
//! Unknown/opaque paths do not grant permission to enroll newly appearing devices.
use windows_sys::Win32::Devices::{
    DeviceAndDriverInstallation::{
        CM_Get_DevNode_PropertyW, CM_Get_Device_IDW, CM_Get_Device_Interface_PropertyW,
        CM_Get_Parent, CM_Locate_DevNodeW,
    },
    Properties::{
        DEVPKEY_Device_ContainerId, DEVPKEY_Device_InstanceId, DEVPROP_TYPE_GUID,
        DEVPROP_TYPE_STRING,
    },
};
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Physical,
    Virtual,
    Unknown,
}
pub fn instance_id(path: &str) -> Option<String> {
    let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
    let mut id = [0u16; 512];
    let mut bytes = (id.len() * 2) as u32;
    let mut kind = 0u32;
    if unsafe {
        CM_Get_Device_Interface_PropertyW(
            wide.as_ptr(),
            &DEVPKEY_Device_InstanceId,
            &mut kind,
            id.as_mut_ptr().cast(),
            &mut bytes,
            0,
        )
    } != 0
        || kind != DEVPROP_TYPE_STRING
    {
        return None;
    }
    let end = id.iter().position(|v| *v == 0)?;
    if end == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&id[..end]))
}
pub fn origin(path: &str) -> Origin {
    let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
    let mut id = [0u16; 512];
    let mut bytes = (id.len() * 2) as u32;
    let mut kind = 0u32;
    unsafe {
        if CM_Get_Device_Interface_PropertyW(
            wide.as_ptr(),
            &DEVPKEY_Device_InstanceId,
            &mut kind,
            id.as_mut_ptr().cast(),
            &mut bytes,
            0,
        ) != 0
            || kind != DEVPROP_TYPE_STRING
        {
            return Origin::Unknown;
        }
        let mut node = 0u32;
        if CM_Locate_DevNodeW(&mut node, id.as_mut_ptr(), 0) != 0 {
            return Origin::Unknown;
        }
        let mut physical = false;
        for _ in 0..24 {
            id.fill(0);
            if CM_Get_Device_IDW(node, id.as_mut_ptr(), id.len() as u32, 0) != 0 {
                return Origin::Unknown;
            }
            let end = id.iter().position(|v| *v == 0).unwrap_or(id.len());
            let name = String::from_utf16_lossy(&id[..end]).to_ascii_uppercase();
            if name.contains("HIDMAESTRO")
                || name.contains("HM_000")
                || name.contains("USBIP")
                || name.contains("VIRTUAL")
                || name.contains("VIGEM")
            {
                return Origin::Virtual;
            }
            if name.starts_with("USB\\VID_")
                || name.starts_with("BTHENUM\\")
                || name.starts_with("BTHLEDEVICE\\")
            {
                physical = true;
            }
            let mut parent = 0u32;
            if CM_Get_Parent(&mut parent, node, 0) != 0 {
                return if physical {
                    Origin::Physical
                } else {
                    Origin::Unknown
                };
            }
            if parent == node {
                return Origin::Unknown;
            }
            node = parent;
        }
        Origin::Unknown
    }
}

/// Container IDs group device interfaces. They are not proof of identity across transports.
pub fn container_id(instance: &str) -> Option<String> {
    let mut wide: Vec<u16> = instance.encode_utf16().chain(Some(0)).collect();
    let mut node = 0;
    let mut kind = 0;
    let mut guid: windows_sys::core::GUID = unsafe { std::mem::zeroed() };
    let mut size = 16;
    unsafe {
        if CM_Locate_DevNodeW(&mut node, wide.as_mut_ptr(), 0) != 0 {
            return None;
        }
        if CM_Get_DevNode_PropertyW(
            node,
            &DEVPKEY_Device_ContainerId,
            &mut kind,
            (&mut guid as *mut windows_sys::core::GUID).cast(),
            &mut size,
            0,
        ) != 0
            || kind != DEVPROP_TYPE_GUID
            || size != 16
        {
            return None;
        }
    }
    // Exclude the null and system containers. Never group unrelated devices by these values.
    if (guid.data1 == 0 && guid.data2 == 0 && guid.data3 == 0 && guid.data4 == [0; 8])
        || (guid.data1 == 0 && guid.data2 == 0 && guid.data3 == 0 && guid.data4 == [255; 8])
    {
        return None;
    }
    Some(format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        guid.data1,
        guid.data2,
        guid.data3,
        guid.data4[0],
        guid.data4[1],
        guid.data4[2],
        guid.data4[3],
        guid.data4[4],
        guid.data4[5],
        guid.data4[6],
        guid.data4[7]
    ))
}
