use super::{Result, check_digest, err};
use std::{
    fs::File,
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::Path,
    sync::Mutex,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ID_INFO, FILE_SHARE_READ, FileIdInfo, GetFileInformationByHandleEx,
};

type Identity = (u64, [u8; 16]);

fn identity(file: &File) -> Option<Identity> {
    let mut info = FILE_ID_INFO::default();
    // SAFETY: the handle is borrowed and the output has the exact requested type and size.
    let ok = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileIdInfo,
            (&raw mut info).cast(),
            size_of::<FILE_ID_INFO>() as u32,
        )
    };
    (ok != 0 && info.FileId.Identifier != [0; 16])
        .then_some((info.VolumeSerialNumber, info.FileId.Identifier))
}

// Each slot has a single compile-time digest. Keep the verified file open
// without write or delete sharing. Never trust path or timestamps alone.
pub(super) fn verify(path: &Path, hash: &str, probe: bool) -> Result<()> {
    static SLOTS: [Mutex<Option<(Identity, File)>>; 2] = [const { Mutex::new(None) }; 2];
    verify_locked(path, hash, &SLOTS[usize::from(probe)])
}

fn verify_locked(path: &Path, hash: &str, slot: &Mutex<Option<(Identity, File)>>) -> Result<()> {
    let mut file = File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .map_err(err)?;
    let Some(id) = identity(&file) else {
        return check_digest(&mut file, hash);
    };
    let mut slot = slot.lock().unwrap();
    if slot.as_ref().is_some_and(|(old, _)| *old == id) {
        return Ok(());
    }
    check_digest(&mut file, hash)?;
    *slot = Some((id, file));
    Ok(())
}

#[test]
fn locked_tool_rejects_replacement_and_wrong_content() {
    use sha2::{Digest, Sha256};
    let dir = tempfile::tempdir().unwrap();
    let good = dir.path().join("good");
    let other = dir.path().join("other");
    std::fs::write(&good, b"good").unwrap();
    std::fs::write(&other, b"fake").unwrap();
    let hash = format!("{:x}", Sha256::digest(b"good"));
    let slot = Mutex::new(None);
    verify_locked(&good, &hash, &slot).unwrap();
    if slot.lock().unwrap().is_some() {
        assert!(File::options().write(true).open(&good).is_err());
        assert!(std::fs::remove_file(&good).is_err());
    }
    assert!(verify_locked(&other, &hash, &slot).is_err());
    verify_locked(&good, &hash, &slot).unwrap();
    drop(slot);
    std::fs::write(&good, b"fake").unwrap();
    assert!(verify_locked(&good, &hash, &Mutex::new(None)).is_err());
}
