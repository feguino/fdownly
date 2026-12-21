use crate::Error;
use std::{ffi::CString, num::NonZeroU32, str::FromStr};

#[derive(Debug, Clone)]
pub struct BindDevice {
    #[allow(unused)]
    index: NonZeroU32,
    #[allow(unused)]
    name: CString,
}

impl BindDevice {
    #[cfg(not(windows))]
    pub fn new_from_name(name: &str) -> crate::Result<Self> {
        let name = CString::new(name).map_err(|_| Error::BindDeviceInvalid)?;

        let index = unsafe { libc::if_nametoindex(name.as_ptr()) };
        let index = NonZeroU32::new(index)
            .ok_or_else(|| Error::BindDeviceInvalidError(std::io::Error::last_os_error()))?;
        Ok(Self { index, name })
    }

    #[cfg(windows)]
    pub fn new_from_name(name: &str) -> crate::Result<Self> {
        use network_interface::{NetworkInterface, NetworkInterfaceConfig};
        // The friendly name, as in "Wi-Fi".
        let index = NetworkInterface::show()
            .map_err(|e| Error::BindDeviceInvalidError(std::io::Error::other(e)))?
            .into_iter()
            .find(|nic| nic.name == name)
            .and_then(|nic| NonZeroU32::new(nic.index))
            .ok_or(Error::BindDeviceInvalid)?;
        let name = CString::new(name).map_err(|_| Error::BindDeviceInvalid)?;
        Ok(Self { index, name })
    }

    pub fn index(&self) -> NonZeroU32 {
        self.index
    }

    pub fn name(&self) -> &str {
        // We constructed from a string so this can't fail
        unsafe { std::str::from_utf8_unchecked(self.name.to_bytes()) }
    }

    #[cfg(target_os = "macos")]
    pub fn bind_sref(&self, sref: &socket2::Socket, is_v6: bool) -> crate::Result<()> {
        if is_v6 {
            sref.bind_device_by_index_v6(Some(self.index))
                .map_err(Error::BindDeviceSetDeviceError)
        } else {
            sref.bind_device_by_index_v4(Some(self.index))
                .map_err(Error::BindDeviceSetDeviceError)
        }
    }

    #[cfg(not(any(target_os = "macos", windows)))]
    pub fn bind_sref(&self, sref: &socket2::Socket, _is_v6: bool) -> crate::Result<()> {
        let name = self.name.as_bytes_with_nul();
        sref.bind_device(Some(name))
            .map_err(Error::BindDeviceSetDeviceError)
    }

    #[cfg(windows)]
    pub fn bind_sref(&self, sref: &socket2::Socket, is_v6: bool) -> crate::Result<()> {
        use std::os::windows::io::AsRawSocket;
        const IPPROTO_IP: libc::c_int = 0;
        const IPPROTO_IPV6: libc::c_int = 41;
        // IP_UNICAST_IF and IPV6_UNICAST_IF: one number, two byte orders.
        const UNICAST_IF: libc::c_int = 31;
        let set = |level, value: u32| {
            // SAFETY: the socket is open for as long as `sref` is borrowed, and
            // the option is a DWORD.
            let result = unsafe {
                libc::setsockopt(
                    sref.as_raw_socket() as libc::SOCKET,
                    level,
                    UNICAST_IF,
                    (&raw const value).cast(),
                    size_of::<u32>() as libc::c_int,
                )
            };
            if result == 0 {
                Ok(())
            } else {
                Err(Error::BindDeviceSetDeviceError(
                    std::io::Error::last_os_error(),
                ))
            }
        };
        if is_v6 {
            set(IPPROTO_IPV6, self.index.get())?;
        }
        // Also on an IPv6 socket: a dual-stack one sends IPv4 too.
        set(IPPROTO_IP, self.index.get().to_be())
    }
}

impl FromStr for BindDevice {
    type Err = crate::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new_from_name(s)
    }
}
