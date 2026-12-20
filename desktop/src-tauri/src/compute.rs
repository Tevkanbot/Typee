use std::{
    io::Read,
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::OnceLock,
};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    Security::Cryptography::{
        BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash, BCryptHashData, BCRYPT_HASH_HANDLE,
        BCRYPT_SHA256_ALG_HANDLE,
    },
    System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    },
};

pub(crate) const CREATE_NO_WINDOW: u32 = 0x08000000;
#[derive(Debug)]
pub(crate) struct Job(isize);

impl Job {
    pub(crate) fn attach(child: &Child) -> Result<Self, std::io::Error> {
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // The job owns the child even if the Typee process exits unexpectedly.
        let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if handle == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let job = Self(handle);
        let configured = unsafe {
            SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                std::mem::size_of_val(&limits) as u32,
            )
        };
        if configured == 0
            || unsafe { AssignProcessToJobObject(handle, child.as_raw_handle() as isize) } == 0
        {
            return Err(std::io::Error::last_os_error());
        }
        Ok(job)
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

pub(crate) fn root() -> PathBuf {
    std::env::var_os("TYPEE_COMPUTE_CACHE")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::user_data::data_dir().join("compute"))
}

pub(crate) fn has_file(path: &Path, bytes: u64) -> bool {
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.len() == bytes)
}

pub(crate) fn npu_detected() -> bool {
    static PRESENT: OnceLock<bool> = OnceLock::new();
    *PRESENT.get_or_init(|| {
        let Some(system) = std::env::var_os("SystemRoot") else {
            return false;
        };
        Command::new(PathBuf::from(system).join("System32/pnputil.exe"))
            .args([
                "/enum-devices",
                "/class",
                "ComputeAccelerator",
                "/connected",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .is_ok_and(|output| {
                output.status.success()
                    && String::from_utf8_lossy(&output.stdout).contains("VEN_1022&DEV_17F0")
            })
    })
}

pub(crate) fn verify_file(path: &Path, expected: &str) -> bool {
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    // CNG supplies hardware-accelerated SHA-256 even in an unoptimized
    // development build. The model stays on disk while hashing.
    let mut handle = std::ptr::null_mut();
    if unsafe {
        BCryptCreateHash(
            BCRYPT_SHA256_ALG_HANDLE,
            &mut handle,
            std::ptr::null_mut(),
            0,
            std::ptr::null(),
            0,
            0,
        )
    } != 0
    {
        return false;
    }
    struct Hash(BCRYPT_HASH_HANDLE);
    impl Drop for Hash {
        fn drop(&mut self) {
            unsafe { BCryptDestroyHash(self.0) };
        }
    }
    let hash = Hash(handle);
    let mut buffer = vec![0u8; 256 * 1024];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(len) => {
                if unsafe { BCryptHashData(hash.0, buffer.as_ptr(), len as u32, 0) } != 0 {
                    return false;
                }
            }
            Err(_) => return false,
        }
    }
    let mut digest = [0u8; 32];
    if unsafe { BCryptFinishHash(hash.0, digest.as_mut_ptr(), digest.len() as u32, 0) } != 0 {
        return false;
    }
    digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>()
        == expected
}
