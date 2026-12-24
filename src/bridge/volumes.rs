//! The volumes of Windows.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::{io, iter, mem, ptr};

use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::Storage::FileSystem::{
    BusTypeUsb, CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, GetDriveTypeW, GetLogicalDrives,
    OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::{
    IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, STORAGE_DEVICE_DESCRIPTOR,
    STORAGE_PROPERTY_QUERY, StorageDeviceProperty,
};
use windows_sys::Win32::System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE};

/// The letters of the volumes that are not in the computer.
pub fn plugged() -> io::Result<Vec<char>> {
    // SAFETY: it takes nothing.
    let mask = unsafe { GetLogicalDrives() };
    if mask == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(('A'..='Z')
        .enumerate()
        .filter(|(place, letter)| mask & (1 << place) != 0 && is_plugged(*letter))
        .map(|(_, letter)| letter)
        .collect())
}

fn is_plugged(letter: char) -> bool {
    let root = wide(&format!("{letter}:\\"));
    // SAFETY: the path ends with a zero.
    match unsafe { GetDriveTypeW(root.as_ptr()) } {
        DRIVE_REMOVABLE => true,
        // As a hard disk in a box of its own is.
        DRIVE_FIXED => is_usb(letter).unwrap_or_default(),
        _ => false,
    }
}

fn is_usb(letter: char) -> io::Result<bool> {
    let volume = wide(&format!(r"\\.\{letter}:"));
    // SAFETY: the path ends with a zero, and nothing else is given.
    let volume = unsafe {
        CreateFileW(
            volume.as_ptr(),
            // Enough to ask what it is.
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            ptr::null(),
            OPEN_EXISTING,
            0,
            ptr::null_mut(),
        )
    };
    if volume == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle was just opened, and nothing else closes it.
    let volume = unsafe { OwnedHandle::from_raw_handle(volume) };
    let question = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let mut answer = STORAGE_DEVICE_DESCRIPTOR::default();
    let mut length = 0;
    // SAFETY: both structures are given with their size, and outlive the call.
    // An answer that is longer, with the name of the device, is cut there.
    let is_answered = unsafe {
        DeviceIoControl(
            volume.as_raw_handle(),
            IOCTL_STORAGE_QUERY_PROPERTY,
            ptr::from_ref(&question).cast(),
            size_of_u32::<STORAGE_PROPERTY_QUERY>(),
            ptr::from_mut(&mut answer).cast(),
            size_of_u32::<STORAGE_DEVICE_DESCRIPTOR>(),
            &mut length,
            ptr::null_mut(),
        )
    };
    if is_answered == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(answer.BusType == BusTypeUsb)
}

const fn size_of_u32<T>() -> u32 {
    mem::size_of::<T>() as u32
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(iter::once(0)).collect()
}
